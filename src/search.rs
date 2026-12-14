//! Shared search use case. CLI and MCP only adapt input/output.
use anyhow::{bail, Result};

use crate::api::{DeepSeekClient, SearchFilter, SearchResult};
use crate::cache::{self, Cache, CacheMode, Cached};
use crate::config::Config;
use crate::{credentials, openai, usage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Provider {
    Deepseek,
    Openai,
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
            Provider::Openai
                if self.need_content
                    || self.filter.min_rerank.is_some()
                    || self.filter.min_authority.is_some() =>
            {
                bail!("OpenAI search does not support need_content, min_rerank or min_authority");
            }
            _ => Ok(()),
        }
    }
}

pub struct Outcome {
    pub results: Vec<SearchResult>,
    pub from_cache: bool,
    pub wrote_cache: bool,
    pub filtered: usize,
}

pub async fn execute(config: &Config, request: Request) -> Result<Outcome> {
    request.validate()?;
    let cache = Cache::from_config(config);
    let Request {
        provider,
        query,
        count,
        need_content,
        filter,
        mode,
        model,
    } = request;
    let (kind, outcome): (&str, Result<Cached<Vec<SearchResult>>>) = match provider {
        Provider::Deepseek => {
            let client = DeepSeekClient::new(config.clone(), credentials::load_key()?)?;
            (
                usage::KIND_SEARCH,
                cache::search(&client, cache.as_ref(), &query, count, need_content, mode).await,
            )
        }
        Provider::Openai => (
            usage::KIND_OPENAI_SEARCH,
            tokio::task::spawn_blocking(move || {
                openai::search(&query, model.as_deref(), cache.as_ref(), mode)
            })
            .await?,
        ),
    };
    usage::record(
        config,
        kind,
        outcome.is_ok(),
        outcome.as_ref().is_ok_and(|o| o.from_cache),
    );
    let outcome = outcome?;
    let mut results = outcome.value;
    let filtered = filter.apply(&mut results);
    results.truncate(usize::from(count));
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

    #[test]
    fn rejects_unsupported_options_before_network() {
        let mut r = request(Provider::Openai);
        r.need_content = true;
        assert!(r.validate().is_err());
        r.need_content = false;
        r.filter.min_authority = Some(1);
        assert!(r.validate().is_err());
        r.filter = SearchFilter::default();
        assert!(r.validate().is_ok());
        let mut r = request(Provider::Deepseek);
        r.model = Some("model".into());
        assert!(r.validate().is_err());
    }
}
