# ds-tools

Unofficial five-in-one DeepSeek Tools CLI written in Rust; the package is `ds-tools` and binary is `ds`.

## Build and test

```bash
cargo fmt --check
cargo test
cargo build --release
cargo build --release --target x86_64-pc-windows-gnu
```

## Release

```bash
git tag v0.7.0
git push origin v0.7.0
```

`.github/workflows/release.yml` runs fast PR CI and builds full cross-platform release packages on tags.

## Layout

- `src/main.rs` — entry point, dispatch and exit-code mapping (kept thin)
- `src/cli.rs` — clap command surface
- `src/commands.rs` — CLI subcommand implementations (search/fetch batch/balance/opencode/cache/usage/config/doctor)
- `src/config.rs` — `config.toml` loading and platform paths
- `src/credentials.rs` — encrypted credential files, one per provider (machine-bound key)
- `src/api.rs` — DeepSeek Search/Fetch/Balance client, retry, typed errors and error mapping
- `src/search.rs` — shared search use case and provider-specific option validation
- `src/openai.rs` — native SIWC auth, Responses API and completed SSE search items
- `src/opencode.rs` — OpenCode Go quota client (`GET /zen/go/v1/usage`, rolling/weekly/monthly percentages)
- `src/cache.rs` — local response cache (24h TTL default), keyword-inspectable entries
- `src/usage.rs` — local usage log, time filters and cost estimate
- `src/mcp.rs` — stdio MCP server exposing Search, Fetch, Balance, OpenCode Usage, ASR, OCR and TTS
- `src/mcp_media.rs` — opt-in local staged media access; never execute remote commands or accept arbitrary paths
- `src/media.rs` — ASR/OCR/TTS CLI
- `src/migration.rs` — non-destructive migration of legacy data
- `src/output.rs` — output rendering, truncation and `--output` file writing

Keep files split by functional module; do not let any single file grow unwieldy.

## Rules

- Never print an API key, pass it through argv, or commit it.
- Credentials live in the platform config directory, never in this repository.
- `DEEPSEEK_API_KEY` overrides the stored DeepSeek credential; `OPENCODE_API_KEY` does the same for OpenCode Go.
- Keep MCP tool output truncated by default; a search result should not dump raw API JSON into the model context.
- All DeepSeek calls go through `DeepSeekClient::request_json` or `media_request`, with process-wide throttling. Media calls are not retried automatically.
- Never put credentials in source, config, tests, comments, docs, examples, logs, or commit messages. Runtime secrets come from environment variables or the encrypted credential file only.
- Never put personal information in code, docs, examples, or commit metadata: real names, personal email addresses, phone numbers, home addresses, local usernames, or absolute paths such as `/home/<user>`.
- Use placeholders in examples: `YOUR_API_KEY`, `/path/to/ds`, `<user>`.
- Use a GitHub noreply address for commit authorship. Before pushing, scan the working tree and full history for secrets and personal paths.
- The distribution repository is `NoRegret-L/ds-tools`.
