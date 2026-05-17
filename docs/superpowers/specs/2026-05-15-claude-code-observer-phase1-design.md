# Claude Code Observer — Phase 1 (本地可观测性 Dashboard) 设计文档

**日期:** 2026-05-15
**范围:** v1 第一期,仅 Dashboard 可观测性层。Token Optimizer (Phase 2) 不在本文档内。

---

## 1. 目标与非目标

### 1.1 目标
- 给独立开发者一个本地、透明、可控的 **"Claude Code 的 Profiler"**:看清楚每个 session 的成本/Token/行为/低效模式
- **数据不出本机**,SQLite 单文件存储
- **零侵入安装**:自动写入 hook 配置,卸载时一键回滚
- 同时服务 **API Key 用户**(看美元成本)和 **订阅制用户**(看 Token 量 + 估值)

### 1.2 非目标(Phase 1 不做)
- Token Optimizer 全部 6 项功能(CLAUDE.md 生成、Skill 生成、PreCompact 定制压缩、按需上下文注入、Cache 优化建议、异常拦截)→ Phase 2
- 跨 session 语义记忆 + nomic-embed-text → Phase 2
- License 验证 / 付费拦截:Phase 1 全功能免费试用(BagelPay 集成留到 Phase 2 一起做)
- Windows 平台 → v1.x
- Claude Code Web 版(claude.ai/code)→ 物理上不可能,Web 端无本地 hook 也无 JSONL

### 1.3 衡量成功的指标
- 首次启动到看到第一屏 Dashboard 数据 < 30s(JSONL 1 个月历史回填 + Today 卡片渲染)
- observer-hook 单次执行 < 30ms p95(不能成为 Claude Code 的性能负担)
- 一次"准实时刷新"的端到端延迟 ≤ 2s(Hook 触发 → Dashboard 数字变化)
- App 安装包 < 10MB
- 卸载后用户的 settings.json 应与安装前**字节级相同**(自动备份 + 精确还原)

---

## 2. 用户模式

Phase 1 同时支持两种模式,Dashboard 仅 UI 略有差异。

| | API Key 模式 | 订阅制模式 |
|---|---|---|
| 检测方式 | macOS Keychain 有 `anthropic-api-key` | Keychain 无 key |
| Today 卡片 | 今日花费 (USD) + 净节省 | Token 消耗量 + "估值 ≈ $X (订阅利用率 N×)" |
| 告警阈值 | 按美元设置 | 按 Token 量设置 |
| 模型分拆 | $ 占比 | Token 占比 |
| 净节省金额行 | 显示(Phase 1 固定 $0,因尚无 Optimizer) | 不显示 |

**手动切换:** 设置页提供单选,覆盖自动检测结果。

**估值算法(订阅模式):** `估值 = Σ(本月各模型 Token × pricing.json 单价)`,以"如果按 API 计费应付多少"为参考,直接展示在"本月概览"卡片。

---

## 3. 系统架构

### 3.1 组件视图

```
┌─────────────────────────────────────────────────────────┐
│ Claude Code (CLI / Desktop / IDE 共享 ~/.claude/)        │
└─────────────────┬───────────────────────────────────────┘
                  │ subprocess spawn + stdin JSON
                  ▼
┌─────────────────────────────────────────────────────────┐
│ observer-hook  (Rust 静态链接二进制, ~1.5MB)             │
│   parse stdin JSON → INSERT INTO raw_events → exit       │
│   < 30ms p95, 完全不阻塞 Claude Code                     │
└─────────────────┬───────────────────────────────────────┘
                  │ SQLite WAL
                  ▼
┌─────────────────────────────────────────────────────────┐
│  ~/Library/Application Support/VibeObserver/observer.db  │
│  ┌──────────────┐  ┌──────────────────────────────────┐  │
│  │ raw_events   │→ │ 物化表: sessions / tool_calls /  │  │
│  │ (firehose)   │  │ messages / compactions / projects│  │
│  └──────────────┘  └──────────────────────────────────┘  │
└─────────▲──────────────────────────────────▲────────────┘
          │ JSONL 回填                       │ 物化任务
          │                                   │
┌─────────┴──────────────────┐    ┌──────────┴─────────────┐
│ observer-ingest             │    │ Materialization        │
│ (扫 ~/.claude/projects/)    │    │ (App 内, idle / 2s)    │
└─────────────────────────────┘    └────────────────────────┘
          ▲
          │ Tauri commands
          │
┌─────────┴──────────────────────────────────────────────┐
│ observer-app (Tauri 2.x + React + shadcn/ui + motion)   │
│   Dashboard / Session 详情 / 设置 / 透明度面板          │
└─────────────────────────────────────────────────────────┘
```

### 3.2 Workspace 结构

```
vibe-observer/
├── Cargo.toml                  # workspace root
├── crates/
│   ├── observer-core/          # 共享类型 / DB schema / migrations / pricing 计算
│   ├── observer-hook/          # 独立二进制: 读 stdin → 写 raw_events
│   ├── observer-ingest/        # JSONL 解析 + 历史回填 + 物化任务
│   └── observer-app/           # Tauri 后端 + commands
├── src/                        # React 前端 (Vite)
│   ├── pages/
│   │   ├── Dashboard.tsx
│   │   ├── Sessions.tsx
│   │   ├── Settings.tsx
│   │   └── Transparency.tsx
│   ├── components/             # shadcn/ui 派生组件
│   └── lib/
└── docs/superpowers/specs/     # 本文档
```

### 3.3 关键非功能性约束

- **不能拖慢 Claude Code**:observer-hook 必须在 30ms 内返回(实测目标 < 10ms)
- **不能丢数据**:hook 进程崩溃也要保证 raw_events 写入是原子的(SQLite 事务)
- **不能污染用户配置**:settings.json 任何写入前必须备份,卸载完全可逆
- **不能让 Observer 自己拖垮用户磁盘**:raw_events 提供"折叠 N 个月前的细粒度事件"维护任务(留好接口,Phase 1 不主动触发)

---

## 4. 数据模型

### 4.1 raw_events (firehose,单一真相源)

```sql
CREATE TABLE raw_events (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    ts            TEXT    NOT NULL,        -- RFC3339, e.g. 2026-05-15T10:23:45.123Z
    event_type    TEXT    NOT NULL,        -- SessionStart | PostToolUse | ...
    session_id    TEXT,                    -- 部分事件(如 Notification)可能为 NULL
    source        TEXT    NOT NULL,        -- 'hook' | 'jsonl'
    payload       TEXT    NOT NULL,        -- JSON, 原始事件 body
    ingest_ts     TEXT    NOT NULL,        -- 写入数据库的时刻(可能晚于 ts)
    dedup_key     TEXT    UNIQUE           -- 用于 JSONL 回填去重,Hook 路径下为 NULL
);
CREATE INDEX idx_raw_events_session ON raw_events(session_id);
CREATE INDEX idx_raw_events_ts ON raw_events(ts);
CREATE INDEX idx_raw_events_type ON raw_events(event_type);
```

**dedup_key 规则:** JSONL 来源时 = `sha256(session_id || ts || event_type)[:16]`。Hook 来源时为 NULL(实时事件不会重复)。

**约定:** raw_events **永远 append-only**。物化逻辑出错可重跑,不丢真相。

### 4.2 物化表

```sql
CREATE TABLE sessions (
    session_id        TEXT PRIMARY KEY,
    project_path      TEXT,              -- 从 SessionStart 或 CwdChanged 提取
    started_at        TEXT NOT NULL,
    ended_at          TEXT,              -- NULL 表示进行中
    model             TEXT,              -- 主模型(出现最多的)
    input_tokens      INTEGER DEFAULT 0,
    output_tokens     INTEGER DEFAULT 0,
    cache_read_tokens INTEGER DEFAULT 0,
    cache_write_tokens INTEGER DEFAULT 0,
    cost_usd          REAL DEFAULT 0,
    tool_call_count   INTEGER DEFAULT 0,
    compact_count     INTEGER DEFAULT 0,
    file_changes      INTEGER DEFAULT 0,
    context_peak_pct  REAL,              -- session 期间 context 窗口峰值占比
    materialized_at   TEXT NOT NULL
);

CREATE TABLE tool_calls (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id        TEXT NOT NULL,
    seq               INTEGER NOT NULL,  -- session 内序号
    tool_name         TEXT NOT NULL,     -- Read | Write | Bash | Edit | Grep | ...
    started_at        TEXT NOT NULL,
    duration_ms       INTEGER,
    input_summary     TEXT,              -- 截断到 200 字符,用于 Session 详情快览
    success           INTEGER,           -- 0/1, 工具是否报错
    raw_event_id      INTEGER REFERENCES raw_events(id),
    UNIQUE(session_id, seq)
);
CREATE INDEX idx_tool_calls_session ON tool_calls(session_id);
CREATE INDEX idx_tool_calls_tool ON tool_calls(tool_name);

CREATE TABLE messages (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id        TEXT NOT NULL,
    seq               INTEGER NOT NULL,
    ts                TEXT NOT NULL,
    model             TEXT NOT NULL,
    input_tokens      INTEGER,
    output_tokens     INTEGER,
    cache_read_tokens INTEGER,
    cache_write_tokens INTEGER,
    latency_ms        INTEGER,
    cost_usd          REAL,
    UNIQUE(session_id, seq)
);
CREATE INDEX idx_messages_session ON messages(session_id);

CREATE TABLE compactions (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id        TEXT NOT NULL,
    ts                TEXT NOT NULL,
    tokens_before     INTEGER,
    tokens_after      INTEGER,
    raw_event_id      INTEGER REFERENCES raw_events(id)
);
CREATE INDEX idx_compactions_session ON compactions(session_id);

CREATE TABLE projects (
    path              TEXT PRIMARY KEY,    -- absolute, normalized
    display_name      TEXT,                -- basename, 用户可改
    first_seen        TEXT NOT NULL,
    last_seen         TEXT NOT NULL
);

CREATE TABLE pricing_models (
    model_id          TEXT PRIMARY KEY,    -- e.g. 'claude-sonnet-4-6'
    input_per_mtok    REAL NOT NULL,
    output_per_mtok   REAL NOT NULL,
    cache_read_per_mtok  REAL NOT NULL,
    cache_write_per_mtok REAL NOT NULL,
    valid_from        TEXT NOT NULL        -- 用于历史计费(模型旧价)
);

-- 透明度面板专用: Observer 自己写过什么
CREATE TABLE transparency_log (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    ts            TEXT NOT NULL,
    actor         TEXT NOT NULL,        -- 'hook' | 'ingest' | 'app' | 'materialize'
    action        TEXT NOT NULL,        -- 'insert_raw_event' | 'backfill_session' | 'install_hook' | ...
    detail        TEXT,                 -- JSON
    ok            INTEGER NOT NULL,     -- 0/1
    error_msg     TEXT
);
```

### 4.3 物化触发时机

- App 启动后:扫描 `raw_events.id > last_materialized_id`,投影到物化表
- App 运行中:每 2s 轮询一次(配合"准实时"约束)
- App 关闭后:不触发(下次启动时补)
- JSONL 回填中:回填批次完成时触发一次

**物化幂等性:** 每张物化表都从 `raw_events` 重新推导,用 `ON CONFLICT(session_id, seq) DO UPDATE` 等子句。即使重复跑也不会错。

---

## 5. Hook 捕获路径

### 5.1 注册的 Hook 事件(Phase 1 全部 10 个)

| 事件 | 用途 |
|---|---|
| SessionStart | 创建 session 记录、记录 cwd |
| SessionEnd | 标记 session 结束、聚合统计 |
| PreToolUse | 记录工具调用意图(Phase 2 才会做拦截) |
| PostToolUse | 工具结果、耗时、tokens |
| Stop | 一次 Claude 响应结束,捕获模型用量 |
| PreCompact | 压缩前 context 大小 |
| PostCompact | 压缩后 context 大小,算 compaction.tokens_before/after |
| CwdChanged | 项目切换 |
| FileChanged | 文件变更归因 |
| Notification | 系统通知事件,记录但不展示(Phase 2 用) |

### 5.2 observer-hook 二进制规范

**调用约定:**
```
$ observer-hook <EVENT_TYPE>
# stdin: <event JSON, Claude Code 写入>
# stdout: 空(async hook 无返回要求)
# exit code: 永远 0
```

**执行步骤:**
1. 读取 stdin 直到 EOF(超时 5s 防卡死)
2. 解析为 JSON,提取 `session_id` 等关键字段
3. 打开 `~/Library/Application Support/VibeObserver/observer.db`,WAL 模式
4. `INSERT INTO raw_events (ts, event_type, session_id, source, payload, ingest_ts, dedup_key) VALUES (?, ?, ?, 'hook', ?, ?, NULL)`
5. 任何错误 → 写入 `~/Library/Logs/VibeObserver/hook.log`,然后退出 0

**为什么永远 exit 0:** 防止 Observer 的 bug 让用户的 Claude Code 报错。可观测性工具的最高准则是"不能成为系统的故障源"。所有错误只进 log 文件,不向 Claude Code 进程冒泡。

### 5.3 二进制路径与配置

App 首次启用 hook 时:
1. 把 `observer-hook` 从 App bundle 复制到 `~/.claude/bin/observer-hook` (chmod 755)
2. 在 `~/.claude/settings.json` 写入:

```jsonc
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": ".*",
        "hooks": [
          {
            "type": "command",
            "command": "$HOME/.claude/bin/observer-hook PostToolUse"
          }
        ]
      }
    ]
    // ... 其余 9 个事件类似
  }
}
```

**为什么用 `~/.claude/bin/` 而不是 App bundle 路径:** 用户可能把 App 移动到不同位置 / 用 brew cask 管理 / 更新 App。`~/.claude/bin/` 是稳定路径,App 启动时校验该二进制是否最新,需要时无声更新(版本号比对)。

### 5.4 配置文件冲突合并

用户可能已经为别的工具(Mnemo / 自定义脚本)注册了 hook。处理规则:

1. 读取现有 `settings.json`,如果存在
2. 备份到 `settings.json.observer-backup-<ts>`
3. 对每个事件类型,**追加**我们的 hook,而非覆盖
4. 卸载时识别哪些是我们的:**主识别 = command 字符串以 `$HOME/.claude/bin/observer-hook` 开头**(必然命中,因为路径是我们独占的);**次识别 = 同时维护 `~/.claude/observer-manifest.json` 记录我们注册过哪些位置**,作为防御性双重保险(若用户手改过 command 但忘了删整个 hook entry,manifest 可纠错)
5. **不依赖在 hook entry 内嵌入自定义字段**(Claude Code 是否允许未知字段未明确文档化,避免依赖未声明行为)

### 5.5 Dry-run 验证

欢迎页"一键启用"后立即执行:
1. 写入配置 & 部署二进制
2. 直接 `echo '{"session_id":"_dryrun","event":"test"}' | ~/.claude/bin/observer-hook SessionStart`
3. 查 SQLite,确认 `raw_events` 出现 `session_id='_dryrun'` 的行
4. 删除该测试行
5. 成功 → 显示绿色对勾;失败 → 显示具体错误 + 回滚 settings.json + 给出排查指引

---

## 6. JSONL 历史回填

### 6.1 扫描范围

- 路径:`~/.claude/projects/<project-hash>/*.jsonl`
- 范围:首次启动**全部历史**,带进度条
- 增量:之后启动时仅扫描 `mtime > last_backfill_ts` 的文件

### 6.2 解析规范

Claude Code JSONL 每行一个事件,字段已知:
- `type`: 事件类型(部分重叠 hook 事件名,但 schema 不同)
- `sessionId`, `timestamp`
- `message` / `toolUseResult` / `usage`: 取决于事件类型

回填把 JSONL 事件**映射到 hook 事件 schema**,统一写入 `raw_events`:

| JSONL `type` | 映射为 raw_events.event_type | 备注 |
|---|---|---|
| `user` | (跳过,无成本/性能价值) | |
| `assistant` (带 usage) | `Stop` | 提取 tokens / model / latency |
| `tool_use` (在 assistant 消息内) | `PostToolUse` | seq 从 0 递增 |
| `summary` (compact) | `PostCompact` | |
| 文件首行 meta | `SessionStart` | |

### 6.3 去重策略

每行计算 `dedup_key = sha256(session_id || timestamp || event_type)[:16]`,`INSERT OR IGNORE`。Hook 事件 dedup_key 为 NULL 不冲突,但 hook 路径上的事件如果 JSONL 也有同样的事件,JSONL 这条会被忽略(hook 更"权威")。

### 6.4 进度条 UX

欢迎页底部固定一条进度条:
- 文本:`正在导入历史会话: 312 / 1847 sessions (17%)`
- 完成后变成 `导入完成 · 共 1847 sessions · 跨 47 个项目`
- **不阻塞**进入 Dashboard:用户可以一边导入一边看已经物化的部分

---

## 7. 价格数据

### 7.1 内置 pricing.json

**schema 示例(单价数字仅作 schema 演示,实际值在发布前从 Anthropic 官方价格页拉取):**

```jsonc
{
  "version": "2026-05-15",
  "models": {
    "claude-opus-4-7": {
      "input_per_mtok": 15.0,        // 单位: USD per million tokens
      "output_per_mtok": 75.0,
      "cache_read_per_mtok": 1.5,
      "cache_write_per_mtok": 18.75,
      "valid_from": "2026-01-01"     // ISO date, 用于历史 session 计费
    }
    // 其他模型(Sonnet 4.6 / Haiku 4.5 / 已退役 model 历史价 ...)
  }
}
```

打包进 App bundle 的 `Resources/pricing.json`,启动时复制到 `pricing_models` 表(`INSERT OR REPLACE`)。

### 7.2 远程检查

App 启动后 30s 内静默拉取 `https://observer-pricing.example.com/pricing.json`(域名 v1 之前最终确认),比对 `version` 字段。若有更新:
- 后台下载、写入 `pricing_models`
- 透明度面板记录一条 `actor='app', action='pricing_updated'`
- 失败/离线静默放行(continue with bundled)

### 7.3 历史计费

`pricing_models.valid_from` 用于历史正确性:对一个 2025-12 的 session,应当用 2025-12 的单价,而不是今天的。`cost_usd` 计算:

```sql
SELECT model_id, MAX(valid_from) FROM pricing_models
WHERE model_id = ? AND valid_from <= ?
```

物化时一次性算好 `messages.cost_usd` 和 `sessions.cost_usd`,Dashboard 直接 SUM。

---

## 8. Dashboard UX

### 8.1 Today 总览(顶部)

API Key 模式:
```
┌─────────────────────────────────────────────────────────┐
│ 今日                  本月                  累计          │
│ $1.24                $38.62                $412.55       │
│ ↓ 12% vs 昨日         ↑ 8% vs 上月          47 项目        │
├─────────────────────────────────────────────────────────┤
│ 净节省: $0.00 (Phase 1 暂无 Optimizer · 等下个版本)        │
└─────────────────────────────────────────────────────────┘
```

订阅制模式:
```
┌─────────────────────────────────────────────────────────┐
│ 今日 Token            本月 Token              估值        │
│ 12.4M                 387M                  ≈$385.61     │
│ 输入/输出/缓存比例     45% 缓存命中率           订阅 3.8× 回本 │
└─────────────────────────────────────────────────────────┘
```

### 8.2 第一块:成本归因

四个子卡片(Tab 切换 or 网格):

1. **按项目:** 横向条形排行,Top 10。点击进入项目详情(showing all sessions in that project)
2. **按 Session:** 表格,可按成本/Token/时间排序。"最贵 Top 10"快捷视图
3. **按模型:** 饼图(占比)+ 表格(单价/总量/总费用)
4. **按工具类型:** 饼图,显示 Write/Bash/Read/Edit 等各自的 token & cost 占比

**趋势折线图:** 默认显示近 30 天日花费。X 轴日期,Y 轴 USD(or Token)。异常峰值(超过 3σ)标注红点。

### 8.3 第二块:Token 用量精细化

- **栈柱状图:** 横轴时间(日/周/月切换),纵轴 token 量,栈层 = input / output / cache_read / cache_write
- **Cache 命中率:** 大数字 + 24h 趋势线,旁边带说明"命中率每提升 10%,本月可省 ~$X"(算法:`cache_read_tokens / (input_tokens + cache_read_tokens)`)
- **Session token 时间线:** Session 详情页打开时,横轴为该 session 内的事件 seq,纵轴累积 tokens,点击某一点跳到对应工具调用详情
- **Context 窗口利用率:** 当前进行中 session 的环形进度条(开发期间是估算,因为 Claude Code 未直接 expose 模型 context window 上限,初版用 200k 假设)
- **Top 10 最贵 Session:** 表格,一键展开查看时间线

### 8.4 第三块:行为分析

- **工具调用频率热力图:** 横轴 7×24h,纵轴工具名,色深 = 调用次数。一眼看出"周二下午 3 点最多 Read"这类规律
- **响应延迟分布:** 直方图,标注 P50/P90/P99,过滤器:模型 / 工具
- **错误率:** 三条线 — 429 限流率、工具失败率、5xx 比例;按周聚合
- **文件访问频率排行:** Top 20 文件 + "在 N 个 session 中被读取 ≥3 次"标记(冗余读取信号)
- **循环检测面板:** 已发生的循环模式列表(同一文件 ≥3 读、同一命令连续失败 ≥2)。Phase 1 **仅展示**,不拦截(拦截是 Phase 2)

### 8.5 第四块:透明度面板(Phase 1 重新解读)

由于 Phase 1 没有 Optimizer,这一块的核心是 **"Observer 对自己的事情完全公开"**:

```
当前安装的 Hook(10 个,全部启用)              [全部停用]  [自定义...]
  ☑ SessionStart    最后触发: 2 分钟前
  ☑ PostToolUse     最后触发: 1 秒前 (1,234 次今日)
  ☑ PreCompact      最后触发: 8 小时前
  ...

数据存储位置
  ~/Library/Application Support/VibeObserver/observer.db   1.2 MB
  [打开所在文件夹]  [导出全部为 JSON]  [清空数据]

Observer 自身行为审计(transparency_log,近 100 条)
  10:23:45  hook         insert_raw_event           ok    session=abc123 PostToolUse
  10:23:42  materialize  upsert_sessions            ok    +2 rows
  10:20:11  ingest       backfill_jsonl             ok    file=session-xyz.jsonl, 47 events
  ...

设置
  [☐ 启用远程价格自动更新]   当前价格表版本: 2026-05-15
  [☐ 启用错误日志匿名上报]   默认关闭,完全本地
```

**关键设计意图:** Observer 自己也是个程序,会写文件、读用户数据。这一面板让用户**审计 Observer 自己**——Dreaming(云端黑盒)和 OTel(Grafana 重型)都做不到这一点,这是产品故事的关键差异化在 UI 上的落地点。

---

## 9. 准实时刷新机制

### 9.1 实现方式

observer-hook 是**独立进程**,observer-app 是**另一个进程**。SQLite 的 `update_hook` API 只对**同一连接内**的变更触发,跨进程不工作。因此采用**文件监听 + 轮询双保险**:

- observer-hook 写入 raw_events 后,**额外 `UPDATE` 单行 `ingest_signal` 表**(列 `last_event_id` = 新插入的 raw_events.id);WAL 模式下这会更新 `observer.db-wal` 文件
- observer-app **两条并行通道**:
  - **主通道:** 用 `notify` crate 监听 `observer.db-wal` 的 `Write` 事件(macOS 上 FSEvents,延迟 < 200ms)。收到事件 → `SELECT last_event_id FROM ingest_signal`,与已物化的 max id 比较,有新数据则触发物化 + 前端推送
  - **降级通道:** 一个 2s tick 的轮询,做同样的查询。在 FSEvents 失灵或 WAL checkpoint 期间兜底
- 物化任务完成后:
  1. 通过 Tauri event 通知前端
  2. 前端 React Query 失效相关 key,自动重新查询

**为什么不监听 raw_events 表本身:** 一是无法跨进程监听 INSERT,二是 raw_events 写入频率高,需要 debounce。`ingest_signal` 是一个单行 trigger 表,扮演"跨进程 debounce 信号"角色;observer-app 的内存 throttle(200ms)负责合并连续刷新。

### 9.2 端到端延迟预算

| 阶段 | 预算 |
|---|---|
| Claude Code → observer-hook 启动 | ~5ms(macOS process spawn) |
| stdin 读 + JSON 解析 + INSERT | < 10ms |
| WAL 写入 → FSEvents 触发 | < 200ms |
| App 收到 → 查 ingest_signal → 物化 | < 500ms |
| Tauri event → 前端 React Query | < 100ms |
| **总计** | **~1s,远低于 2s 目标** |

降级到纯轮询时,平均延迟 = 1s + tick/2 = 2s,仍满足约束。

---

## 10. 首次启动与卸载流程

### 10.1 首次启动

```
[Screen 1] 欢迎
  → "Claude Code Observer 是本地 Profiler。我们将做以下事情:"
  → 列表(配 icon):
      • 在 ~/.claude/settings.json 注册 10 个 hook(展示 diff)
      • 在 ~/.claude/bin/ 部署 observer-hook 二进制
      • 创建 ~/Library/Application Support/VibeObserver/observer.db
      • 扫描历史 JSONL 导入数据
  → [自动备份原文件] [一键启用 →]   [仅看 demo 数据]

[Screen 2] 检测
  → 进度: ✓ 找到 ~/.claude/ ✓ 检测 API Key (找到 / 未找到 → 订阅模式)
  → 备份 settings.json (路径展示)
  → 写入 hook 配置
  → 部署 observer-hook
  → Dry-run 验证: ✓ 写入成功

[Screen 3] 数据导入(后台)
  → 进度条: "正在导入 312/1847 sessions ..."
  → 同时显示已可见的 Today 数据
  → [进入 Dashboard]
```

### 10.2 卸载流程

设置 → "完全卸载 Observer" → 弹窗:
```
将要执行:
  • 从 ~/.claude/settings.json 移除 Observer 注册的 10 个 hook
    (其他工具的 hook 保留)
  • 删除 ~/.claude/bin/observer-hook
  • [☐] 同时删除数据库(默认勾保留)

确认后将自动退出 App。
[取消]  [确认卸载]
```

---

## 11. 测试策略

| 层 | 测试类型 | 关键 case |
|---|---|---|
| observer-core | 单元 | SQLite 迁移、价格计算(含历史 valid_from)、JSON schema 解析 |
| observer-hook | 集成 | mock stdin(各 10 个事件类型的真实 sample)→ 验证 raw_events 行;并发场景(50 hook 同时调用,无锁等待) |
| observer-ingest | 集成 | 真实 JSONL fixture(放在 tests/fixtures/jsonl/)→ 验证物化表行数、cost 计算 |
| observer-app | 单元 | Tauri commands snapshot;查询函数对已知数据集的结果 |
| E2E | Playwright on Tauri | 安装流程、Dashboard 渲染、settings.json 还原 |

**关键 fixture:** 准备 1 个完整的小项目 JSONL(≥3 sessions, ≥1 compact, ≥1 工具失败循环)作为 golden fixture,所有 ingest / app 测试都基于它。

---

## 12. 风险与缓解

| 风险 | 缓解 |
|---|---|
| Hook 二进制路径在 App 移动后失效 | 固定到 `~/.claude/bin/`;App 启动时校验+无声更新 |
| 用户 settings.json 已有别工具 hook,合并出错 | 解析 JSON、追加而非覆盖、带 `_managed_by` 标记;集成测试覆盖典型既有配置 |
| JSONL 全量扫描在多年用户上很慢 | 后台任务 + 进度条 + 可暂停;不阻塞 Dashboard 渲染 |
| Claude Code 升级改 hook schema | 每次启动检测 Claude Code 版本号(`claude --version`),已知冲突版本给警告 + 链接到迁移说明 |
| 用户卸载后 settings.json 残留 | 卸载流程做"备份 + 还原到 _managed_by 移除"的精确操作;集成测试验证字节级相等(除时间戳) |
| Claude Code 桌面端如果未来沙盒化阻止外部二进制 | dry-run 验证会捕获;给出明确错误指向 Anthropic 文档;短期内不太可能(否则现有 hook 生态全坏) |
| SQLite DB 损坏(罕见但严重) | 启动时跑 `PRAGMA integrity_check`;损坏时引导用户从 JSONL 重建 |

---

## 13. Phase 1 不解决的开放问题

记录但不在 Phase 1 行动:

1. **Windows hook 路径与配置位置**:Windows 没有 `~/.claude/bin/`,要用 `%APPDATA%`,留到 v1.x
2. **异常峰值阈值算法**:Phase 1 用 3σ,后续要看真实用户数据调
3. **Context 窗口上限**:目前假设 200k,Claude Code 未直接 expose 单 session 实际上限;Phase 2 看能否从 PostCompact 事件反推
4. **多用户(同一 Mac 多账号)**:Phase 1 不考虑,每个 Mac 用户独立配置
5. **Project 路径规范化**:符号链接、相对路径同一项目识别为多个,Phase 1 用 `realpath` 一次性 normalize 应当足够

---

## 14. 实施清单(供 writing-plans 接力)

按依赖顺序:
1. **Workspace 初始化:** Cargo workspace + 4 个 crate 骨架 + Tauri 2 scaffolding + Vite/React/shadcn/ui 接入
2. **observer-core:** SQLite schema + migrations + 数据类型 + pricing 计算
3. **observer-hook:** 二进制实现 + 集成测试 + 10 个事件类型的 schema 解析
4. **observer-ingest:** JSONL 解析器 + 回填任务 + 物化逻辑
5. **observer-app 后端:** Tauri commands(查询 API)+ 实时刷新机制
6. **欢迎页 & 设置:** 安装、dry-run、settings.json 合并、卸载、透明度面板
7. **Dashboard 4 块前端:** Today 总览 → 成本归因 → Token 精细化 → 行为分析
8. **Session 详情页:** 时间线 + 工具调用展开
9. **打包 & 签名:** Tauri bundler + macOS notarization
10. **golden fixture + E2E:** 端到端冒烟

每一步独立可验证,可由独立 PR / 子任务推进。

---
