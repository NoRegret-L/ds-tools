# 单后端搜索设计：OpenAI 默认、DeepSeek 可选

- 日期：2026-12-17
- 版本目标：v0.11.0
- 状态：已批准

## 1. 背景与目标

v0.10.0 实现了 `auto` 多提供商并发聚合：DeepSeek 与 OpenAI 同时查询，按 URL 去重，结果带 `providers` 来源标记，单侧失败保留另一侧。

用户决策：ChatGPT（OpenAI SIWC）搜索作为默认搜索结果，DeepSeek 作为显式可选项，其他能力保持不变，**不再需要聚合搜索**。

目标：

1. `ds search` 与 MCP `search` 默认只走 OpenAI。
2. `--provider deepseek`（MCP `provider: "deepseek"`）显式使用 DeepSeek。
3. 删除 `auto`、聚合、去重、`providers` 来源标记和部分失败警告相关的全部逻辑与契约。
4. 其他命令（fetch、ASR、OCR、TTS、balance、opencode、cache、usage、config、doctor）保持 v0.10.0 行为。
5. CLI 与 MCP 继续共用同一个搜索核心用例（单契约、双入口）。

## 2. 非目标

- 不删除 `deepseek_search` 旧 MCP 工具（保持固定 DeepSeek 的历史契约）。
- 不改变 SIWC 授权流程、缓存键规则、用量统计口径。
- 不引入新依赖。
- 不保留任何形式的自动降级或回退。

## 3. 架构不变

```
CLI (cli.rs/commands.rs) ─┐
                          ├─> search.rs 单一用例 ─> openai.rs 或 api.rs（DeepSeek）
MCP (mcp.rs) ─────────────┘
```

依赖方向保持向内：`search.rs` 不依赖 CLI/MCP 框架；`Provider` 不派生 `clap::ValueEnum`，转换在 `cli.rs` 完成。

## 4. 接口与行为变更

### 4.1 `src/search.rs`

- `enum Provider { Openai, Deepseek }`，删除 `Auto`。默认值为 `Openai`。
- `Request` 删除 `model` 之外无需变更；`Outcome` 删除 `warnings: Vec<String>`。
- `execute()`：

  ```
  validate() -> match provider {
      Openai   => run_openai(config, &request).await?
                     .ok_or_else(|| anyhow!("OpenAI search unavailable: {hint}")),
      Deepseek => run_deepseek(config, &request).await?
                     .ok_or_else(|| anyhow!("DeepSeek unavailable: {hint}")),
  }
  ```

- 删除 `aggregate()`、`HashMap` 导入、`tokio::join!` 并发分支、`providers.clear()` 与 `providers.push()`。
- `run_openai(config, request)` 去掉 `auto` 参数：不再静默返回 `Ok(None)`，未授权/未选模型直接 `Err`，错误信息包含：

  `OpenAI search requires local ChatGPT authorization and a model: run ds openai login, then set --model or DS_OPENAI_MODEL; or use --provider deepseek`

- `run_deepseek(config, request)` 去掉 `auto` 参数，未配置 key 直接 `Err`：

  `DeepSeek is not configured; run ds config set-key, or use --provider openai`

- `validate()` 保留：
  - `need_content` / `min_rerank` / `min_authority` 仅允许 `Deepseek`；
  - `model` 仅允许 `Openai`；
  - `query` 非空、`count` 在 1..=50。

### 4.2 `src/openai.rs`

- `pub fn search(query, explicit_model, cache, mode)` 删除 `auto` 参数；删除两处 `if auto { return Ok(None); }` 逻辑。
- `search_results()` 中 `SearchResult { providers: Vec::new(), .. }` 随之删除字段。
- 请求体、流解析、去重（OpenAI 自身 URL 去重）、`clean_snippet` 保持不变。

### 4.3 `src/api.rs`

- `SearchResult` 删除 `pub providers: Vec<String>` 字段及其 serde 属性。
- 已有缓存条目中残留的 `providers` 键由 serde 忽略，无需迁移。

### 4.4 `src/output.rs`

- `search_value()` 删除 `providers`、`snippet`、`site_name`、`date` 的封装条件（这些此前仅在 providers 非空时输出）；改为无条件按 `Option` 输出 `snippet`/`site_name`/`date`。
- `render_search()` 删除文本 `[providers]` 行。
- `render_search()` 的 JSON 路径改为先经 `search_value()` 再序列化，统一应用 `max_chars`，使 CLI 与 MCP 使用同一渲染契约。

### 4.5 `src/cli.rs`

- `Search.provider` 默认值改为 `"openai"`，`parse_provider()` 只接受 `openai` / `deepseek`；`auto` 被拒绝并提示二选一。
- 更新 help 文案：OpenAI 为默认、DeepSeek 为显式可选。

### 4.6 `src/commands.rs`

- `search()` 删除 OpenAI 专用 JSON 分支，统一调用 `output::render_search(&outcome.results, max_chars, json)`。
- 删除 `outcome.warnings` 的 stderr 输出循环。

### 4.7 `src/mcp.rs`

- `tool_definitions()`：
  - `search` 工具的 `provider` 枚举改为 `["openai","deepseek"]`，默认 `openai`；
  - `count` 描述改为“单后端结果上限 (1-50)”
  - 删除“per provider / deduplicated / providers provenance / auto may return twice”等描述。
- `call_tool()`：
  - `search` 缺失 provider 时默认 `Openai`；`deepseek_search` 仍默认 `Deepseek`；
  - 删除 `auto` 分支。
- `search_tool_success()` 删除 warnings 追加逻辑。
- 测试更新：`tools_list`、`unified_search_defaults...`、`partial_search_warnings...` 等用例改为验证新默认与“无 warnings”。

### 4.8 文档

- `README.md`、`README.zh-CN.md` 搜索章节改写：默认 OpenAI、显式 DeepSeek、无聚合/去重/providers、OpenAI 前置条件（授权、模型、代理）。
- `docs/PARITY.md` 如涉及 auto/providers 描述同步更新。

## 5. 缓存与统计

- 缓存：`cache::search`（DeepSeek）与 `cache::openai_search`（OpenAI）保持独立键空间。
- 用量：`usage::KIND_SEARCH`（DeepSeek）与 `KIND_OPENAI_SEARCH`（OpenAI）保持分开；OpenAI 不计费估算。

## 6. 测试计划

1. `search.rs`：删除 `auto_*` 聚合/去重/warnings 用例；新增：
   - 默认 provider 为 `Openai`；
   - `Deepseek` 与 `Openai` 分别走单一后端；
   - `model` 与 DeepSeek 冲突、`need_content` 等与 OpenAI 冲突时 `validate()` 报错；
   - OpenAI / DeepSeek 各自“未配置”的错误信息包含可操作提示，且不回退到另一后端。
2. `mcp.rs`：工具清单、默认 provider=`openai`、`deepseek_search` 无 provider 字段、无 warnings。
3. `cli.rs`：`ds search` 默认解析为 `Openai`；`--provider auto` 被拒绝；`--provider deepseek/openai` 正常。
4. `openai.rs` / `output.rs`：适配签名与渲染变更，GPU 无关。
5. 验证：`cargo fmt --check`、`cargo test --release --locked`、`cargo build --release --locked`、CLI smoke、手动 `ds search` 双后端实测。

## 7. 版本与发布

- `Cargo.toml` / `Cargo.lock` 升到 `0.11.0`。
- 按项目规则：直接在 `main` 修改；CI 全绿后打 `v0.11.0` tag，走既有完整发布矩阵发布正式版；不创建其他分支。

## 8. 风险与回滚

- 风险：用户未配置 OpenAI 授权/模型时，默认 `ds search` 会失败（设计如此，错误信息给出替代路径）。
- 回滚：`git revert` 发布标签对应提交，或重新打回 v0.10.x；无数据迁移问题（缓存条目多出的 `providers` 字段被 serde 忽略）。
