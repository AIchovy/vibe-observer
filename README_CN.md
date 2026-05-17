<div align="center">
  <img src="crates/observer-app/icons/icon.png" width="128" alt="Vibe Observer" />

  # Vibe Observer

  **Claude Code 的本地 profiler。**
  看清每一个 token 花在哪里,找到瓶颈,然后修掉它。

  [![License](https://img.shields.io/badge/license-MIT-orange.svg)](LICENSE)
  [![Platform](https://img.shields.io/badge/platform-macOS%2012%2B-lightgrey.svg)](#-快速开始)
  [![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-blueviolet.svg)](https://tauri.app)
  [![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org)

  [English](README.md) · **中文**

</div>

---

## 📸 产品速览

<div align="center">
  <img src="screenshots/screen1.png" alt="Dashboard · 成本归因" width="92%" />
  <p><sub><b>Dashboard。</b>订阅模式视角 + 30 天成本趋势,顶部为今日 / 本月 / 累计,下方是归因 Tab。数字是 API 价等值,不是你真实付的钱。</sub></p>
</div>

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="screenshots/screen2.png" alt="Token 细节" />
      <p><sub><b>Token 细节。</b>99.9% 缓存命中率。input / output / cache_read / cache_write 每日堆叠分布,外加一段对"cache_write 为什么也要钱"的解释。</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="screenshots/screen3.png" alt="行为分析" />
      <p><sub><b>行为分析。</b>工具调用周 × 小时热力图、Top 工具调用频次、$/tool 成本效率排行,把上下文重 / 卡死的 session 顶出来。</sub></p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="screenshots/screen4.png" alt="Session 详情 · Gantt 时间轴" />
      <p><sub><b>Session 详情 · Gantt 时间轴。</b>深红色条是 top 10% 慢的 span —— 一眼能看到 6 分钟的 <code>AskUserQuestion</code> 堵在中间。点击任意条跳到下方对话对应步骤。</sub></p>
    </td>
    <td width="50%" valign="top">
      <img src="screenshots/screen5.png" alt="菜单栏 popover" />
      <p><sub><b>菜单栏 popover。</b>今日 / 本月 / ROI · hook 健康 · 最贵 session · 循环聚集预警 —— 不用切到主窗就能看。</sub></p>
    </td>
  </tr>
</table>

---

## 为什么做这个

Claude Code 让人写得快,也让人**花得不知不觉**。一个偏 Opus 的长 session
可以等价烧掉几百美元的 API 费用,而你通常要等账单到了或者撞上 rate limit
才意识到。

社区已有的工具都停在表面 — `ccusage` 给你看日累计、`claude-replay` 让你
回放对话、`Mnemo` 帮你做记忆 — 但都没回答真正重要的问题:

> **哪个 session 贵?为什么贵?该怎么改?**

Vibe Observer 是那一层缺位。它把 Claude Code 的每个 hook 事件捕获到本地
SQLite,重建对话流,把成本按"项目 / 模型 / 工具 / session"拆开归因,自
动识别循环和失败聚集,并用 Gantt 时间轴让你**一眼看到秒数(和钱)花在哪
里**。

**全部数据留在本机**,零遥测,永远不上传。

## ✨ 核心能力

- 🔒 **真正本地** — 纯 SQLite 落盘。透明度面板可以审计 Observer 在你机器
  上做过的每一个动作。
- ⚡ **零配置安装** — 欢迎页一键写入 15 个 Claude Code hook 事件到
  `~/.claude/settings.json`,带 diff 预览和自动备份。每次启动自动 reconcile,
  其他工具的 hook **字节级保留**。
- 💰 **成本归因** — 今日 / 本月 / 全部时间,按 **项目 / 模型 / session /
  工具** 拆分。Worktree 自动归到父项目下(`/my-project/.claude/worktrees/foo`
  → `/my-project · foo`)。
- 📊 **Token 细节** — 每个模型的 input / output / cache_read / cache_write,
  cache 命中率,token 消耗 Top 10 session,30 天堆叠趋势。
- 🔍 **行为分析** — 工具调用热力图(周 × 小时),最常访问文件 + 按 session
  下钻,重复读 / 失败聚集预警,$/tool 效率排行。
- 💬 **真实对话回放** — 每个 session 以聊天形式呈现:用户 prompt、assistant
  回复、tool_use、tool_result。再叠一个 Gantt 时间轴显示每一步的真实墙
  钟耗时,带"跳到下一个慢 span"快捷键。
- 🎯 **订阅识别** — 自动判断你是 API-key 用户还是订阅用户。订阅模式下显
  示"**5.3× 回本** vs 你的 \$200/月",而不是误导性的"你花了 \$1000" —
  数字是 API 价等值,代表你**从订阅里榨出多少价值**,不是欠款。
- 🐚 **菜单栏常驻** — macOS tray 图标 + 点击弹出 popover 看摘要。关闭主
  窗口后 app 继续后台采集。右键 tray → Open / Quit。

## 🚀 快速开始

### 前置

- macOS 12 Monterey 或更高(Windows 后续支持)
- [Rust](https://rustup.rs/) stable
- [Node.js](https://nodejs.org/) 20+ 与 [pnpm](https://pnpm.io/)
- [Tauri CLI](https://tauri.app):`cargo install tauri-cli --version "^2"`

### 源码运行

```bash
git clone https://github.com/your-org/vibe-observer.git
cd vibe-observer
pnpm install
cargo tauri dev
```

首次启动会展示对 `~/.claude/settings.json` 的修改 diff,确认一键应用。
原配置会自动备份。

### 生产构建

```bash
cargo tauri build --no-bundle    # 纯二进制,最快
cargo tauri build                # 完整 .app(用于分发)
```

打包好的 `.app` 在 `target/release/bundle/macos/`。

## 🏗 工作原理

```
┌──────────────────────────────────────────────────────────────┐
│ Claude Code(CLI · 桌面 · IDE 共用 ~/.claude/)                │
└────────────────────┬─────────────────────────────────────────┘
                     │ hook 事件(订阅 15 个)
                     ▼
       ┌──────────────────────────────────┐
       │ observer-hook  ~1.5MB Rust 二进制│  高频事件用 async,
       │ stdin → SQLite raw_events → 退出 │  绝不阻塞 Claude
       └────────────────────┬─────────────┘
                            ▼
       ┌────────────────────────────────────────┐
       │ ~/Library/Application Support/         │
       │ VibeObserver/observer.db(SQLite WAL)   │
       └────────────────────┬───────────────────┘
                            ▲      ▲
                            │      │ JSONL 回填
                            │      │ (~/.claude/projects/)
       ┌────────────────────┴──────┴────────────┐
       │ observer-app(Tauri 2 + React + Vite)   │
       │  Dashboard   · Session 详情             │
       │  Trace 时间轴 · 透明度 · Popover         │
       └────────────────────────────────────────┘
```

四个 Rust crate + 一个前端:

- **`observer-core`** — SQLite schema、migration、价格表。
- **`observer-hook`** — Claude Code 每次触发事件时启动的小二进制;读
  stdin、写一行、退出。
- **`observer-ingest`** — JSONL 解析 + 物化层。把 `raw_events` 幂等地
  投影到 `sessions / messages / tool_calls / compactions` 等类型化表。
- **`observer-app`** — Tauri 2 应用;前端在 `src/`。

成本在 **message 层级**按 Anthropic 公开价格计算,跨 session、跨日聚合
始终对得上。Worktree 在查询时通过单条 SQL 表达式归一,所以数据层保持
简单。

## 📊 vs. 同类工具

| | ccusage | claude-replay | Mnemo | OTel | Anthropic Dreaming | **Vibe Observer** |
|---|:-:|:-:|:-:|:-:|:-:|:-:|
| 纯本地 | ✅ | ✅ | ✅ | ❌(需 Grafana) | ❌(云端) | ✅ |
| 成本归因 | 基础 | ❌ | ❌ | ❌ | ✅ | ✅ 深入 |
| Session 时间线 | ❌ | ✅ | ❌ | ❌ | ❌ | ✅ |
| Gantt trace | ❌ | ❌ | ❌ | 部分 | ❌ | ✅ |
| 行为信号(循环、失败、文件颠簸) | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| 订阅模式叙事 | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| Subagent 可见 | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ |
| 用户可审计 | ❌ | ❌ | ❌ | 部分 | ❌ | ✅ |
| 一次安装,不碎片化 | ❌ | ❌ | ❌ | ❌ | ✅ | ✅ |

## 🗺 路线图

**Phase 1 — 可观测性**(当前)
Dashboard、Session 详情、Trace 视图、透明度面板、菜单栏 popover。

**Phase 2 — Token Optimizer**(规划中)
从重复模式自动生成 `CLAUDE.md` / Skill。`PreCompact` 自定义压缩。
Cache 命中率优化建议("把这 3 段挪到 CLAUDE.md 顶部,每月省 \$X")。
循环读取实时检测 + 可选的 `PreToolUse` 拦截。

**Phase 3 — 跨 session 记忆**
对决策、报错修复、被否方案做本地语义索引,避免每个新 session 都从头探索。

Windows 支持、签名 & 公证 `.app` 分发包都在 [issues](../../issues) 跟踪。

## 🤝 参与贡献

欢迎 issue / PR。设计文档在 [`docs/superpowers/specs/`](docs/superpowers/specs/),
每条主要数据路径都有书面设计。`cargo test --workspace` 跑测试,
`pnpm build` 跑前端。

## 📄 License

[MIT](LICENSE) © Vibe Observer 贡献者

## ⚠️ 免责声明

Vibe Observer 是**独立第三方工具**,**不**由 Anthropic 开发也不与
Anthropic 关联。"Claude" 与 "Claude Code" 是 Anthropic 的商标。
