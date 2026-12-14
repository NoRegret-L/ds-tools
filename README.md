# ds-tools

**English** | [简体中文](README.zh-CN.md)

Unofficial five-in-one DeepSeek Tools CLI (ASR, OCR, Fetch, Search, TTS), with all five APIs exposed via MCP and OpenCode Go quota lookup. The repository and package are `ds-tools`; the installed binary is `ds`. Based on [seekfetch-rs](https://github.com/Halo94361/seekfetch-rs).

The CLI, encrypted credential storage and the MCP server are fully implemented. `ds doctor` verifies configuration, credentials and live API connectivity.

## Why

DeepSeek Search is currently driven by curl and prompt instructions. This wrapper keeps the API key out of prompts and command lines, turns the response into structured results, and exposes the same capability as an MCP tool with output truncation built in.

Unofficial tool.

## Tools

| Tool | Input | Output |
| --- | --- | --- |
| `deepseek_search` | `query`, `count`, `need_content`, `max_chars`, `min_rerank`, `min_authority`, `domain`, `no_cache`, `refresh` | `title`, `url`, `summary`, optional `content`, `rerank_score`, `authority` |
| `deepseek_fetch` | `url` or `urls` (batch, max 20), `max_chars`, `no_cache`, `refresh` | `title`, `url`, `content`, `truncated`; batch returns one entry per URL, failures inline |
| `deepseek_balance` | — | `is_available`, `balance_infos` (`currency`, `total_balance`, `granted_balance`, `topped_up_balance`) |
| `opencode_usage` | — | `usage.rolling` / `weekly` / `monthly`: `status`, `percent`, `resetsAt` |

Known server-side extraction behavior (observed, not configurable): HTML tables are flattened into pipe-joined plain-text lines instead of Markdown tables, and content inside inactive tabs or otherwise hidden sections may be omitted entirely.


## Default multi-provider search

`ds search "query"` and the MCP `search` tool now default to `auto`. They concurrently query eligible DeepSeek and OpenAI providers, skip unconfigured providers, and keep successful results if the other request fails. Both providers receive the query and may consume quota. OpenAI is eligible only with local ChatGPT authorization and an explicit model or DS_OPENAI_MODEL. If no backend succeeds, the call fails. An empty successful result is distinct from an error.

```sh
ds search "Vision Transformer" --count 5 --json
ds search "Vision Transformer" --provider deepseek
ds search "Vision Transformer" --provider openai
```

In auto mode, count is per provider (up to 10 total for two providers with count 5). Results retain provider order (DeepSeek first), deduplicate exact URLs, and include a `providers` array. For a duplicate, the first provider's row is kept without inventing scores or mixing fields. The CLI prints partial failure warnings to stderr; MCP appends a warning text block after the JSON result. DeepSeek-only options (need_content/min_rerank/min_authority) restrict auto to DeepSeek; they cannot be combined with an explicit OpenAI model. Explicit single-provider calls and the legacy `deepseek_search` tool retain their output contract. Use `--provider deepseek` to keep the old default behavior or limit query sharing and quota consumption. Caches and usage remain independent per backend.

## OpenAI web search (Sign in with ChatGPT)

The OpenAI backend uses the official SIWC authorization protocol through the pinned [siwc Rust crate](https://docs.rs/siwc/0.1.0/siwc/). It uses your eligible ChatGPT plan quota, not a DeepSeek API key. Model and account permissions apply. No Codex CLI is needed. The source build requires Rust 1.89 or newer. Windows is the initial validation platform; macOS and Linux integration is not yet verified.

```powershell
# Optional: configure your actual HTTP CONNECT proxy if needed.
$env:DS_SIWC_PROXY = "http://127.0.0.1:7890"
ds openai login
ds openai models
ds search "Rust programming language" --provider openai --model MODEL --json
```

Replace MODEL with an ID from the account's model list, or set DS_OPENAI_MODEL. With multiple local accounts, set DS_OPENAI_ACCOUNT to the ID from `ds openai status`. Use `ds openai logout` to sign out locally; manage authorization in ChatGPT separately. This is a separate app registration from the experimental probe. Sign in once again. Credentials are managed by the SIWC crate with the OS keychain, never passed in argv or MCP arguments. Only authorize the account you intend to use. The transport uses direct connections unless DS_SIWC_PROXY is set; TLS verification remains enabled.

The same `search` MCP tool accepts provider, query, model, count, domain, max_chars, no_cache and refresh. Configure the host's DS_OPENAI_MODEL and (if required) DS_OPENAI_ACCOUNT and DS_SIWC_PROXY in its environment. Sign in interactively on that host before using MCP. Search results are untrusted external content. A model may make multiple native searches; ds preserves returned order, deduplicates exact URLs and applies count/domain locally. Only native search text results are returned; open_page results, generated answers, unsupported content and scores are not fabricated. OpenAI rejects need_content, min_rerank and min_authority. OpenAI JSON and MCP outputs are bounded per result. Existing DeepSeek commands and deepseek_search MCP tool are unchanged in format. Cache keys include the exact query, account and model; OpenAI usage is recorded separately from DeepSeek cost estimates. The quota is governed by ChatGPT, not a fixed price per search.

## Install

For Homebrew, Scoop and Debian/Ubuntu packages, see [package installation](PACKAGING.md).

Linux x86_64, installs `ds` into `~/.local/bin`:

```bash
curl -fsSL https://raw.githubusercontent.com/NoRegret-L/ds-tools/main/install.sh | sh
```

Set `PREFIX=/usr/local/bin` to choose another directory. Prebuilt Windows binaries and older releases are attached to [GitHub Releases](https://github.com/NoRegret-L/ds-tools/releases):

- `ds-tools-vX.Y.Z-linux-x86_64` (Linux)
- `ds-tools-vX.Y.Z-windows-x86_64.exe` (Windows)

Build from source instead:

```bash
git clone https://github.com/NoRegret-L/ds-tools && cargo install --path ./ds-tools --locked
```

For a Windows GNU build from Linux, add `--target x86_64-pc-windows-gnu` to `cargo build --release`.

Shell completions are generated at runtime:

```bash
ds completions bash > ~/.local/share/bash-completion/completions/ds
# also: zsh, fish, powershell, elvish
```

## MCP configuration

Use the absolute path to the built or downloaded binary:

```json
{
  "mcpServers": {
    "deepseek": {
      "command": "/path/to/ds",
      "args": ["mcp"],
      "deferred": true
    }
  }
}
```


### Zed with an SSH workspace (local credentials)

Use Zed's native Agent and add a local MCP server in the **local global settings**, not a remote project setting. Run `ds config set-key` on the local computer. Do not put the DeepSeek key in MCP JSON or on the SSH host.

Create an empty, dedicated local directory for media exchange (do not use your home, credentials, or project directory). Example local Windows PowerShell:

```powershell
New-Item -ItemType Directory -Force "$HOME/ds-media"
(Get-Command ds.exe).Source
```

Use the actual executable and directory paths in Zed's global settings:

```json
{
  "context_servers": {
    "deepseek": {
      "command": "C:/path/to/ds.exe",
      "args": ["mcp"],
      "env": {"DS_MCP_MEDIA_DIR": "C:/path/to/ds-media"}
    }
  }
}
```

Search, Fetch, Balance and OpenCode Usage do not need the media directory. The new tools require it:

| MCP tool | Example arguments |
| --- | --- |
| deepseek_asr | {"file":"speech.wav"} |
| deepseek_ocr | {"file":"paper.pdf","output":"paper.md"} |
| deepseek_tts | {"text":"Hello","output":"speech.wav"} |

The file names refer to the MCP host's local staging directory, not the SSH workspace. Before processing a remote file, explicitly download it using the local SSH client, for example `scp user@host:/remote/paper.pdf "$HOME/ds-media/"`. To copy a generated file back, use `scp "$HOME/ds-media/paper.md" user@host:/remote/`. Use your own host and path. No remote shell execution or automatic file transfer is performed by MCP.

OCR returns a bounded text preview (default 20,000 characters), page count, upstream incomplete flag, preview truncated flag and optional local output path. Saving OCR text preserves all returned pages, but cannot restore pages truncated by the API. TTS saves audio locally and returns file information, not inline audio. A new output file is required; existing files are not overwritten. ASR/OCR uploads and TTS calls are paid and not automatically retried or cached.

The dedicated directory is an explicit trust boundary: stage only files you intend to upload to DeepSeek. Paths, nested directories, symlink inputs and existing output paths are rejected. Do not give untrusted local processes write access to the directory. Tool approval remains the client's responsibility; the server is not an OS sandbox. Verify the local MCP process actually starts in your Zed SSH session; external agents and remote terminal threads may use different MCP configuration.


## CLI

```bash
ds search "rust mcp server" --count 5
ds search "site:github.com rust" --json
ds search "deepseek" --min-rerank 1.5 --min-authority 3 --domain deepseek.com
echo "rust mcp server" | ds search            # query from stdin
ds fetch "https://example.com" --max-chars 20000
ds fetch url1 url2 url3                        # batch: pages joined by ---
ds fetch --input urls.txt --output pages.md    # one URL per line, # comments ok
cat urls.txt | ds fetch                        # batch from stdin
ds balance
ds opencode                                    # OpenCode Go quota windows
ds opencode --json                             # structured payload
ds usage                                       # call counts and estimated cost
ds cache list [keyword]                        # inspect cached requests
ds doctor
```

`ds balance` reads the account balance from `GET /user/balance`:

```
available: yes
CNY
  total balance:     93.80
  granted balance:   0.00
  topped-up balance: 93.80
```

Compatible gateways that do not implement the balance endpoint answer 404.

### OpenCode Go usage

`ds opencode` queries the public OpenCode proxy (`GET https://opencode.ai/zen/go/v1/usage`) and prints the percentage used in each quota window:

```
rolling   7%  ok  resets 2026-10-23 10:53 UTC
weekly    3%  ok  resets 2026-10-26 00:00 UTC
monthly   1%  ok  resets 2026-11-23 05:35 UTC
```

The upstream route reports only these three percentages — no per-model or per-day breakdown, token counts, cost or plan name. Local session proxies do not forward the route, so the request always goes to `opencode.ai`. `--json` prints the structured payload and `--output` writes it to a file. Results are not cached, since quotas change continuously.

The OpenCode Go key uses its own encrypted file (`credentials-opencode`); `OPENCODE_API_KEY` overrides it:

```bash
ds opencode set-key
ds opencode import --dotenv ~/.env --name OPENCODE_API_KEY
ds opencode show
ds opencode path
ds opencode clear
```

### Batch fetch

`fetch` accepts any number of URLs (arguments, `--input` file, or piped stdin). Pages are fetched sequentially and joined with `---` separators; a failed URL does not abort the batch — its error goes to stderr, `--json` marks it as `{"url": ..., "error": ...}`, and the exit code is 9 when anything failed.

### Cache

Search and fetch responses are cached locally (default 24h TTL) to save billed API calls and speed up repeats. The cache key uses a normalized query (trimmed, lowercased, whitespace collapsed), so trivially different spellings still hit. Entries store the original request, so the cache is inspectable by keyword:

```bash
ds cache stats                 # entries, size, expiry
ds cache list                  # all cached requests, newest first
ds cache list deepseek         # keyword filter (case-insensitive)
ds cache show deepseek         # dump a matching entry's payload
ds cache clear                 # delete all entries
ds cache path                  # print the cache directory
ds search "..." --no-cache     # bypass the cache for one call
ds search "..." --refresh      # force a fresh call and update the cached entry
```

Default location: `~/.cache/ds-tools` (Linux), `%LOCALAPPDATA%\ds-tools` (Windows). Cache problems never fail a request — a broken entry is just a miss.

### Usage statistics

Every search/fetch/balance call (CLI and MCP) is appended to `~/.local/share/ds-tools/usage.jsonl` (Linux). `ds usage` aggregates the log: call counts, failures, cache hits (free), billable calls and the estimated cost at ¥5 per 1000 successful calls. Balance queries and cache hits are not billed; failed calls are not billed.

`--since YYYY-MM-DD` / `--until YYYY-MM-DD` select a UTC date range (both ends inclusive); `--last 30d` selects a relative window (`d`, `w`, `m`, `y`; `m` = 30 days, `y` = 365 days). `--group-by day|week|month` reports per-bucket counts; weeks start on Monday. Buckets with no calls are omitted. With `--group-by`, `--json` returns an array of buckets instead of a single summary.

```bash
ds usage --last 30d
ds usage --since 2026-09-01 --until 2026-09-30 --group-by day
ds usage --last 6m --group-by month --json
```

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | success |
| 1 | other error (config, credentials, I/O) |
| 2 | CLI usage error (clap) |
| 3 | network unreachable |
| 4 | timeout |
| 5 | authentication / rejected (401, 403) |
| 6 | insufficient balance (402) |
| 7 | rate limited (429) |
| 8 | other API error (400, 404, 5xx, decode) |
| 9 | batch fetch partially failed |

## Credentials

DeepSeek uses `credentials` and OpenCode Go uses `credentials-opencode`, both encrypted files under the platform config directory:

- Linux: `~/.config/ds-tools/credentials`, `~/.config/ds-tools/credentials-opencode`
- Windows: `%APPDATA%\ds-tools\credentials`, `%APPDATA%\ds-tools\credentials-opencode`

Three ways to configure each key:

```bash
# Interactive: hidden input when stdin is a terminal
ds config set-key

# Script / agent: read from stdin
grep -E '^DEEPSEEK_API_KEY=' ~/.env | cut -d= -f2- | ds config set-key --stdin

# Recommended for agents: import from a dotenv file, key never enters argv
ds config import --dotenv ~/.env --name DEEPSEEK_API_KEY
```

Replace `~/.env` with whichever dotenv file holds your key. `DEEPSEEK_API_KEY` in the environment overrides the stored credential. For OpenCode Go, substitute `ds opencode set-key` / `ds opencode import` and `OPENCODE_API_KEY`. Keys are never printed; `config show` reports only masked values, and API error messages are scrubbed of key material before display. `config path` prints the configuration and both credential file locations.

**Threat model:** the file is encrypted with a key derived from the machine id and user name, so copying it to another machine does not reveal the secret. It does not protect against a process running as the same user (or root) that deliberately decrypts it.

## Configuration

`~/.config/ds-tools/config.toml` (optional; shown with defaults):

```toml
base_url = "https://api.deepseek.com"
timeout_s = 35
default_count = 10
default_max_chars = 300
min_interval_ms = 200   # process-wide API throttle; 0 disables

[cache]
enabled = true
ttl_s = 86400
# dir = "/path/to/cache"   # default: platform cache dir

[usage]
enabled = true
```

`min_interval_ms` sets the minimum gap between API requests in the current process (default 200ms, i.e. 5 QPS). Cache hits are not throttled. Set it to 0 to disable the throttle.

`ds config show` prints the effective configuration with the masked key and its source.

## Development

```bash
cargo fmt --check
cargo test
cargo build --release
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

PR CI runs Rust formatting and Linux tests. Tagged releases build Linux, Windows GNU, macOS Intel and macOS ARM64 artifacts.

## Releasing

Create a tag and push it to both remotes:

```bash
git tag v0.7.0
git push origin v0.7.0
```

The `CI and Release` workflow builds all release artifacts, generates checksums and publishes package manifests.

## Layout

```
src/
  main.rs         entry point, dispatch and exit-code mapping
  cli.rs          clap definitions
  commands.rs     CLI subcommand implementations
  config.rs       config.toml loading and platform paths
  credentials.rs  encrypted credential storage (one file per provider)
  api.rs          DeepSeek Search/Fetch/Balance client, retry, typed errors
  opencode.rs     OpenCode Go quota client
  cache.rs        local response cache with keyword inspection
  usage.rs        local usage log and cost estimate
  mcp.rs          stdio MCP server
  mcp_media.rs    opt-in local media tools
  output.rs       output rendering, truncation and file writing
```

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option.

### DeepSeek media commands (v0.7.0)

```sh
ds asr speech.wav --output transcript.txt
ds asr speech.ogg --json
ds ocr document.pdf --output document.md
ds ocr image.png --purpose rich_layout_recognition --json
ds tts "Hello from DeepSeek" --voice stella --output speech.wav
ds tts --input document.md --voice tide --output document.wav
```

All five commands use the existing DeepSeek credentials and base URL. ASR accepts PCM16 WAV or Ogg Opus (8 MiB, 120 seconds); OCR accepts documents/images (100 MiB, 1000 pages). OCR preserves raw layout markers; partial pages return exit code 9. TTS uses the full-text HTTP API, WAV or raw PCM (24 kHz mono signed 16-bit), not WebSocket. New output files must not already exist. Uploaded files and synthesized audio are not cached. Media calls are counted in usage; the existing cost estimate covers only Search/Fetch. Media calls are not retried automatically because interrupted requests may still be charged. Check account usage before retrying. Official [ASR](https://api-docs.deepseek.com/guides/asr/), [OCR](https://api-docs.deepseek.com/guides/ocr/), [TTS](https://api-docs.deepseek.com/guides/tts/) documentation. All five APIs are available as CLI commands and MCP tools.

### Migrating from seekfetch

Close legacy processes before running `ds`. On first use, missing `ds-tools` directories receive a copy of the matching legacy `seekfetch` config, cache and usage directories. Existing destination directories and original files are not overwritten or removed. Symlinks are not copied. The credential KDF is unchanged; macOS credentials predating the platform UUID change may need re-entry. The old binary is not installed as an alias. Update MCP commands to `ds` (or its absolute path). Custom cache paths remain as configured.
