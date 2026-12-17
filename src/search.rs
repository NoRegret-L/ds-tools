//! Shared search use case. CLI and MCP only adapt input/output.
use anyhow::{bail, Context, Result};

use crate::api::{DeepSeekClient, SearchFilter, SearchResult};
use crate::cache::{self, Cache, CacheMode, Cached};
use crate::config::Config;
use crate::{credentials, openai, usage};

const DEEPSEEK_REQUIRED: &str =
    "DeepSeek is not configured; run ds config set-key, or use --provider openai";
const OPENAI_REQUIRED: &str = "OpenAI search requires local ChatGPT authorization and a model: run ds openai login, then set --model or DS_OPENAI_MODEL; or use --provider deepseek";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Openai,
    Deepseek,
}

#[derive(Debug)]
pub struct Request {
    pub provider: Provider,
    pub query: String,
    pub count: u8,
    pub need_content: bool,
    pub filter: SearchFilter,
    pub mode: CacheMode,
    pub model: Option<String>,
}

impl Request {
    fn deepseek_only(&self) -> bool {
        self.need_content || self.filter.min_rerank.is_some() || self.filter.min_authority.is_some()
    }

    fn validate(&self) -> Result<()> {
        if self.query.trim().is_empty() {
            bail!("query is required");
        }
        if !(1..=50).contains(&self.count) {
            bail!("count must be between 1 and 50");
        }
        match self.provider {
            Provider::Deepseek if self.model.is_some() => {
                bail!("model is only supported by the OpenAI search provider");
            }
            Provider::Openai if self.deepseek_only() => {
                bail!("OpenAI search does not support need_content, min_rerank or min_authority");
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug)]
pub struct Outcome {
    pub results: Vec<SearchResult>,
    pub from_cache: bool,
    pub wrote_cache: bool,
    pub filtered: usize,
}

type Branch = Result<Outcome>;

pub async fn execute(config: &Config, request: Request) -> Result<Outcome> {
    request.validate()?;
    match request.provider {
        Provider::Openai => run_openai(config, &request).await,
        Provider::Deepseek => run_deepseek(config, &request).await,
    }
}

async fn run_deepseek(config: &Config, request: &Request) -> Branch {
    let key = credentials::load_key().context(DEEPSEEK_REQUIRED)?;
    let client = DeepSeekClient::new(config.clone(), key)?;
    let cache = Cache::from_config(config);
    let result = cache::search(
        &client,
        cache.as_ref(),
        &request.query,
        request.count,
        request.need_content,
        request.mode,
    )
    .await;
    finish_branch(config, request, usage::KIND_SEARCH, result)
}

async fn run_openai(config: &Config, request: &Request) -> Branch {
    let cache = Cache::from_config(config);
    let query = request.query.clone();
    let model = request.model.clone();
    let mode = request.mode;
    let result = tokio::task::spawn_blocking(move || {
        openai::search(&query, model.as_deref(), cache.as_ref(), mode)
    })
    .await
    .context(OPENAI_REQUIRED)?
    .context(OPENAI_REQUIRED)?;
    finish_branch(config, request, usage::KIND_OPENAI_SEARCH, Ok(result))
}

fn finish_branch(
    config: &Config,
    request: &Request,
    kind: &str,
    result: Result<Cached<Vec<SearchResult>>>,
) -> Branch {
    usage::record(
        config,
        kind,
        result.is_ok(),
        matches!(&result, Ok(outcome) if outcome.from_cache),
    );
    let outcome = result?;
    let mut results = outcome.value;
    let filtered = request.filter.apply(&mut results);
    results.truncate(usize::from(request.count));
    Ok(Outcome {
        results,
        from_cache: outcome.from_cache,
        wrote_cache: outcome.wrote_cache,
        filtered,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(provider: Provider) -> Request {
        Request {
            provider,
            query: "test".into(),
            count: 10,
            need_content: false,
            filter: SearchFilter::default(),
            mode: CacheMode::NoCache,
            model: None,
        }
    }

    fn hit(url: &str) -> SearchResult {
        SearchResult {
            title: url.into(),
            url: url.into(),
            summary: None,
            content: None,
            snippet: None,
            rerank_score: None,
            authority: None,
            site_name: None,
            date: None,
        }
    }

    fn cached(urls: &[&str]) -> Cached<Vec<SearchResult>> {
        Cached {
            value: urls.iter().map(|url| hit(url)).collect(),
            from_cache: true,
            wrote_cache: false,
        }
    }

    #[test]
    fn default_request_is_openai_and_valid() {
        let r = request(Provider::Openai);
        assert_eq!(r.provider, Provider::Openai);
        assert!(r.validate().is_ok());
    }

    #[test]
    fn rejects_unsupported_options_before_network() {
        let mut r = request(Provider::Openai);
        r.need_content = true;
        assert!(r.validate().is_err());
        r.need_content = false;
        r.filter.min_rerank = Some(1.5);
        assert!(r.validate().is_err());
        r.filter = SearchFilter::default();
        r.filter.min_authority = Some(1);
        assert!(r.validate().is_err());
        r.filter = SearchFilter::default();
        assert!(r.validate().is_ok());

        let mut r = request(Provider::Deepseek);
        r.model = Some("model".into());
        assert!(r.validate().is_err());
        r.model = None;
        r.need_content = true;
        assert!(r.validate().is_ok());

        let mut r = request(Provider::Openai);
        r.query = "  ".into();
        assert!(r.validate().is_err());
        r.query = "test".into();
        r.count = 0;
        assert!(r.validate().is_err());
    }

    #[test]
    fn error_hints_point_to_the_other_backend() {
        assert!(DEEPSEEK_REQUIRED.contains("--provider openai"));
        assert!(OPENAI_REQUIRED.contains("--provider deepseek"));
        assert!(OPENAI_REQUIRED.contains("DS_OPENAI_MODEL"));
    }

    #[test]
    fn finish_branch_applies_filter_and_count_without_provenance() {
        let mut config = Config::default();
        config.usage.enabled = false;
        let mut r = request(Provider::Deepseek);
        r.count = 1;
        r.filter.domains = vec!["example.com".into()];
        let outcome = finish_branch(
            &config,
            &r,
            usage::KIND_SEARCH,
            Ok(cached(&[
                "https://example.com/a",
                "https://other.org/b",
                "https://example.com/c",
            ])),
        )
        .unwrap();
        let urls: Vec<_> = outcome.results.iter().map(|row| row.url.as_str()).collect();
        assert_eq!(urls, ["https://example.com/a"]);
        assert_eq!(outcome.filtered, 1);
        assert!(outcome.from_cache);
        assert!(!outcome.wrote_cache);
    }
}
