//! Shared search use case. CLI and MCP only adapt input/output.
use std::collections::HashMap;

use anyhow::{bail, Result};

use crate::api::{DeepSeekClient, SearchFilter, SearchResult};
use crate::cache::{self, Cache, CacheMode, Cached};
use crate::config::Config;
use crate::{credentials, openai, usage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Provider {
    Auto,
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
            Provider::Auto if self.deepseek_only() && self.model.is_some() => {
                bail!("model cannot be combined with DeepSeek-only search options in auto mode");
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
    pub warnings: Vec<String>,
}

type Branch = Result<Option<Outcome>>;

pub async fn execute(config: &Config, request: Request) -> Result<Outcome> {
    request.validate()?;
    match request.provider {
        Provider::Deepseek => run_deepseek(config, &request, false).await?.ok_or_else(|| {
            anyhow::anyhow!("DeepSeek is not configured; run ds config set-key")
        }),
        Provider::Openai => run_openai(config, &request, false)
            .await?
            .ok_or_else(|| anyhow::anyhow!("OpenAI is not configured; run ds openai login")),
        Provider::Auto if request.deepseek_only() => {
            let outcome = run_deepseek(config, &request, true).await;
            let mut result = aggregate(outcome, Ok(None))?;
            result
                .warnings
                .push("OpenAI skipped: requested options are DeepSeek-only".into());
            Ok(result)
        }
        Provider::Auto => {
            let (deepseek, openai) = tokio::join!(
                run_deepseek(config, &request, true),
                run_openai(config, &request, true)
            );
            aggregate(deepseek, openai)
        }
    }
}

async fn run_deepseek(config: &Config, request: &Request, auto: bool) -> Branch {
    let key = if auto {
        let Some(key) = credentials::KeyStore::DEEPSEEK.load_optional()? else {
            return Ok(None);
        };
        key
    } else {
        credentials::load_key()?
    };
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
    .await
    .map(Some);
    finish_branch(config, request, usage::KIND_SEARCH, result)
}

async fn run_openai(config: &Config, request: &Request, auto: bool) -> Branch {
    let cache = Cache::from_config(config);
    let query = request.query.clone();
    let model = request.model.clone();
    let mode = request.mode;
    let result = tokio::task::spawn_blocking(move || {
        openai::search(&query, model.as_deref(), cache.as_ref(), mode, auto)
    })
    .await?;
    finish_branch(config, request, usage::KIND_OPENAI_SEARCH, result)
}

fn finish_branch(
    config: &Config,
    request: &Request,
    kind: &str,
    result: Result<Option<Cached<Vec<SearchResult>>>>,
) -> Branch {
    if matches!(&result, Ok(None)) {
        return Ok(None);
    }
    usage::record(
        config,
        kind,
        result.is_ok(),
        matches!(&result, Ok(Some(outcome)) if outcome.from_cache),
    );
    let Some(outcome) = result? else {
        return Ok(None);
    };
    let mut results = outcome.value;
    let filtered = request.filter.apply(&mut results);
    results.truncate(usize::from(request.count));
    // Provenance is assigned locally, never trusted from an upstream payload.
    for result in &mut results {
        result.providers.clear();
    }
    Ok(Some(Outcome {
        results,
        from_cache: outcome.from_cache,
        wrote_cache: outcome.wrote_cache,
        filtered,
        warnings: Vec::new(),
    }))
}

/// A successful empty response is still a success. Only fail when no backend
/// succeeds. The first provider's complete row wins for duplicate exact URLs.
fn aggregate(deepseek: Branch, openai: Branch) -> Result<Outcome> {
    let mut combined = Outcome {
        results: Vec::new(),
        from_cache: true,
        wrote_cache: false,
        filtered: 0,
        warnings: Vec::new(),
    };
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut successes = 0;
    for (name, branch) in [("deepseek", deepseek), ("openai", openai)] {
        match branch {
            Ok(Some(outcome)) => {
                successes += 1;
                combined.from_cache &= outcome.from_cache;
                combined.wrote_cache |= outcome.wrote_cache;
                combined.filtered += outcome.filtered;
                for mut row in outcome.results {
                    if let Some(&index) = seen.get(&row.url) {
                        let providers = &mut combined.results[index].providers;
                        if !providers.iter().any(|provider| provider == name) {
                            providers.push(name.into());
                        }
                    } else {
                        seen.insert(row.url.clone(), combined.results.len());
                        row.providers = vec![name.into()];
                        combined.results.push(row);
                    }
                }
            }
            Ok(None) => {}
            // Do not expose arbitrary upstream error bodies or credentials.
            Err(_) => combined.warnings.push(format!(
                "{name} search failed; use --provider {name} to diagnose"
            )),
        }
    }
    if successes == 0 {
        let details = combined.warnings.join("; ");
        if details.is_empty() {
            bail!("no eligible search provider; configure DeepSeek or sign in to OpenAI and select a model");
        }
        bail!("no search provider succeeded: {details}");
    }
    Ok(combined)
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
            providers: Vec::new(),
        }
    }

    fn success(urls: &[&str], from_cache: bool) -> Branch {
        Ok(Some(Outcome {
            results: urls.iter().map(|url| hit(url)).collect(),
            from_cache,
            wrote_cache: !from_cache,
            filtered: 0,
            warnings: Vec::new(),
        }))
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

    #[test]
    fn auto_respects_deepseek_only_options() {
        let mut r = request(Provider::Auto);
        r.need_content = true;
        assert!(r.deepseek_only());
        assert!(r.validate().is_ok());
        r.model = Some("model".into());
        assert!(r.validate().is_err());
    }

    #[test]
    fn auto_merges_both_in_stable_order_and_tracks_provenance() {
        let result = aggregate(
            success(&["a", "shared", "shared"], true),
            success(&["shared", "b"], false),
        )
        .unwrap();
        let urls: Vec<_> = result.results.iter().map(|r| r.url.as_str()).collect();
        assert_eq!(urls, ["a", "shared", "b"]);
        assert_eq!(result.results[1].providers, ["deepseek", "openai"]);
        assert_eq!(result.results[2].providers, ["openai"]);
        assert!(!result.from_cache);
        assert!(result.wrote_cache);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn auto_single_provider_and_partial_failure_succeed() {
        let result = aggregate(Ok(None), success(&["a"], true)).unwrap();
        assert_eq!(result.results[0].providers, ["openai"]);
        assert!(result.from_cache);
        assert!(result.warnings.is_empty());
        let result = aggregate(
            success(&["b"], false),
            Err(anyhow::anyhow!("private upstream body")),
        )
        .unwrap();
        assert_eq!(result.results[0].providers, ["deepseek"]);
        assert_eq!(result.warnings.len(), 1);
        assert!(!result.warnings[0].contains("private upstream body"));
    }

    #[test]
    fn auto_empty_success_is_distinct_from_no_success() {
        assert!(aggregate(success(&[], true), Ok(None))
            .unwrap()
            .results
            .is_empty());
        assert!(aggregate(Ok(None), Ok(None)).is_err());
        assert!(aggregate(
            Err(anyhow::anyhow!("a")),
            Err(anyhow::anyhow!("b"))
        )
        .is_err());
    }

    #[test]
    fn auto_keeps_each_provider_limit_without_global_truncation() {
        let result = aggregate(success(&["a", "b"], false), success(&["c", "d"], false))
            .unwrap();
        assert_eq!(result.results.len(), 4);
    }
}
