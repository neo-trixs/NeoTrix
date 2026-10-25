//! `nt_store` — SQLite 持久化：通用 KV/认领存储 + 调用账本 +
//! 实时 outbox（事务内 enqueue + 租约 drain），全部收敛到单文件
//! SQLite，无 Postgres/Redis.

use rusqlite::{Connection, params};

use crate::nt_error::NtBotError;
use crate::nt_handoff::Handoff;

/// 认领默认 TTL 秒（认领过期自动释放：5 分钟）。
pub const CLAIM_TTL_SECS: i64 = 300;

/// 单次补发最多试几次（到顶就不再自动重试，防重复发送）。
pub const MAX_SEND_ATTEMPTS: i64 = 3;

/// 会话行（`conversations` 表 + 聚合；IM 语义的容器）。
#[derive(Debug, Clone)]
pub struct Conversation {
    pub id: String,
    /// dm | group
    pub kind: String,
    pub title: String,
    pub created_at: String,
    pub members: Vec<String>,
    pub task_count: i64,
    pub last_active: String,
    /// 免打扰（不亮未读、不打扰）。
    ///
    /// 2026-10-07 查证（D2 切片实测）：**活的**跨语言字段。
    ///   写者 `set_conversation_muted`；`list_conversations` 把它查出来；
    ///   消费者在**界面**：`neobot-root.tsx` 的 `c.muted &&` 渲染静音条 ▬。
    ///   ⇒ Rust 生产代码只写不「读字段」，纯 Rust 读点统计**结构上看不见**
    ///   （`dead-flag-baseline.txt` 记为 `cross-language-consumer`）。
    /// 已接线（2026-10-12 显示层）：`neobot convo list` 打印 `[静音]` 标记
    /// （`bin/neobot.rs::cmd_convo_list`）。**行为层**（静音会话不跑轮）
    /// 仍未接，属产品决策 —— 接线时再拆开。
    pub muted: bool,
    /// 未读数（已读水位本地版：水位之后新建任务数）。
    pub unread: i64,
    /// 侧聊的母会话 id（`None` = 顶层会话；见 `nt_side_chat`）。
    pub parent_id: Option<String>,
    /// `chat`（顶层，主列表可见）| `sidebar`（侧聊，只在侧边栏可见）。
    pub origin: String,
    /// 钉选（主列表置顶；R3 survey 缺口 2026-10-16 落地，不塞进 muted 语义）。
    pub pinned: bool,
    /// 归档（主列表隐藏，`--all`/备份恢复可见；删除不动，归档不是删）。
    pub archived: bool,
}

/// 晶体核心配对行（`core_pair` 单行表；灵魂嵌入状态：配对即嵌入，删除即摘除）。
#[derive(Debug, Clone)]
pub struct CorePair {
    pub base_url: String,
    pub model: String,
    pub paired_at: String,
    pub last_ok_at: String,
    pub last_latency_ms: i64,
    /// 通道：http（OpenAI 兼容直连）| cli（本机 opencode CLI）。
    pub via: String,
    /// token 环境变量名（永不存 token 值；缺省 `CRYSTAL_TOKEN`）。
    pub token_env: String,
}

/// 附件行（`attachments` 表；文件本体在 `<data_dir>/attachments/`）。
#[derive(Debug, Clone)]
pub struct Attachment {
    pub id: String,
    pub convo_id: String,
    /// image | video | text | pdf | file
    pub kind: String,
    pub name: String,
    pub path: String,
    pub size: i64,
    pub created_at: String,
}

/// 按扩展名判附件类型（未知走 file；大小写不敏感）。
pub fn classify_attachment(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" => "image",
        "mp4" | "mov" | "webm" | "mkv" | "m4v" => "video",
        "txt" | "md" | "json" | "csv" | "log" | "rs" | "ts" | "js" | "py" => "text",
        "pdf" => "pdf",
        _ => "file",
    }
}

// 「本轮文件」读取面的**类型**归 `nt-neobot-changes-surface`（叶子 crate，
// 零 NeoTrix 内部依赖）⇒ 这里只做**转发**，既有路径 `crate::nt_store::FileChange`
// 等保持可用（调用方无需改）。拆分依据见
// `docs/plans/2026-10-21-neobot-changes-surface-split.md`。
pub use nt_neobot_changes_surface::{FileChange, FileChangeView, PathTally};

/// 账本行（模型调用记录本地版）。
#[derive(Debug, Clone)]
pub struct LedgerEntry {    pub id: String,
    pub at: String,
    pub engine: String,
    pub model: String,
    pub actor: String,
    pub purpose: String,
    pub in_tokens: i64,
    pub out_tokens: i64,
    pub cost_usd: f64,
    /// **已接线**（2026-10-12 复核撤标）：`nt_store_ledger.rs:69/88` 的**生产**
    ///   代码在读它 —— `let cost = if entry.measured { … }`，且「`measured=false`
    ///   ⇒ 费用强制为 0」是「永不猜测」律的一部分。候选由 `--audit` 给出。
    pub measured: bool,

    pub status: String,
    pub latency_ms: i64,
    pub error: Option<String>,
    /// 会话 id（IM/桌面出表口径；空=未标）。
    pub session_id: Option<String>,
    /// 所用 key 的环境变量名（永不存值；空=免 key）。供按 key 聚合成本。
    pub key_env: Option<String>,
}

/// 渠道行（`channels` 表；token 值永不落库，只有 `token_env` 变量名）。
#[derive(Debug, Clone)]
pub struct ChannelRow {
    pub id: String,
    pub title: String,
    /// nt-unwired-spec: 未接线规格 —— 渠道「启用/停用」**声明了但没人读**
    /// （D2 切片实测：读点**只有单测**，界面无渠道页、契约里 0 条渠道命令）。
    /// 按 D2-b 的两类划分，这是 **B 类（功能没做，不是不要了）**
    /// ⇒ **保留并标注**，不删：删掉就把「渠道该有开关」这个规格从代码里抹掉。
    pub enabled: bool,
    /// 缺省访问模式（新机器人继承）。
    pub access_mode: String,
    pub poll_secs: i64,
    pub created_at: String,
}

/// 机器人行（`channel_bots` 表；别名/白名单/会话**各机器人独立**）。
///
/// **`model` 与 `token_env` 存了但 serve 不用**：一个渠道只注册一个适配器，
/// 所以 per-bot 的 token 与模型在跑轮里**没有生效**（跑轮只用全局设置）。
/// 别在这里写「模型各自独立绑定」——那会让读代码的人以为多模型分发已经可用。
#[derive(Debug, Clone)]
pub struct BotRow {
    pub channel: String,
    pub bot_id: String,
    /// 显示别名（空 = 用平台原名）。
    pub alias: String,
    /// token 的**环境变量名**（绝不是值）。
    pub token_env: String,
    /// 绑定的 neobot 会话 id。
    pub conversation_id: Option<String>,
    /// 覆盖用模型（空 = 跟主设置）。
    pub model: String,
    /// 独立白名单（逗号分隔）。
    pub allow_list: String,
    pub created_at: String,
    pub last_seen: Option<String>,
}

/// 待补发的结果行（`pending_deliveries` 表；超时后补发）。
#[derive(Debug, Clone)]
pub struct PendingDelivery {
    pub id: String,
    pub channel: String,
    pub bot_id: String,
    pub chat: String,
    pub origin_message: String,
    pub text: String,
    pub task_id: String,
    pub attempts: i64,
    pub created_at: String,
}

/// 任务行 13 元组（`get_task`/`list_tasks` 共用，压 type_complexity）。
pub(crate) type TaskRow = (
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    Option<String>,
    i64,
    Option<String>,
    Option<String>,
);

/// 账本聚合行（engine, model, in, out, cost）。
pub type LedgerSum = (String, String, i64, i64, f64);
/// 账本聚合行（engine, model, actor, in, out, cost）。
pub type LedgerActorSum = (String, String, String, i64, i64, f64);


/// SQLite store (单文件, `bundled` 特性本地编译, 无外部服务).
pub struct NeobotStore {
    conn: Connection,
}

impl NeobotStore {
    /// 打开 (内存 `:memory:` 或文件), 幂等建表.
    pub fn open(path: &str) -> Result<Self, NtBotError> {
        let conn = Connection::open(path)?;
        // P0 审计 F4：CLI 与桌面 App 双进程同库——5s 忙等待 + WAL，
        // 并发写不再直接 `database is locked`。
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let _journal: String = conn
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
            .unwrap_or_else(|_| "memory".to_owned());
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    /// WAL 检查点（导出前落盘，保证拷贝的 db 文件自包含）。
    pub fn checkpoint(&self) -> Result<(), NtBotError> {
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get::<_, i64>(0))
            .map(|_| ())?;
        Ok(())
    }

    /// 导出用计数（tasks, conversations, ledger 行数）。
    pub fn export_counts(&self) -> Result<(i64, i64, i64), NtBotError> {
        let tasks: i64 =
            self.conn.query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0))?;
        let convos: i64 =
            self.conn.query_row("SELECT COUNT(*) FROM conversations", [], |r| r.get(0))?;
        let ledger: i64 =
            self.conn.query_row("SELECT COUNT(*) FROM ledger", [], |r| r.get(0))?;
        Ok((tasks, convos, ledger))
    }

    fn migrate(&self) -> Result<(), NtBotError> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS tasks(
               id TEXT PRIMARY KEY, title TEXT NOT NULL, status TEXT NOT NULL,
               created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
               claimed_by TEXT, claimed_at TEXT,
               visibility TEXT NOT NULL DEFAULT 'team',
               lease_id TEXT, lease_until TEXT,
               attempts INTEGER NOT NULL DEFAULT 0, error TEXT);
             CREATE TABLE IF NOT EXISTS steps(
               id INTEGER PRIMARY KEY AUTOINCREMENT, task_id TEXT NOT NULL,
               n INTEGER NOT NULL, tool TEXT NOT NULL, ok INTEGER NOT NULL,
               output TEXT NOT NULL,
               -- ⛔ `tool_call_id` **必须追加在末尾**（同 `pending_deliveries`
               --    那条纪律，见本文件 `delivery_row` 的取列注释）：它是配平键，
               --    插在中间会让按位置取列的读口静默错位。
               --    可空**不是**「这次没调工具」，而是**「本列存在之前写的旧行」**
               --    —— 两者混同会让配平检查把每一行旧账都报成孤儿结果。
               tool_call_id TEXT);
             CREATE TABLE IF NOT EXISTS audit(
               id TEXT PRIMARY KEY, at TEXT NOT NULL, actor TEXT NOT NULL,
               tool TEXT NOT NULL, decision TEXT NOT NULL,
               rule TEXT, detail TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS ledger(
               id TEXT PRIMARY KEY, at TEXT NOT NULL, engine TEXT NOT NULL,
               model TEXT NOT NULL, actor TEXT NOT NULL DEFAULT 'bot',
               purpose TEXT NOT NULL DEFAULT 'agent-turn',
               in_tokens INTEGER NOT NULL, out_tokens INTEGER NOT NULL,
               cost_usd REAL NOT NULL, measured INTEGER NOT NULL DEFAULT 0,
               status TEXT NOT NULL DEFAULT 'ok',
               latency_ms INTEGER NOT NULL DEFAULT 0, error TEXT,
              session_id TEXT, key_env TEXT);
              -- N4 额度窗口：把 ledger 的实时 SUM **快照**成可按窗口
              -- （daily/weekly/monthly）读/画的持久表。刻意不做「窗口内
              -- 增量累加」—— 快照法对「历史被改/删」自愈（重算即真值），
              -- 增量法一旦有回填/删除就永久漂移。
              CREATE TABLE IF NOT EXISTS quota_windows(
                key_env TEXT NOT NULL, engine TEXT NOT NULL DEFAULT '',
                model TEXT NOT NULL DEFAULT '',
                window_kind TEXT NOT NULL DEFAULT 'daily',
                window_start TEXT NOT NULL,
                tokens_in INTEGER NOT NULL DEFAULT 0,
                tokens_out INTEGER NOT NULL DEFAULT 0,
                cost_usd REAL NOT NULL DEFAULT 0.0,
                updated_at TEXT NOT NULL,
                PRIMARY KEY (key_env, engine, model, window_kind, window_start));
              -- 出表按 `window_kind` 过滤 + `ORDER BY window_start DESC`（`list_quota_windows`）。
              -- PK 的前导列是 `key_env`，对该查询无帮助 ⇒ 补一条 (window_kind, window_start)
              -- 覆盖索引，防十万行量级后每次出表全表扫+排序。
              CREATE INDEX IF NOT EXISTS idx_quota_windows_kind_start
                ON quota_windows(window_kind, window_start);
              -- N6.1 人工声明的额度上限（**不是探针读来的**）：`limit_*`
              -- 可空 = 未设；`source` 记来源（manual/探针名）⇒ 出表时
              -- 不把「人填的」说成「供应商报的」。
              CREATE TABLE IF NOT EXISTS quota_limits(
                key_env TEXT NOT NULL, provider TEXT NOT NULL,
                window_kind TEXT NOT NULL DEFAULT 'daily',
                limit_in INTEGER, limit_out INTEGER, limit_cost_usd REAL,
                source TEXT NOT NULL DEFAULT 'manual',
                updated_at TEXT NOT NULL,
                PRIMARY KEY (key_env, provider, window_kind));
              -- N6.1 P1 只读探针的**原始回执**（探针首片，2026-10-11）。
              -- ⛔ 这里只存**原始响应头原样**，不解析、不回填 limit_*。
              -- 解析规则须经主人确认后才上（TODO.md N6.1 P1）。
              -- 与 quota_limits 分开存是有意的：一次探针是一条**追加**记录
              --（同 key/provider 会反复探），而 limit_* 是当前生效的上限声明。
              CREATE TABLE IF NOT EXISTS quota_probe_raw(
                key_env TEXT NOT NULL, provider TEXT NOT NULL,
                endpoint TEXT NOT NULL, http_status INTEGER NOT NULL,
                headers_json TEXT NOT NULL,
                -- 探针结论（自然语言，如实写「未发现额度信号」也行）
                note TEXT NOT NULL,
                probed_at TEXT NOT NULL,
                PRIMARY KEY (key_env, provider, probed_at));
              -- N6.1 P2：provider **报告的速率限制**（转录，非折算）。
              --
              -- ⛔⛔ 为什么是新表、且**绝不并入 quota_limits**：
              -- quota_limits 的三列是 limit_in(输入token)/limit_out(输出token)/
              -- limit_cost_usd(费用) —— 而 provider 报的是 **rpm / tpm（合并量）**
              -- 与请求数。**schema 里没有对应的列**：请求数无处安放；
              -- 合并 token 若填进 limit_in 就是把「合计」说成「输入」——
              -- 比填进 daily 更隐蔽，因为**数字量级看起来是对的**。
              -- quota_limits 的 source='manual' 意义就是「人填的」，
              -- 把 provider 报告塞进去，两个真相就再也分不开。
              --
              -- ⛔ 本表**只转录、不折算**：列名即头名，不判断「这个数属于哪个预算」。
              -- 读到什么就存什么。要折算成预算 ⇒ 那是另一条决策，本表不代劳。
              CREATE TABLE IF NOT EXISTS quota_observations(
                key_env TEXT NOT NULL, provider TEXT NOT NULL,
                -- 列名即 provider 头名，逐字对应（rpm = requests-per-minute）
                requests_per_minute INTEGER,
                tokens_per_minute INTEGER,
                requests_remaining INTEGER,
                tokens_remaining INTEGER,
                -- ⛔ reset 保留 provider 的**原始写法**，不归一：
                -- OpenAI 给相对秒（如 41s），Anthropic 给 RFC3339 绝对时刻。
                -- 归一成绝对时刻需要判断「相对谁」= 引入口径决策；保留原样则
                -- 出表如实显示 provider 说了什么。要统一倒计时是独立决策。
                reset_raw TEXT,
                note TEXT NOT NULL,
                observed_at TEXT NOT NULL,
                PRIMARY KEY (key_env, provider, observed_at));
              CREATE TABLE IF NOT EXISTS outbox(
                id TEXT PRIMARY KEY, topic TEXT NOT NULL,
                payload TEXT NOT NULL, claimed INTEGER NOT NULL DEFAULT 0,
                attempts INTEGER NOT NULL DEFAULT 0,
                available_at TEXT NOT NULL DEFAULT '1970-01-01T00:00:00Z');
              CREATE TABLE IF NOT EXISTS antibody_claims(
                fingerprint TEXT PRIMARY KEY, owner TEXT NOT NULL,
                state TEXT NOT NULL, fix TEXT,
                updated_at TEXT NOT NULL);
              CREATE TABLE IF NOT EXISTS review_gate(
                fingerprint TEXT PRIMARY KEY, verdict TEXT NOT NULL,
                updated_at TEXT NOT NULL);
              CREATE TABLE IF NOT EXISTS run_facts(
                task_id TEXT PRIMARY KEY, engine TEXT NOT NULL,
                model TEXT NOT NULL DEFAULT '',
                in_tokens INTEGER NOT NULL DEFAULT 0,
                out_tokens INTEGER NOT NULL DEFAULT 0,
                latency_ms INTEGER NOT NULL DEFAULT 0,
                tool_chain TEXT NOT NULL DEFAULT '[]',
                status TEXT NOT NULL DEFAULT '',
                recorded_at TEXT NOT NULL);
              -- 审批「一次性」消费台账 (2026-10-21, 吸收 paperclip:
              -- Durable state governs competing effects + Process-local
              -- coordination cannot establish authority over another process)。
              -- 此前消费标记是进程内的 Mutex<HashSet> => 重启即清 => 同一条
              -- allow_once 能被再花一次; 多进程各花各的 => 双花。
              -- PRIMARY KEY 让「认领」成为一条 INSERT OR IGNORE 的原子操作:
              -- 谁插进去谁赢, 输的一方看见 0 行变化。
              -- (注: 这段注释在 Rust 字符串字面量里 => 不能出现双引号。)
              CREATE TABLE IF NOT EXISTS approval_consumptions(
                claim_key TEXT PRIMARY KEY, actor TEXT NOT NULL,
                claimed_at TEXT NOT NULL);
              CREATE TABLE IF NOT EXISTS members(
                id TEXT PRIMARY KEY, kind TEXT NOT NULL,
                created_at TEXT NOT NULL);
              CREATE TABLE IF NOT EXISTS control(
                id INTEGER PRIMARY KEY CHECK (id = 1),
                holder TEXT NOT NULL, updated_at TEXT NOT NULL);
              CREATE TABLE IF NOT EXISTS providers(
                name TEXT PRIMARY KEY, base_url TEXT NOT NULL,
                key_env TEXT NOT NULL DEFAULT '', model TEXT NOT NULL DEFAULT '',
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL);
              CREATE TABLE IF NOT EXISTS route_groups(
                name TEXT PRIMARY KEY, members TEXT NOT NULL DEFAULT '[]',
                mode TEXT NOT NULL DEFAULT 'order',
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL);
              CREATE TABLE IF NOT EXISTS core_pair(
                id INTEGER PRIMARY KEY CHECK(id=1),
                base_url TEXT NOT NULL, model TEXT NOT NULL,
                paired_at TEXT NOT NULL, last_ok_at TEXT NOT NULL,
                last_latency_ms INTEGER NOT NULL DEFAULT -1,
                via TEXT NOT NULL DEFAULT 'http',
                token_env TEXT NOT NULL DEFAULT 'CRYSTAL_TOKEN');
              CREATE TABLE IF NOT EXISTS conversations(
                id TEXT PRIMARY KEY, kind TEXT NOT NULL,
                title TEXT NOT NULL, created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL, muted INTEGER NOT NULL DEFAULT 0,
                pinned INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0);
              CREATE TABLE IF NOT EXISTS conversation_members(
                convo_id TEXT NOT NULL, member_id TEXT NOT NULL,
                PRIMARY KEY (convo_id, member_id));
              CREATE TABLE IF NOT EXISTS attachments(
                id TEXT PRIMARY KEY, convo_id TEXT NOT NULL, kind TEXT NOT NULL,
                name TEXT NOT NULL, path TEXT NOT NULL,
                size INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL);
              -- 会话级工具事实（跨轮记忆的最小载体；摘要入库前已脱敏）
              CREATE TABLE IF NOT EXISTS convo_tool_facts(
                id TEXT PRIMARY KEY, convo_id TEXT NOT NULL, seq INTEGER NOT NULL,
                tool TEXT NOT NULL, ok INTEGER NOT NULL DEFAULT 1,
                excerpt TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL);
              CREATE INDEX IF NOT EXISTS convo_tool_facts_seq
                ON convo_tool_facts(convo_id, seq);
              CREATE TABLE IF NOT EXISTS routines(
                name TEXT PRIMARY KEY, interval_secs INTEGER NOT NULL,
                instruction TEXT NOT NULL, owner TEXT NOT NULL,
                failures INTEGER NOT NULL DEFAULT 0,
                disabled INTEGER NOT NULL DEFAULT 0,
                next_run_at INTEGER NOT NULL DEFAULT 0,
                last_run_at INTEGER NOT NULL DEFAULT 0,
                last_error TEXT);
              -- 持久委托：契约 + attempts（重启恢复靠 finished_at=0 取证）
              CREATE TABLE IF NOT EXISTS handoffs(
                id TEXT PRIMARY KEY, origin_job_id TEXT NOT NULL DEFAULT '',
                task_id TEXT NOT NULL DEFAULT '',
                requester TEXT NOT NULL,
                expected_output TEXT NOT NULL,
                acceptance_criteria TEXT NOT NULL,
                hop INTEGER NOT NULL DEFAULT 0,
                hop_max INTEGER NOT NULL DEFAULT 8,
                state TEXT NOT NULL DEFAULT 'queued_local',
                created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
              CREATE INDEX IF NOT EXISTS handoffs_state
                ON handoffs(state, created_at);
              CREATE TABLE IF NOT EXISTS handoff_attempts(
                id TEXT PRIMARY KEY, handoff_id TEXT NOT NULL,
                state TEXT NOT NULL,
                summary TEXT NOT NULL DEFAULT '',
                evidence_ref TEXT NOT NULL DEFAULT '',
                started_at INTEGER NOT NULL,
                finished_at INTEGER NOT NULL DEFAULT 0);
              CREATE INDEX IF NOT EXISTS handoff_attempts_handoff
                ON handoff_attempts(handoff_id, started_at);
              -- 审批队列（review queue）：待批决策 + 版本绑定（过期即拒）
              CREATE TABLE IF NOT EXISTS review_queue(
                id TEXT PRIMARY KEY, thread_id TEXT NOT NULL,
                panel_id TEXT NOT NULL, kind TEXT NOT NULL,
                title TEXT NOT NULL,
                version INTEGER NOT NULL,
                options_json TEXT NOT NULL,
                state TEXT NOT NULL DEFAULT 'pending',
                created_at INTEGER NOT NULL,
                answer_option TEXT, answer_version INTEGER,
                decided_at INTEGER);
              CREATE INDEX IF NOT EXISTS review_queue_state
                ON review_queue(state, created_at);
              CREATE INDEX IF NOT EXISTS review_queue_thread
                ON review_queue(thread_id, created_at);
              -- 会话级预算（轮次/任务限额）：跨轮次累计的唯一计数点
              CREATE TABLE IF NOT EXISTS convo_budgets(
                convo_id TEXT PRIMARY KEY,
                max_turns INTEGER NOT NULL,
                turns_used INTEGER NOT NULL DEFAULT 0,
                max_tasks INTEGER NOT NULL,
                tasks_used INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL);
              -- 会话级「窄作用域授权」：本会话内某一类工具调用以后不再每次问人
              -- （可撤销 · 可见 · 默认关；裁决见
              --  docs/architecture/adrs/ADR-neobot-scoped-grants-2026-10-20.md）。
              -- ⛔ 作用域只有两维：会话 + 工具名前缀 —— 没有跨会话、没有「按用户/
              --    按主机」、没有永久永真（既往裁决「不造泛白名单」仍成立）。
              -- ⛔ 撤销**不删行**（revoked=1）⇒ 「当初批过」仍是事实，可见可查。
              CREATE TABLE IF NOT EXISTS convo_grants(
                id TEXT PRIMARY KEY, convo_id TEXT NOT NULL, tool_prefix TEXT NOT NULL,
                created_at TEXT NOT NULL, revoked INTEGER NOT NULL DEFAULT 0);
              -- 生效授权唯一：同会话 + 同前缀最多一条（撤销后可以再授权 ⇒ 部分索引
              -- 只约束 revoked=0 的行；并发插入由它挡住 ⇒ 幂等语义不靠运气）。
              CREATE UNIQUE INDEX IF NOT EXISTS convo_grants_active
                ON convo_grants(convo_id, tool_prefix) WHERE revoked=0;
              -- 读口索引：按会话列出（含已撤销）/ 按会话查生效授权。
              CREATE INDEX IF NOT EXISTS convo_grants_convo
                ON convo_grants(convo_id, created_at);
            CREATE TABLE IF NOT EXISTS channels(
              id TEXT PRIMARY KEY, title TEXT NOT NULL,
              enabled INTEGER NOT NULL DEFAULT 1,
              access_mode TEXT NOT NULL DEFAULT 'allow',
              poll_secs INTEGER NOT NULL DEFAULT 5,
              created_at TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS channel_bots(
              channel TEXT NOT NULL, bot_id TEXT NOT NULL,
              alias TEXT NOT NULL DEFAULT '',
              token_env TEXT NOT NULL DEFAULT '',
              conversation_id TEXT, model TEXT NOT NULL DEFAULT '',
              allow_list TEXT NOT NULL DEFAULT '',
              created_at TEXT NOT NULL, last_seen TEXT,
              PRIMARY KEY (channel, bot_id));
            CREATE TABLE IF NOT EXISTS channel_seen(
              dedup_key TEXT PRIMARY KEY, at TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS pending_deliveries(
              id TEXT PRIMARY KEY, channel TEXT NOT NULL, bot_id TEXT NOT NULL,
              chat TEXT NOT NULL, origin_message TEXT NOT NULL DEFAULT '',
              text TEXT NOT NULL, task_id TEXT NOT NULL DEFAULT '',
              attempts INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL,
              -- ⛔ 下面两列**必须追加在末尾**：`delivery_row()` 按 `r.get(0..8)`
              --    取列，若插在 `created_at` 之前会**静默错位**
              --    （类型都是 String/i64，`r.get` 不报错 ⇒ 编译过、测试可能也绿、
              --      线上读出垃圾 —— R-SCAN-1 家族的事故形态）。
              -- 与 outbox 的同名列**保持一致**，两条投递路径策略统一。
              available_at TEXT NOT NULL DEFAULT '1970-01-01T00:00:00Z',
              claimed INTEGER NOT NULL DEFAULT 0);",
        )?;
        // `file_changes` 的 DDL 归 `nt-neobot-changes-surface`（**单一真源**）：
        // neobot 与该 crate 的契约测试用同一份 DDL ⇒ 不会「各自抄一份而漂移」。
        self.conn
            .execute_batch(nt_neobot_changes_surface::FILE_CHANGES_DDL)?;
        // 存量库补列（新库建表已含；ALTER 重复报错吞掉，保证幂等；
        // 单机本地库，补列失败不影响本次调用——返回时统一 Ok）。
        for alter in [
            "ALTER TABLE tasks ADD COLUMN conversation_id TEXT",
            "ALTER TABLE tasks ADD COLUMN claimed_by TEXT",
            "ALTER TABLE tasks ADD COLUMN claimed_at TEXT",
            "ALTER TABLE tasks ADD COLUMN visibility TEXT NOT NULL DEFAULT 'team'",
            "ALTER TABLE tasks ADD COLUMN lease_id TEXT",
            "ALTER TABLE tasks ADD COLUMN lease_until TEXT",
            "ALTER TABLE tasks ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE tasks ADD COLUMN error TEXT",
            "ALTER TABLE ledger ADD COLUMN actor TEXT NOT NULL DEFAULT 'bot'",
            "ALTER TABLE ledger ADD COLUMN purpose TEXT NOT NULL DEFAULT 'agent-turn'",
            "ALTER TABLE ledger ADD COLUMN measured INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE ledger ADD COLUMN status TEXT NOT NULL DEFAULT 'ok'",
            "ALTER TABLE ledger ADD COLUMN latency_ms INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE ledger ADD COLUMN error TEXT",
            "ALTER TABLE ledger ADD COLUMN session_id TEXT",
            "ALTER TABLE ledger ADD COLUMN key_env TEXT",
            "ALTER TABLE outbox ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE outbox ADD COLUMN available_at TEXT NOT NULL DEFAULT '1970-01-01T00:00:00Z'",
            "ALTER TABLE routines ADD COLUMN next_run_at INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE routines ADD COLUMN last_run_at INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE routines ADD COLUMN last_error TEXT",
            "ALTER TABLE routines ADD COLUMN owner TEXT NOT NULL DEFAULT 'owner'",
            "ALTER TABLE routines ADD COLUMN instruction TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE conversations ADD COLUMN muted INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE conversations ADD COLUMN parent_id TEXT",
            "ALTER TABLE conversations ADD COLUMN origin TEXT NOT NULL DEFAULT 'chat'",
            "ALTER TABLE conversations ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE conversations ADD COLUMN archived INTEGER NOT NULL DEFAULT 0",
            "ALTER TABLE core_pair ADD COLUMN via TEXT NOT NULL DEFAULT 'http'",
            "ALTER TABLE core_pair ADD COLUMN token_env TEXT NOT NULL DEFAULT 'CRYSTAL_TOKEN'",
            // 存量库补列：`CREATE TABLE IF NOT EXISTS` 对**已有表静默跳过**，
            //    SQLite 又不支持 `ADD COLUMN IF NOT EXISTS` ⇒ 只有 ALTER 一条路。
            //    照抄上面 outbox 的同款语句；重复执行报 duplicate column，
            //    由下面的 `.ok()` 吞掉 ⇒ 幂等成立（同 mod.rs:361-362 的先例）。
            "ALTER TABLE pending_deliveries ADD COLUMN available_at TEXT NOT NULL DEFAULT '1970-01-01T00:00:00Z'",
            "ALTER TABLE pending_deliveries ADD COLUMN claimed INTEGER NOT NULL DEFAULT 0",
            // `steps.tool_call_id`：配平「工具调用 ↔ 工具结果」两半的**同一把钥匙**。
            //    缺它时两侧用不同键（transcript 侧 `TranscriptItem.tool_call_id`
            //    走内存 history、`steps` 侧什么都没有）⇒ join **无法表达**，
            //    `ToolCallJoinCheck` 对真实落库数据只能诚实回 `NOT_EVALUABLE`。
            //    **可空**（无 DEFAULT）：存量行保持 `NULL` 而不是被编造一个 id ——
            //    编出来的键会让「这一行到底配不配得上」永远判不出来。
            //    幂等性同上：第二次执行报 duplicate column，由 `.ok()` 吞掉。
            "ALTER TABLE steps ADD COLUMN tool_call_id TEXT",
            // N2 edit_of 占位消息：出站占位/媒体消息记录平台 message_id 与投递态，
            // 便于流式「先占位→覆盖编辑」；P6 追加 `compaction_head_seq` 记摘要行的
            // 首条保留 seq。**三列都追加在末尾，不动既有列序**（messages 的读行按
            // `r.get(0..N)` 位置取列，中间插列会让存量行整体错位）。
            //    幂等性：老库靠这里补列，新库列已由下面 CREATE 带上 ⇒ ALTER 报
            //    duplicate column，由 `.ok()` 吞掉（与其它 ALTER 同款）。
            "ALTER TABLE messages ADD COLUMN platform_msg_id TEXT",
            "ALTER TABLE messages ADD COLUMN delivery_status TEXT NOT NULL DEFAULT 'pending'",
            "ALTER TABLE messages ADD COLUMN compaction_head_seq INTEGER",
        ] {
            let _applied: Option<usize> = self.conn.execute(alter, []).ok();
        }
        // 已读水位表（时间戳版；缺省水位=会话创建时间）。
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS read_marks(
               convo_id TEXT PRIMARY KEY, last_read_at TEXT NOT NULL)",
            [],
        )?;
        // 聊天消息表（会话内问答落库；见 nt_store_messages）。
        // `seq` 末位追加（读口显式列名 + 按名取，见 messages.rs 注记；
        // `id` 由 PRIMARY KEY 改为 UNIQUE NOT NULL —— 单表只许一个主键，
        // 查找语义不变，无 OR REPLACE/ON CONFLICT 依赖旧主键行为）。
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS messages(
               id TEXT UNIQUE NOT NULL, convo_id TEXT NOT NULL, role TEXT NOT NULL,
               text TEXT NOT NULL, created_at TEXT NOT NULL,
               platform_msg_id TEXT,
               delivery_status TEXT NOT NULL DEFAULT 'pending',
               compaction_head_seq INTEGER,
               seq INTEGER PRIMARY KEY AUTOINCREMENT)",
            [],
        )?;
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_messages_convo
             ON messages(convo_id, created_at)",
            [],
        )?;
        // （`idx_messages_convo_seq` 见本函数末尾 —— 必须在下面的
        // 存量重建**之后**建，老库此时尚无 `seq` 列，先建即炸。）;
        // messages seq 永不回收（2026-10-15）：删会话级联删消息后，
        // `rowid` 游标仍安全。裸 rowid 表删掉最大行后会复用号段
        // （删 max 再插 ⇒ 新行拿走旧号 ⇒ 持旧游标的分页漏行），
        // 唯 `AUTOINCREMENT`（`sqlite_sequence`）永不复用 —— 与
        // `tool_calls.seq` 同律（该表自建表即 AUTOINCREMENT）。
        // 存量表无此列 ⇒ 重建一次。幂等：建表语句已有则跳过；
        // 拷贝按 rowid 序，旧行 seq 依原序 1..N 落号（不编新序）。
        let has_seq: bool = self
            .conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name='messages'",
                [],
                |r| r.get::<_, Option<String>>(0),
            )
            .map(|sql| sql.map(|s| s.contains("AUTOINCREMENT")).unwrap_or(false))
            .unwrap_or(false);
        if !has_seq {
            self.conn.execute_batch(
                "CREATE TABLE messages_new(
                   id TEXT UNIQUE NOT NULL, convo_id TEXT NOT NULL, role TEXT NOT NULL,
                   text TEXT NOT NULL, created_at TEXT NOT NULL,
                   platform_msg_id TEXT,
                   delivery_status TEXT NOT NULL DEFAULT 'pending',
                   compaction_head_seq INTEGER,
                   seq INTEGER PRIMARY KEY AUTOINCREMENT);
                 INSERT INTO messages_new(
                   id,convo_id,role,text,created_at,
                   platform_msg_id,delivery_status,compaction_head_seq)
                   SELECT id,convo_id,role,text,created_at,
                   platform_msg_id,delivery_status,compaction_head_seq
                   FROM messages ORDER BY rowid;
                 DROP TABLE messages;
                 ALTER TABLE messages_new RENAME TO messages;
                 CREATE INDEX IF NOT EXISTS idx_messages_convo
                 ON messages(convo_id, created_at);
                 CREATE INDEX IF NOT EXISTS idx_messages_convo_seq
                 ON messages(convo_id, seq);",
            )?;
        }
        // 游标分页索引（2026-10-15）：`seq` 是真实列后，`(convo_id, seq)`
        // 索引终于建得出来（此前 `rowid` 隐式列建索引实测 `no such column`）。
        // 恰好覆盖 `list_messages_page` 的 WHERE+ORDER（见 messages.rs 注释）。
        // 位置在此（重建块之后）：老库此时已有 `seq` 列；IF NOT EXISTS 幂等，
        // 重建块内已建的此处不再重复。
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_messages_convo_seq
             ON messages(convo_id, seq)",
            [],
        )?;
        // ── 全文搜索（qqcli-rs 熔炼 2026-10-16：`index` 建索引 + `search` 查全部消息）
        //
        // FTS5 外部内容表：`content='messages'` + `content_rowid='seq'`。
        // `seq` 是 AUTOINCREMENT 永不复用 ⇒ 外部内容行号稳定（删会话级联删消息
        // 后号段不回收，与游标安全同律）。`convo_id UNINDEXED`：只存不搜，
        // 搜只搜 `text`（会话过滤走 JOIN 回表，不走 FTS 列）。
        // 分词 `trigram`（非 unicode61）：中文按字切（unicode61 把连续 CJK
        // 当一个 token，中英文混排查不动）；英文子串同样可查，代价是索引略大 ——
        // 消息量级下可忽略。UPDATE 触发器不需要：唯二 UPDATE（platform_msg_id/
        // delivery_status、compaction_head_seq）都不碰 `text`/`convo_id`
        // （见 messages.rs），索引列只增只删。
        // 缺 FTS5 编译选项的构建 ⇒ 跳过（search_* 报“不可用”，open 不炸；
        // `bundled` 构建恒带 FTS5，分支只为异构建保命）。
        // 幂等：VIRTUAL TABLE/TRIGGER 全 `IF NOT EXISTS`；回填只在
        // “本轮新建 FTS 表且消息非空”时跑一次（`rebuild` 全量，此后触发器
        // 接管增量）。不用 `COUNT(*) FROM messages_fts` 判空 —— 外部内容表
        // 的 COUNT 读穿到底表（恒等于消息数），实测永远判不满；
        // 表存在性（sqlite_master）才是可靠的一次性信号。
        let fts5: bool = self
            .conn
            .query_row(
                "SELECT sqlite_compileoption_used('ENABLE_FTS5')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(false);
        let fts_fresh: bool = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','trigger')
                 AND name IN ('messages_fts','messages_fts_ai','messages_fts_ad')",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n == 0)
            .unwrap_or(false);
        if fts5 {
            self.conn.execute_batch(
                "CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
                   text, convo_id UNINDEXED,
                   content='messages', content_rowid='seq', tokenize='trigram');
                 CREATE TRIGGER IF NOT EXISTS messages_fts_ai AFTER INSERT ON messages BEGIN
                   INSERT INTO messages_fts(rowid, text, convo_id)
                   VALUES (new.seq, new.text, new.convo_id);
                 END;
                 CREATE TRIGGER IF NOT EXISTS messages_fts_ad AFTER DELETE ON messages BEGIN
                   INSERT INTO messages_fts(messages_fts, rowid, text, convo_id)
                   VALUES ('delete', old.seq, old.text, old.convo_id);
                 END;",
            )?;
            if fts_fresh {
                let msg_rows: i64 = self
                    .conn
                    .query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))
                    .unwrap_or(0);
                if msg_rows > 0 {
                    self.conn
                        .execute_batch("INSERT INTO messages_fts(messages_fts) VALUES('rebuild')")?;
                }
            }
        }
        // ── 工具**调用**侧的落库（配平的另一半；见 nt_store_tool_calls）──────
        //
        // 「工具调用 ↔ 工具结果」这条不变量需要**两侧**同一把钥匙。`steps` 已于
        // 上面的 `ALTER` 拿到 `tool_call_id`（结果侧），而**调用侧此前无处可落**：
        // transcript 侧的 `TranscriptItem.tool_call_id` 只活在 `nt_agent` 的内存
        // `Vec` 里（`nt_agent.rs:694`），进程一退就没了 ⇒ join 对**真实落库数据**
        // 无从表达，`ToolCallJoinCheck` 只能诚实回 `NOT_EVALUABLE`。
        //
        // **为什么不是 `messages` 的一列**：那张表**结构上装不下调用**。
        //   ① `append_message` 硬拒 `role` 非 `user`/`assistant`
        //      （`nt_store_messages.rs:69-71`），而调用在 OpenAI 兼容形状里正是
        //      `tool` role 的一条 ⇒ 想借 `messages` 落地，就得先废掉一条**前端
        //      渲染依赖**的校验（模块头 ② 明写「多一种 role，前端要多一个分支」）；
        //   ② 调用与消息的基数不同：一次 assistant 消息带**若干**调用，
        //      一行一消息装不下，且会把「这次说了什么」和「调了什么」搅在一起；
        //   ③ 调用有自己的字段（工具名、参数、跳数），`messages` 一列给不出。
        //   ⇒ 调用是**另一个实体**，单开一张表。
        //
        // **为什么 `call_id` 不是 PRIMARY KEY**（本表最重要的一条设计）：
        //   实测两个生产 id 源**都会重复**同一个 id ——
        //   ① `nt_engine.rs:272` 的 CLI 引擎把 id 写死成常量 `"cli-status-1"`
        //      ⇒ **每一次** CLI 调用都叫这名；
        //   ② `nt_http_engine.rs:560-564`：provider 回的 id 为空时合成
        //      `format!("call-{name}")` —— **只由工具名决定**，于是所有
        //      `bash` 调用共用 `"call-bash"`，且**同一响应里的两个并行同工具
        //      调用当场撞名**。
        //   实测（`sqlite3` CLI）：把 `call_id` 设成 `PRIMARY KEY` 后，插入第二行
        //   直接 `UNIQUE constraint failed` ⇒ 那种设计不是「重复时报个警」，
        //   是**正常业务写不进去**（若被 `.ok()` 吞掉就变成静默丢调用）。
        //   ⇒ 本表用 `seq` 代理键 + **`call_id` 上的非唯一索引**。
        //   而 `call_id` 重复本身**正是 `ToolCallJoinCheck` 的一个结论**
        //      （`nt_core_artifact_verdict.rs:640-641` 的 `CODE_DUPLICATE_JOIN_KEY`
        //      ⇒ `INVALID_ARTIFACT`，理由「配平键失去单射性」）⇒ 重复必须
        //      **能被记下来**供检查读，绝不能由主键在入库前掐掉。
        //
        // `convo_id` 可空：`run_loop` 的作用域里**只有 `task_id`、没有 `convo_id`**
        //   （签名 `nt_agent.rs:677-685`；实测该函数体 `:677-970` 内 `convo_id`
        //   零出现）⇒ 调用侧此刻拿不到会话归属 ⇒ 存 `NULL`，**不拿
        //   `tasks.conversation_id` 反查编造**。无 DEFAULT ⇒ 不知道就是不知道。
        //
        // 幂等：`CREATE TABLE/INDEX IF NOT EXISTS`（SQLite 没有 `ADD COLUMN
        // IF NOT EXISTS`，但**整表新建**不受那个限制）⇒ 第 2/3 次开库是纯 no-op。
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS tool_calls(
               seq INTEGER PRIMARY KEY AUTOINCREMENT,
               task_id TEXT NOT NULL, n INTEGER NOT NULL,
               -- ⛔ 非唯一：见上面「为什么 `call_id` 不是 PRIMARY KEY」。
               --    可空**不适用**于本表（新表无存量行），键为空白的行在写口拒收。
               call_id TEXT NOT NULL,
               tool TEXT NOT NULL,
               convo_id TEXT,
               created_at TEXT NOT NULL)",
            [],
        )?;
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_tool_calls_call ON tool_calls(call_id)",
            [],
        )?;
        self.conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_tool_calls_task ON tool_calls(task_id, seq)",
            [],
        )?;
        // **这里刻意没有 `(convo_id, rowid)` 索引**，而且**加不了**：
        //    `rowid` 是 SQLite 的**隐式** rowid 列，在 `SELECT`/`WHERE`/`ORDER BY`
        //    里可用（别名 `_rowid_`、`oid`），但 **索引定义看不见它** ⇒
        //    `CREATE INDEX … ON messages(convo_id, rowid)` 直接报
        //    `no such column: rowid`（实测：`nt_store_messages` 4 个测试当场红）。
        //    故 `ORDER BY rowid` 仍需 SQLite 排序 —— 但那是**性能**问题，
        //    而游标分页的**正确性**来自「`rowid` 是全序整数」，与此无关。
        //    若日后要索引覆盖，必须新增**真实列** `seq INTEGER` 并把
        //    `rowid` 的值写进去（见 `nt_store_messages.rs` 里 seq 游标的取舍注释）。

        // 存量任务回填默认群组（仅当有无归属任务时；用户删掉全体后不再复活）。
        let now = chrono::Utc::now().to_rfc3339();
        let orphans: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM tasks WHERE conversation_id IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if orphans > 0 {
            let _backfilled: Option<usize> = self
                .conn
                .execute(
                    "INSERT OR IGNORE INTO conversations(id,kind,title,created_at,updated_at)
                     VALUES('general','group','全体',?1,?1)",
                    params![now],
                )
                .ok();
            let _updated: Option<usize> = self
                .conn
                .execute(
                    "UPDATE tasks SET conversation_id='general' WHERE conversation_id IS NULL",
                    [],
                )
                .ok();
        }
        // 内置端点自举：neotrix 核心模型池口默认在席（不可达则列表自动跳过）。
        let _seeded: Option<usize> = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO providers(name,base_url,key_env,model,enabled,created_at)
                 VALUES('neotrix','http://127.0.0.1:3000/v1','NEOBOT_API_KEY','neotrix-crystal',1,?1)",
                params![now],
            )
            .ok();
        // 存量 neotrix 行（model 为空的老版本）补默认核心模型名。
        let _patched: Option<usize> = self
            .conn
            .execute(
                "UPDATE providers SET model='neotrix-crystal' WHERE name='neotrix' AND model=''",
                [],
            )
            .ok();
        Ok(())
    }
}

mod nt_store_budget;
mod nt_store_changes;
mod nt_store_channels;
pub use nt_store_channels::{
    MAX_POLL_SECS, MIN_POLL_SECS, PENDING_RETENTION_DAYS, SEEN_RETENTION_DAYS, parse_allow_list,
};
mod nt_store_convos;
mod nt_store_files;
pub use nt_store_files::{sanitize_filename, ATTACH_MAX_BYTES};
mod nt_store_grants;
/// 重导出：授权行是具名结构（模块私有 ⇒ 调用点写不出该类型），
/// 拿位置性元组就等于把列序写进业务代码（同 `ToolFact` 的理由）。
pub use nt_store_grants::GrantRow;
mod nt_store_handoff;
mod nt_store_ledger;
/// 重导出：审批队列 UI 读 `ApprovalFinding` 具名行（模块私有 ⇒ 必须从此出）。
pub use nt_store_ledger::{ApprovalDecision, ApprovalFinding, ConvoCost};
mod nt_store_antibody;
mod nt_store_backend;
/// SIM-65：存储后端选择器；`from_url` 为唯一分派入口（现仅 SQLite。迁移是 SIM-65b 事）。
pub use nt_store_backend::NtDbBackend;
mod nt_store_run_facts;
mod nt_store_messages;
pub use nt_store_messages::{
    ChatMessage, HISTORY_SEED_MAX_CHARS, HISTORY_SEED_MAX_ITEMS, MESSAGE_MAX_CHARS,
};
mod nt_store_providers;
/// N6.1 P1 探针的原始回签字典；对外公开是为了让 `nt_quota_probe` 能构造它。
pub mod nt_store_quota;
pub use nt_store_quota::{QuotaLimit, QuotaWindow};
mod nt_store_routes;
mod nt_store_reply_tag;
pub mod nt_store_review;
mod nt_store_routines;
/// 重导出：同 [`LastStep`] 的理由（模块私有 ⇒ 调用点写不出具名类型），
/// 否则配平检查的读口只能拿位置性元组，而位置性元组正是本文件
/// `delivery_row` 取列事故的同款形状。
pub use nt_store_routines::StepRow;
mod nt_store_run_trace;
/// 重导出：同 [`StepRow`] 的理由 —— 轨迹域层要按字段取值
/// （`status` 原样透传），拿位置性元组就等于把列序写进业务代码。
pub use nt_store_run_trace::RunStoreRow;
mod nt_store_tasks;
mod nt_store_tool_calls;
mod nt_store_tool_facts;
/// 重导出：调用方能用 `.ok` / `.output`，但**写不出**该类型（模块私有），
/// 所以具名类型必须从这里出去，否则调用点只能继续拿位置性元组。
pub use nt_store_tasks::LastStep;
/// 重导出：同 [`LastStep`] 的理由（模块私有 ⇒ 调用点写不出具名类型）—— 配平
/// 检查要按 `call_id` 双向 join，两侧都得是具名行类型，不能是位置性元组。
pub use nt_store_tool_calls::ToolCallRow;
/// 重导出：同 [`ToolCallRow`] 的理由（模块私有 ⇒ 调用点写不出具名类型）。
pub use nt_store_tool_facts::ToolFact;
mod nt_store_ui_telemetry;
/// 重导出：复核/回放消费 `UiEventRow`/`UiAction`（模块私有 ⇒ 具名类型必须从此出）。
pub use nt_store_ui_telemetry::{UiAction, UiEventRow, UI_TELEMETRY_PURPOSE};
mod nt_store_upkeep;

impl NeobotStore {
    /// **仅测试**：执行裸 SQL。存在的唯一理由是**制造真实的存储错误**
    /// 来验证 fail-closed 分支（如「预算表被删 ⇒ 闸必须拒」）；生产代码不得调用。
    #[cfg(test)]
    pub fn exec_raw_for_test(&self, sql: &str) -> Result<(), NtBotError> {
        self.conn.execute_batch(sql)?;
        Ok(())
    }
    /// 更新一条委托的 acceptance_criteria（契约续做/修订）。
    ///
    /// 此方法允许在不创建新委托的情况下，更新现有委托的
    /// acceptance_criteria 字段。这主要用于编排者续做时追加指令。
    ///
    /// 参数：
    /// - `handoff_id`: 要更新的委托 ID
    /// - `expected_output`: 期望产出（保持不变或更新）
    /// - `new_criteria`: 新的 acceptance_criteria
    /// - `now_epoch`: 当前 epoch 秒
    ///
    /// 返回：更新后的 handoff
    pub fn update_handoff_contract(
        &self,
        handoff_id: &str,
        expected_output: &str,
        new_criteria: &str,
        now_epoch: i64,
    ) -> Result<Handoff, NtBotError> {
        // 先检查委托是否存在且非终态
        let handoff = self.get_handoff(handoff_id)?
            .ok_or_else(|| NtBotError::Store(format!("no such handoff '{handoff_id}'")))?;
        if handoff.state.is_terminal() {
            return Err(NtBotError::Store(format!(
                "handoff '{handoff_id}' is terminal; refusing to update contract"
            )));
        }
        // 更新 acceptance_criteria
        let criteria = new_criteria.trim().to_owned();
        if criteria.is_empty() {
            return Err(NtBotError::Invalid(
                "acceptance_criteria cannot be empty".to_owned(),
            ));
        }
        // 更新 expected_output（如果提供了非空值）
        let output = if expected_output.trim().is_empty() {
            handoff.expected_output.clone()
        } else {
            expected_output.trim().to_owned()
        };
        // 验证长度限制
        if output.chars().count() > crate::nt_handoff::MAX_CONTRACT_CHARS
            || criteria.chars().count() > crate::nt_handoff::MAX_CONTRACT_CHARS
        {
            return Err(NtBotError::Invalid(format!(
                "updated contract exceeds {}/{} chars",
                crate::nt_handoff::MAX_CONTRACT_CHARS,
                crate::nt_handoff::MAX_CONTRACT_CHARS
            )));
        }
        // 写入数据库
        let changed = self.conn.execute(
            "UPDATE handoffs SET acceptance_criteria=?2, expected_output=?3, updated_at=?4
             WHERE id=?1",
            params![handoff_id, &criteria, &output, now_epoch],
        )?;
        if changed == 0 {
            return Err(NtBotError::Store(format!("no such handoff '{handoff_id}'")));
        }
        // 返回更新后的 handoff
        let updated = self.get_handoff(handoff_id)?
            .ok_or_else(|| NtBotError::Store(format!("no such handoff '{handoff_id}' after update")))?;
        Ok(updated)
    }

}
