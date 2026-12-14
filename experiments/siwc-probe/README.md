# SIWC web search probe

Experimental standalone Rust program; not part of the ds release. No Codex CLI or DSH required. Uses the independent siwc 0.1.0 crate and OS keychain. Its dependency has not yet been reviewed for production use.

GitHub Actions currently builds only the Windows x86_64 binary and runs offline protocol tests; no live authorization, search, account credentials or quota use in CI. Download the Windows artifact from a successful [SIWC probe run](https://github.com/NoRegret-L/ds-tools/actions/workflows/siwc-probe.yml) and extract it. Run locally with a browser and functioning OS keychain (Linux requires Secret Service). On Unix set the executable bit after extraction.

```sh
./ds-siwc-probe login
./ds-siwc-probe accounts
./ds-siwc-probe models ACCOUNT
./ds-siwc-probe search ACCOUNT MODEL "Find the latest stable Rust release and official announcement." > probe.json
```

On Windows PowerShell use .\ds-siwc-probe.exe instead. Substitute the account and model identifiers shown locally. Check the signed-in identity. Uses your ChatGPT plan quota. Keep account identifiers, tokens and search output local; share only sanitized diagnostic counts. If raw results are rejected, explicitly try search-sources instead of search; this may consume additional quota. Use logout ACCOUNT to sign out locally; manage application authorization separately in ChatGPT.

Exit 0 means a completed native search action was observed. Exit 3 means a completed response without a successful search; 1 means other failure, 2 usage error. The JSON separates raw results, sources, citations and model answer. An empty result array and missing raw results are distinct.

CI generates a lockfile in the Windows job; it is uploaded separately for review before any production integration. No changes to the ds package, CLI, MCP or release contract. This experiment is not a production backend.

References: https://developers.openai.com/siwc/token-sharing-open-source and https://docs.rs/siwc/0.1.0/siwc/

## Login troubleshooting

Run `login` without a trailing backslash. Keep the terminal open while completing browser authorization. The probe prints the current stage and the SIWC library's redacted error category, HTTP status and underlying cause when available. Never share browser callback URLs or credentials.

The SIWC transport does not automatically use your system proxy. If your browser uses a proxy, explicitly configure its existing HTTP CONNECT listener in PowerShell before retrying (replace the port with your actual HTTP proxy port):

```powershell
$env:DS_SIWC_PROXY = "http://127.0.0.1:7890"
.\ds-siwc-probe.exe login
```

Remove the variable with `Remove-Item Env:DS_SIWC_PROXY` to restore direct transport. SOCKS-only endpoints are not supported by this option. TLS certificate verification remains enabled. Do not disable certificate verification or proxy loopback browser callbacks.

## Search response troubleshooting

The probe collects completed SSE output items and merges fields missing from the final response without duplicating items by ID. It separately preserves text-only events when there are no message items. The diagnostics object contains event counts, terminal output count, completed item count and recognized output types; it does not include raw events or credentials. A completed web tool event by itself does not establish that the tool performed a search query or returned results. If search is not observed, share only the diagnostics object and the boolean/count fields, not the response ID, account identifiers or content.
