use std::path::PathBuf;

use clap::{Parser, Subcommand};
use clap_complete::Shell;

#[derive(Debug, Parser)]
#[command(name = "ds", version, about)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Run as an MCP server over stdio
    Mcp,

    /// Search the web through OpenAI (default) or DeepSeek
    Search {
        /// Search backend (openai | deepseek)
        #[arg(long, value_parser = parse_provider, default_value = "openai")]
        provider: crate::search::Provider,

        /// OpenAI model ID (or DS_OPENAI_MODEL)
        #[arg(long)]
        model: Option<String>,

        /// Query text; DeepSeek operators such as site:, after: and quotes are supported.
        /// Reads from stdin when omitted and stdin is piped
        query: Option<String>,

        /// Maximum results (1-50); defaults to config.default_count
        #[arg(short, long, value_parser = clap::value_parser!(u8).range(1..=50))]
        count: Option<u8>,

        /// Include each result's page content
        #[arg(long)]
        need_content: bool,

        /// Per-result character cap for summaries and content; defaults to config.default_max_chars
        #[arg(long)]
        max_chars: Option<usize>,

        /// Print the structured JSON payload instead of a human-readable list
        #[arg(long)]
        json: bool,

        /// Keep only results with a rerank score of at least this value
        #[arg(long, value_name = "SCORE")]
        min_rerank: Option<f64>,

        /// Keep only results with an authority of at least this value
        #[arg(long, value_name = "LEVEL")]
        min_authority: Option<i64>,

        /// Keep only results from this domain (repeatable; matches subdomains)
        #[arg(long, value_name = "DOMAIN")]
        domain: Vec<String>,

        /// Bypass the local cache for this request
        #[arg(long)]
        no_cache: bool,

        /// Force a fresh request and overwrite the cached entry
        #[arg(long, conflicts_with = "no_cache")]
        refresh: bool,

        /// Write the output to this file instead of stdout
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
    },

    /// Fetch one or more URLs through the DeepSeek Fetch API
    Fetch {
        /// URLs to fetch; reads lines from stdin when omitted and stdin is piped
        urls: Vec<String>,

        /// Read URLs from this file (one per line; blank lines and # comments ignored)
        #[arg(long, value_name = "PATH")]
        input: Option<PathBuf>,

        /// Character cap for each fetched content
        #[arg(long, default_value_t = 20_000)]
        max_chars: usize,

        /// Print the structured JSON payload instead of plain text
        #[arg(long)]
        json: bool,

        /// Bypass the local cache for this request
        #[arg(long)]
        no_cache: bool,

        /// Force a fresh request and overwrite the cached entry
        #[arg(long, conflicts_with = "no_cache")]
        refresh: bool,

        /// Write the output to this file instead of stdout
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
    },

    /// Recognize an audio file using DeepSeek ASR
    Asr {
        /// 16-bit PCM WAV or Ogg Opus (max 8 MiB and 120 seconds)
        file: PathBuf,
        #[arg(long)]
        json: bool,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Recognize text in a document or image using DeepSeek OCR
    Ocr {
        /// Document or image (max 100 MiB and 1000 pages)
        file: PathBuf,
        #[arg(long, default_value = "text_recognition", value_parser = ["text_recognition", "rich_layout_recognition"])]
        purpose: String,
        #[arg(long)]
        json: bool,
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Convert text to audio using DeepSeek TTS
    Tts {
        /// Text to speak; reads UTF-8 stdin if omitted
        text: Option<String>,
        /// Read a UTF-8 text file instead of an argument or stdin
        #[arg(long, conflicts_with = "text")]
        input: Option<PathBuf>,
        #[arg(long, default_value = "stella", value_parser = ["stella", "tide"])]
        voice: String,
        #[arg(long, default_value = "wav", value_parser = ["wav", "pcm"])]
        format: String,
        /// Keep Markdown formatting rather than filtering it
        #[arg(long)]
        keep_markdown: bool,
        /// Destination audio file (must not already exist)
        #[arg(short, long)]
        output: PathBuf,
    },

    /// Manage ChatGPT subscription authorization and models
    Openai {
        #[command(subcommand)]
        command: OpenaiCommand,
    },

    /// Show the DeepSeek account balance
    Balance {
        /// Print the structured JSON payload instead of a human-readable summary
        #[arg(long)]
        json: bool,

        /// Write the output to this file instead of stdout
        #[arg(short, long, value_name = "PATH")]
        output: Option<PathBuf>,
    },

    /// Manage the local response cache
    Cache {
        #[command(subcommand)]
        command: CacheCommand,
    },

    /// Query OpenCode Go usage windows and manage its encrypted key
    #[command(visible_alias = "oc")]
    Opencode {
        /// Print the structured JSON payload instead of a human-readable summary
        #[arg(long, global = true)]
        json: bool,

        /// Write the output to this file instead of stdout
        #[arg(short, long, value_name = "PATH", global = true)]
        output: Option<PathBuf>,

        /// Defaults to `usage` when omitted
        #[command(subcommand)]
        command: Option<OpencodeCommand>,
    },

    /// Show local API usage statistics and the estimated cost
    Usage {
        /// Print the structured JSON payload instead of a human-readable summary
        #[arg(long)]
        json: bool,
        /// Only include events on or after this UTC date (YYYY-MM-DD)
        #[arg(long, value_name = "YYYY-MM-DD", conflicts_with = "last")]
        since: Option<String>,
        /// Only include events on or before this UTC date (inclusive)
        #[arg(long, value_name = "YYYY-MM-DD", conflicts_with = "last")]
        until: Option<String>,
        /// Only include the last N days/weeks/months/years (e.g. 30d, 4w, 6m, 1y)
        #[arg(long, value_name = "PERIOD", conflicts_with_all = ["since", "until"])]
        last: Option<String>,
        /// Group results by day, week or month
        #[arg(long, value_enum)]
        group_by: Option<crate::usage::GroupBy>,
    },

    /// Print shell completions to stdout
    Completions {
        /// Shell to generate completions for
        shell: Shell,
    },

    /// Manage configuration and credentials
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },

    /// Diagnose configuration, credentials and connectivity
    Doctor,
}

fn parse_provider(value: &str) -> std::result::Result<crate::search::Provider, String> {
    match value {
        "deepseek" => Ok(crate::search::Provider::Deepseek),
        "openai" => Ok(crate::search::Provider::Openai),
        other => Err(format!(
            "unknown provider '{other}'; expected openai or deepseek"
        )),
    }
}

#[derive(Debug, Subcommand)]
pub enum CacheCommand {
    /// Show entry count, size on disk and expiry status
    Stats,

    /// Delete all cached entries
    Clear,

    /// Print the cache directory path
    Path,

    /// List cached requests, optionally filtered by a keyword
    List {
        /// Case-insensitive substring matched against the cached query or URL
        keyword: Option<String>,
    },

    /// Show the cached response payload of entries matching a keyword
    Show {
        /// Case-insensitive substring matched against the cached query or URL
        keyword: String,

        /// Character cap for each entry's payload preview
        #[arg(long, default_value_t = 2_000)]
        max_chars: usize,
    },
}

#[derive(Debug, Subcommand)]
pub enum OpencodeCommand {
    /// Show the rolling, weekly and monthly usage windows
    Usage,

    /// Store the OpenCode Go API key in the encrypted credential file
    SetKey {
        /// Read the key from stdin instead of prompting
        #[arg(long)]
        stdin: bool,

        /// Read the key from this environment variable
        #[arg(long, value_name = "NAME")]
        from_env: Option<String>,
    },

    /// Import the OpenCode Go key from a dotenv-style file
    Import {
        /// Path to the dotenv file
        #[arg(long, value_name = "PATH")]
        dotenv: PathBuf,

        /// Variable name to read from the file
        #[arg(long, default_value = "OPENCODE_API_KEY")]
        name: String,
    },

    /// Show the credential path and a masked key
    Show,

    /// Print the credential file path
    Path,

    /// Delete the stored OpenCode Go credential
    Clear,
}

#[derive(Debug, Subcommand)]
pub enum OpenaiCommand {
    /// Sign in with ChatGPT in a browser
    Login,
    /// Show local account IDs and plan authorization
    Status,
    /// List models available to the selected account
    Models,
    /// Sign out locally
    Logout,
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommand {
    /// Store the API key in the encrypted credential file
    SetKey {
        /// Read the key from stdin instead of prompting
        #[arg(long)]
        stdin: bool,

        /// Read the key from this environment variable
        #[arg(long, value_name = "NAME")]
        from_env: Option<String>,
    },

    /// Import a key from a dotenv-style file
    Import {
        /// Path to the dotenv file
        #[arg(long, value_name = "PATH")]
        dotenv: PathBuf,

        /// Variable name to read from the file
        #[arg(long, default_value = "DEEPSEEK_API_KEY")]
        name: String,
    },

    /// Show paths, the effective configuration and a masked key
    Show,

    /// Print the configuration and credential file paths
    Path,

    /// Delete the stored credential
    Clear,
}

#[cfg(test)]
mod search_cli_tests {
    use super::*;
    use crate::search::Provider;

    #[test]
    fn search_defaults_to_openai_and_allows_explicit_provider() {
        for (args, expected) in [
            (vec!["ds", "search", "test"], Provider::Openai),
            (
                vec!["ds", "search", "test", "--provider", "deepseek"],
                Provider::Deepseek,
            ),
            (
                vec!["ds", "search", "test", "--provider", "openai"],
                Provider::Openai,
            ),
        ] {
            let cli = Cli::try_parse_from(args).unwrap();
            let Command::Search { provider, .. } = cli.command else {
                panic!("expected search command");
            };
            assert_eq!(provider, expected);
        }
    }

    #[test]
    fn search_rejects_unknown_provider() {
        assert!(Cli::try_parse_from(["ds", "search", "test", "--provider", "bogus"]).is_err());
        assert!(Cli::try_parse_from(["ds", "search", "test", "--provider", "auto"]).is_err());
    }

    #[test]
    fn search_defaults_leave_count_and_max_chars_unset() {
        let cli = Cli::try_parse_from(["ds", "search", "test"]).unwrap();
        let Command::Search {
            provider,
            count,
            max_chars,
            ..
        } = cli.command
        else {
            panic!("expected search command");
        };
        assert_eq!(provider, crate::search::Provider::Openai);
        assert_eq!(count, None);
        assert_eq!(max_chars, None);
    }
}
