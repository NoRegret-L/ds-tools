# ds-tools

Homebrew、Scoop 和 Debian/Ubuntu 安装方式见 [PACKAGING.md](PACKAGING.md)。

[English](README.md) | **简体中文**

非官方 DeepSeek 五合一 CLI，整合 ASR、OCR、Fetch、Search、TTS，五项 API 均支持 MCP，保留 OpenCode Go 额度查询。仓库和软件包名为 `ds-tools`，二进制命令为 `ds`。基于 [seekfetch-rs](https://github.com/Halo94361/seekfetch-rs)。

CLI、加密凭据存储和 MCP 服务器均已完整实现。`ds doctor` 会检查配置、凭据和 API 连通性。

## 为什么

目前使用 DeepSeek Search 往往依赖 curl 和提示词指令。本项目将 API key 从提示词和命令行中隔离出来，把响应转换为结构化结果，并以 MCP 工具的形式暴露同一能力，同时内置输出截断。

非官方工具。

## 工具

| 工具 | 输入 | 输出 |
| --- | --- | --- |
| `deepseek_search` | `query`, `count`, `need_content`, `max_chars`, `min_rerank`, `min_authority`, `domain`, `no_cache`, `refresh` | `title`, `url`, `summary`，可选 `content`，`rerank_score`, `authority` |
| `deepseek_fetch` | `url` 或 `urls`（批量，最多 20 个），`max_chars`, `no_cache`, `refresh` | `title`, `url`, `content`, `truncated`；批量模式每个 URL 返回一条，失败信息内联 |
| `deepseek_balance` | — | `is_available`, `balance_infos`（`currency`, `total_balance`, `granted_balance`, `topped_up_balance`） |
| `opencode_usage` | — | `usage.rolling` / `weekly` / `monthly`：`status`, `percent`, `resetsAt` |

已知的服务端提取行为（实测，不可配置）：HTML 表格会被压平为以竖线连接的纯文本行，而不是 Markdown 表格；非活动标签页或隐藏区域中的内容可能被完全省略。


## 默认多提供商搜索

`ds search "query"` 与 MCP `search` 默认使用 auto，并发查询可用的 DeepSeek 和 OpenAI，跳过未配置的提供商，单侧失败时保留另一侧成功结果。两侧均可用时，查询会发送给双方，并可能同时消耗额度。OpenAI 必须已在本地授权且选定模型（--model 或 DS_OPENAI_MODEL）。没有任何成功后端时返回错误；成功但无结果与失败不同。

```sh
ds search "Vision Transformer" --count 5 --json
ds search "Vision Transformer" --provider deepseek
ds search "Vision Transformer" --provider openai
```

auto 中 count 为每个提供商上限（count 5 时双后端合计最多 10 条，再按完全相同的 URL 去重）。顺序固定为 DeepSeek 在前、OpenAI 在后，结果附带 providers 数组，重复 URL 保留首个提供商的完整记录，不伪造评分、不混合字段。CLI 部分失败提示走 stderr；MCP 在原 JSON 数组后追加警告文本块。DeepSeek 专属参数 need_content、min_rerank、min_authority 会令 auto 仅查询 DeepSeek，且不能与显式 OpenAI 模型同时使用。显式单后端及旧 deepseek_search 工具保留原输出契约。若希望保持旧行为或限制查询共享与额度消耗，请使用 --provider deepseek。各后端缓存、用量独立。

## OpenAI 联网搜索（Sign in with ChatGPT）

通过官方 SIWC 授权协议与 Rust 开源库 [siwc](https://docs.rs/siwc/0.1.0/siwc/) 使用符合条件的 ChatGPT 套餐额度，无需 Codex CLI 或 DeepSeek API Key。源码编译最低需要 Rust 1.89；初期仅验证 Windows，Linux/macOS 尚未完成集成验证。

```powershell
# 如需代理，使用实际 HTTP CONNECT 代理端口。
$env:DS_SIWC_PROXY = "http://127.0.0.1:7890"
ds openai login
ds openai models
ds search "Rust programming language" --provider openai --model MODEL --json
```

MODEL 替换为模型列表中的 ID，也可设置 DS_OPENAI_MODEL。多账户时使用 DS_OPENAI_ACCOUNT 指定 `ds openai status` 返回的账户 ID；`ds openai logout` 退出本地授权。正式 ds-tools 使用独立应用身份，需要重新授权一次。凭据由 SIWC 库与系统密钥链管理，不进入命令参数或 MCP 请求。未配置 DS_SIWC_PROXY 时使用直连，始终校验 TLS 证书。

CLI 与 MCP 共用搜索核心。MCP 统一工具 `search` 支持 provider、query、model、count、domain、max_chars、no_cache、refresh；需在 MCP 主机上完成登录，按需设置上述环境变量。网页内容不可信。保留原生搜索排序、按 URL 去重、在本地应用 count/domain。不混入 open_page 或生成回答，不伪造评分。OpenAI 不支持 need_content、min_rerank、min_authority，使用时明确报错。OpenAI JSON 与 MCP 输出均截断摘要；DeepSeek 原有输出格式及工具名保留。缓存按账户、模型和原始查询隔离，OpenAI 调用单独统计，不纳入 DeepSeek 费用估算。

## 安装

Linux x86_64，安装到 `~/.local/bin`：

```bash
curl -fsSL https://raw.githubusercontent.com/NoRegret-L/ds-tools/main/install.sh | sh
```

用 `PREFIX=/usr/local/bin` 指定其他安装目录。预编译 Windows 二进制和历史版本附在 [GitHub Releases](https://github.com/NoRegret-L/ds-tools/releases)：

- `ds-tools-vX.Y.Z-linux-x86_64`（Linux）
- `ds-tools-vX.Y.Z-windows-x86_64.exe`（Windows）

或从源码安装：

```bash
git clone https://github.com/NoRegret-L/ds-tools && cargo install --path ./ds-tools --locked
```

在 Linux 上交叉编译 Windows GNU 版本时，给 `cargo build --release` 加上 `--target x86_64-pc-windows-gnu`。

Shell 补全在运行时生成：

```bash
ds completions bash > ~/.local/share/bash-completion/completions/ds
# 也支持：zsh、fish、powershell、elvish
```

## MCP 配置

使用构建产物或下载二进制的绝对路径：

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


### Zed SSH 工作区：密钥留在本机

使用 Zed 原生 Agent，在**本地全局设置**添加 Local MCP Server，不要配置到远程项目。在本地运行 `ds config set-key`；无需在 MCP JSON 或 SSH 服务器存放密钥。

创建专用的本地媒体交换目录（不要选择 Home、凭据目录或整个项目目录）。Windows 本地 PowerShell：

```powershell
New-Item -ItemType Directory -Force "$HOME/ds-media"
(Get-Command ds.exe).Source
```

将以下配置加入 Zed 本地全局设置，替换为实际绝对路径：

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

Search、Fetch、Balance、OpenCode Usage 不需要媒体目录。新工具：

| MCP 工具 | 调用参数示例 |
| --- | --- |
| deepseek_asr | {"file":"speech.wav"} |
| deepseek_ocr | {"file":"paper.pdf","output":"paper.md"} |
| deepseek_tts | {"text":"你好","output":"speech.wav"} |

文件名指向 MCP 所在机器的本地交换目录，不是 SSH 工作区路径。远程文件需要先在本地用 `scp user@host:/remote/paper.pdf "$HOME/ds-media/"` 下载；生成文件可通过 `scp "$HOME/ds-media/paper.md" user@host:/remote/` 上传。请替换服务器与路径。MCP 不自动传输文件或执行远程命令。

OCR 返回文本预览（默认 20,000 字符）、页数、API 截断标记和预览截断标记，可选保存全部返回文本；API 已截断的页无法补全。TTS 保存本地音频并返回文件信息，不直接内嵌音频。拒绝覆盖已有文件。媒体 API 可能扣费，不自动重试或缓存。

只向专用目录放入明确允许上传 DeepSeek 的文件；不接受任意路径、子目录、符号链接输入或覆盖已有文件。不要让不可信本地进程写入该目录。工具批准依赖客户端，这不是 OS 沙箱。实际 Zed SSH 会话需确认 MCP 在本机启动；外部 Agent 和远程终端可能使用不同的 MCP 配置。


## CLI

```bash
ds search "rust mcp server" --count 5
ds search "site:github.com rust" --json
ds search "deepseek" --min-rerank 1.5 --min-authority 3 --domain deepseek.com
echo "rust mcp server" | ds search            # 从 stdin 读取查询
ds fetch "https://example.com" --max-chars 20000
ds fetch url1 url2 url3                        # 批量：页面之间用 --- 分隔
ds fetch --input urls.txt --output pages.md    # 每行一个 URL，# 开头为注释
cat urls.txt | ds fetch                        # 从 stdin 批量读取
ds balance
ds opencode                                    # OpenCode Go 额度窗口
ds opencode --json                             # 结构化输出
ds usage                                       # 调用次数与预估费用
ds cache list [keyword]                        # 查看缓存请求
ds doctor
```

`ds balance` 通过 `GET /user/balance` 读取账户余额：

```
available: yes
CNY
  total balance:     93.80
  granted balance:   0.00
  topped-up balance: 93.80
```

不实现余额接口的兼容网关会返回 404。

### OpenCode Go 额度

`ds opencode` 直连公开的 OpenCode 代理（`GET https://opencode.ai/zen/go/v1/usage`），输出各额度窗口已用百分比：

```
rolling   7%  ok  resets 2026-10-23 10:53 UTC
weekly    3%  ok  resets 2026-10-26 00:00 UTC
monthly   1%  ok  resets 2026-11-23 05:35 UTC
```

上游只提供这三个百分比，没有按模型/按日的拆分、token 数、费用或套餐名。本地 session 代理不转发该路由，因此请求始终发往 `opencode.ai`。`--json` 输出结构化结果，`--output` 写入文件；额度持续变化，所以不做缓存。

OpenCode Go 的 key 使用独立的加密文件（`credentials-opencode`），`OPENCODE_API_KEY` 可覆盖：

```bash
ds opencode set-key
ds opencode import --dotenv ~/.env --name OPENCODE_API_KEY
ds opencode show
ds opencode path
ds opencode clear
```

### 批量抓取

`fetch` 接受任意数量的 URL（命令行参数、`--input` 文件或管道 stdin）。页面按顺序抓取，并以 `---` 分隔拼接；单个 URL 失败不会中止整批——错误写入 stderr，`--json` 模式下标记为 `{"url": ..., "error": ...}`，只要有失败，退出码就是 9。

### 缓存

搜索和抓取响应会缓存在本地（默认 TTL 24 小时），以节省计费调用并加速重复请求。缓存键使用归一化后的查询（去首尾空白、转小写、合并连续空白），因此细微的拼写差异仍能命中。条目保存原始请求，可按关键词检查：

```bash
ds cache stats                 # 条目数、大小、过期时间
ds cache list                  # 所有缓存请求，最新在前
ds cache list deepseek         # 关键词过滤（不区分大小写）
ds cache show deepseek         # 输出匹配条目的完整内容
ds cache clear                 # 删除所有条目
ds cache path                  # 打印缓存目录
ds search "..." --no-cache     # 单次调用绕过缓存
ds search "..." --refresh      # 强制重新请求并更新缓存条目
```

默认位置：`~/.cache/ds-tools`（Linux）、`%LOCALAPPDATA%\ds-tools`（Windows）。缓存问题不会导致请求失败——损坏的条目只视为未命中。

### 用量统计

每次 search/fetch/balance 调用（CLI 和 MCP）都会追加到 `~/.local/share/ds-tools/usage.jsonl`（Linux）。`ds usage` 聚合日志：调用次数、失败次数、缓存命中（免费）、计费调用，以及按每 1000 次成功调用 ¥5 估算的费用。余额查询和缓存命中不计费；失败调用不计费。

`--since YYYY-MM-DD` / `--until YYYY-MM-DD` 按 UTC 日期筛选（含首尾）；`--last 30d` 选择相对窗口（支持 `d`、`w`、`m`、`y`，其中 `m` = 30 天，`y` = 365 天）。`--group-by day|week|month` 按天/周/月分桶，周从周一开始；没有调用的桶不会输出。使用 `--group-by` 时，`--json` 返回桶数组而不是单个汇总。

```bash
ds usage --last 30d
ds usage --since 2026-09-01 --until 2026-09-30 --group-by day
ds usage --last 6m --group-by month --json
```

### 退出码

| 退出码 | 含义 |
| --- | --- |
| 0 | 成功 |
| 1 | 其他错误（配置、凭据、I/O） |
| 2 | CLI 用法错误（clap） |
| 3 | 网络不可达 |
| 4 | 超时 |
| 5 | 认证失败或被拒绝（401、403） |
| 6 | 余额不足（402） |
| 7 | 触发限流（429） |
| 8 | 其他 API 错误（400、404、5xx、解码失败） |
| 9 | 批量抓取部分失败 |

## 凭据

DeepSeek 使用 `credentials`，OpenCode Go 使用 `credentials-opencode`，两者都是平台配置目录下的加密文件：

- Linux：`~/.config/ds-tools/credentials`、`~/.config/ds-tools/credentials-opencode`
- Windows：`%APPDATA%\ds-tools\credentials`、`%APPDATA%\ds-tools\credentials-opencode`

每个 key 各有三种配置方式：

```bash
# 交互式：stdin 是终端时隐藏输入
ds config set-key

# 脚本 / agent：从 stdin 读取
grep -E '^DEEPSEEK_API_KEY=' ~/.env | cut -d= -f2- | ds config set-key --stdin

# 推荐的 agent 方式：从 dotenv 文件导入，密钥不进入 argv
ds config import --dotenv ~/.env --name DEEPSEEK_API_KEY
```

将 `~/.env` 替换为存放密钥的 dotenv 文件。环境变量 `DEEPSEEK_API_KEY` 会覆盖已存储的凭据；OpenCode Go 对应命令为 `ds opencode set-key` / `ds opencode import`，环境变量为 `OPENCODE_API_KEY`。密钥永远不会被打印；`config show` 只显示掩码值，API 错误信息在展示前也会清除密钥内容。`config path` 打印配置和两个凭据文件位置。

**威胁模型：** 文件使用由机器 ID 和用户名派生出的密钥加密，复制到另一台机器无法直接解密。它不能防御以同一用户（或 root）身份运行并刻意解密的进程。

## 配置

`~/.config/ds-tools/config.toml`（可选；以下为默认值）：

```toml
base_url = "https://api.deepseek.com"
timeout_s = 35
default_count = 10
default_max_chars = 300
min_interval_ms = 200   # 进程内 API 节流；0 表示关闭

[cache]
enabled = true
ttl_s = 86400
# dir = "/path/to/cache"   # 默认：平台缓存目录

[usage]
enabled = true
```

`min_interval_ms` 设置当前进程内 API 请求的最小间隔（默认 200ms，即 5 QPS）。缓存命中不触发限流；设为 0 可关闭节流。

`ds config show` 打印生效配置、掩码后的密钥及其来源。

## 开发

```bash
cargo fmt --check
cargo test
cargo build --release
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
```

普通 PR 仅运行格式检查和 Linux 测试；Tag 发布构建 Linux、Windows GNU、macOS Intel 和 ARM64 产物。

## 发布

创建 tag 并推送到两个 remote：

```bash
git tag v0.7.0
git push origin v0.7.0
```

`CI and Release` 工作流构建所有发布产物、生成校验和并更新软件包清单。

## 目录结构

```
src/
  main.rs         入口、命令分发和退出码映射
  cli.rs          clap 定义
  commands.rs     CLI 子命令实现
  config.rs       config.toml 加载和平台路径
  credentials.rs  加密凭据存储（每个 provider 一个文件）
  api.rs          DeepSeek Search/Fetch/Balance 客户端、重试、类型化错误
  opencode.rs     OpenCode Go 额度客户端
  cache.rs        带关键词检查的本地响应缓存
  usage.rs        本地用量日志和费用估算
  mcp.rs          stdio MCP 服务器
  mcp_media.rs    显式授权的本地媒体工具
  output.rs       输出渲染、截断和文件写入
```

## 许可证

以下两种许可证任选其一：[MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE)。

## DeepSeek 多媒体 CLI（v0.7.0）

```powershell
ds asr speech.wav --output transcript.txt
ds asr speech.ogg --json
ds ocr document.pdf --output document.md
ds ocr image.png --purpose rich_layout_recognition --json
ds tts "你好，DeepSeek" --voice stella --output speech.wav
ds tts --input document.md --voice tide --output document.wav
```

沿用原有 DeepSeek API Key 和 base_url。ASR 支持 PCM16 WAV/Ogg Opus（8 MiB、120 秒）；OCR 支持文档和图片（100 MiB、1000 页），保留布局标记，部分页面截断时返回退出码 9。TTS 支持全文 HTTP 调用与 WAV/PCM 输出，不包括 WebSocket。新命令拒绝覆盖已有输出文件，不缓存上传文件或合成音频，不自动重试可能已扣费的请求。usage 记录媒体调用次数，旧费用估算仅包含 Search/Fetch。五项 API 均提供 CLI 与 MCP 接口。官方文档：[ASR](https://api-docs.deepseek.com/zh-cn/guides/asr/)、[OCR](https://api-docs.deepseek.com/zh-cn/guides/ocr/)、[TTS](https://api-docs.deepseek.com/zh-cn/guides/tts/)。

### 从 seekfetch 迁移

先关闭旧程序。首次使用 `ds` 时自动将旧 `seekfetch` 配置、缓存和用量目录复制到缺失的 `ds-tools` 目录；不覆盖已有新目录，不删除旧数据，不复制符号链接。凭据加密参数保持不变，但早于 macOS UUID 修复的凭据可能需要重新录入。旧命令不提供别名；MCP 配置中的命令请改为 `ds` 或其绝对路径。用户自定义缓存路径保持原配置。
