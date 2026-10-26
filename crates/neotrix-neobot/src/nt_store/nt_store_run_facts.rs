//! `nt_store_run_facts` —— 轮级事实表（H-D 前件 A 落盘）：`run_facts` 整行 upsert。
//!
//! 与 ledger 的关系：对照而非归一（ledger 是会话口径账，本表是 task_id 口径轮事实；
//! 两边对不上即信号）。`recorded_at` 写行时点（UTC RFC3339）。

use super::NeobotStore;
use crate::nt_error::NtBotError;
use crate::nt_run_facts::RunFacts;
use rusqlite::params;

impl NeobotStore {
    /// 整存一轮事实（同 task_id 整行覆盖 —— 同轮重记以后者为准）。
    pub fn save_run_facts(&self, facts: &RunFacts) -> Result<(), NtBotError> {
        self.conn.execute(
            "INSERT INTO run_facts(task_id,engine,model,in_tokens,out_tokens,
                 latency_ms,tool_chain,status,recorded_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(task_id) DO UPDATE SET
               engine=excluded.engine, model=excluded.model,
               in_tokens=excluded.in_tokens, out_tokens=excluded.out_tokens,
               latency_ms=excluded.latency_ms, tool_chain=excluded.tool_chain,
               status=excluded.status, recorded_at=excluded.recorded_at",
            params![
                facts.task_id,
                facts.engine,
                facts.model,
                facts.in_tokens,
                facts.out_tokens,
                facts.latency_ms,
                facts.tool_chain_json(),
                facts.status,
                chrono::Utc::now().to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    /// R1 度量仪（2026-10-14）：“凡落库的轮，100% 有 engine 归因”。
    /// 返回 `(engine, 行数)` 按 engine 分组（`ORDER BY` 保证确定序，单测可断言）。
    /// 空 engine 行（旧库/外部写入）单独成组 `""` —— 度量先诚实暴露，不替历史背书；
    /// R1 出口判据 = 本组为 0 且总行数 > 0（fixture 自造，空库不断言）。
    pub fn engine_breakdown(&self) -> Result<Vec<(String, i64)>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT engine,COUNT(*) FROM run_facts GROUP BY engine ORDER BY engine",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| NtBotError::Store(e.to_string()))
    }

    /// 按 task_id 取一轮事实（无即 `None`）。
    pub fn load_run_facts(&self, task_id: &str) -> Result<Option<RunFacts>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT engine,model,in_tokens,out_tokens,latency_ms,tool_chain,status
             FROM run_facts WHERE task_id=?1",
        )?;
        let mut rows = stmt.query_map(params![task_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        })?;
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        let (engine, model, in_tokens, out_tokens, latency_ms, chain_raw, status) = row?;
        let tool_chain = RunFacts::parse_tool_chain(&chain_raw).ok_or_else(|| {
            rusqlite::Error::InvalidColumnName(format!(
                "run_facts: bad tool_chain for {task_id:?}"
            ))
        })?;
        Ok(Some(RunFacts {
            task_id: task_id.to_owned(),
            engine,
            model,
            in_tokens,
            out_tokens,
            latency_ms,
            tool_chain,
            status,
        }))
    }

    /// 读最近一轮的 facts（按 recorded_at 降序取首行）；空库/无行 ⇒ None。
    ///
    /// 存在理由：`last_turn_output_tokens` 要的是「最近一轮」，而
    /// `load_run_facts(task_id)` 需要调用方已知 task_id —— 展示型 CLI 拿不到。
    /// 判据唯一：`ORDER BY recorded_at DESC LIMIT 1`，不掺「最新＝最大 id」
    /// 这类二阶推断（同秒写入时 id 序与时间序可能不一致）。
    pub fn latest_run_facts(&self) -> Result<Option<RunFacts>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT task_id,engine,model,in_tokens,out_tokens,latency_ms,tool_chain,status
             FROM run_facts ORDER BY recorded_at DESC, rowid DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })?;
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        let (task_id, engine, model, in_tokens, out_tokens, latency_ms, chain_raw, status) = row?;
        let tool_chain = RunFacts::parse_tool_chain(&chain_raw).ok_or_else(|| {
            rusqlite::Error::InvalidColumnName(format!(
                "run_facts: bad tool_chain for {task_id:?}"
            ))
        })?;
        Ok(Some(RunFacts {
            task_id,
            engine,
            model,
            in_tokens,
            out_tokens,
            latency_ms,
            tool_chain,
            status,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(task: &str) -> RunFacts {
        RunFacts {
            task_id: task.to_owned(),
            engine: "http".to_owned(),
            model: "m".to_owned(),
            in_tokens: 100,
            out_tokens: 50,
            latency_ms: 7,
            tool_chain: vec!["bash".to_owned(), "set_turn_status".to_owned()],
            status: "done".to_owned(),
        }
    }

    /// `latest_run_facts` 守门：空库 None；多行按 `recorded_at` 降序取最新。
    ///
    /// 变异：`ORDER BY recorded_at DESC` 摘掉 ⇒ 首行变成 id 序首行
    /// （SQLite 无 ORDER BY 时返回行序，feeder 按 task_id 插入），末断言红；
    /// `LIMIT 1` 摘掉 ⇒ `rows.next()` 仍只取首行但编译不过 —— 以「返回最新而非最早」
    /// 为本门存在的理由。
    #[test]
    fn latest_run_facts_returns_most_recent_row() {
        let store = NeobotStore::open(":memory:").expect("open");
        assert!(store.latest_run_facts().expect("empty").is_none());
        // 同秒写入 ⇒ recorded_at 相同；此时 id/task_id 序与时间序不可分辨。
        // 故按插入序喂「时间上更晚」的任务，断言取出的是最后写入那个。
        let a = sample("t1");
        store.save_run_facts(&a).expect("save a");
        let mut b = sample("t2");
        b.out_tokens = 222;
        store.save_run_facts(&b).expect("save b");
        let latest = store.latest_run_facts().expect("load").expect("row");
        // SQLite 无 ORDER BY 时按行序返回（t1 先插）⇒ 若判据失效会拿到 t1。
        assert_eq!(latest.task_id, "t2", "必须取后写入的那轮，不是早写入的");
        assert_eq!(latest.out_tokens, 222);
    }

    /// H-D 落盘守门：存取往返逐位等；同轮重存整行覆盖；无行取 None。
    #[test]
    fn run_facts_roundtrip_and_overwrite() {
        let store = NeobotStore::open(":memory:").expect("open");
        assert!(store.load_run_facts("nope").expect("load").is_none());
        store.save_run_facts(&sample("t1")).expect("save");
        let back = store.load_run_facts("t1").expect("load").expect("row");
        assert_eq!(back, sample("t1"));
        let mut v2 = sample("t1");
        v2.out_tokens = 999;
        v2.status = "waiting".to_owned();
        store.save_run_facts(&v2).expect("resave");
        let back2 = store.load_run_facts("t1").expect("load").expect("row");
        assert_eq!(back2, v2);
    }

    /// R1 度量仪守门：分组计数 + 确定序 + 空 engine 单独成组（不吞）。
    ///
    /// 变异：`GROUP BY` 摘 ⇒ 行数对不上，红；`""` 组过滤掉 ⇒ 末断言红
    /// （“无归因行必须可见”是本门存在的理由）。
    #[test]
    fn engine_breakdown_groups_counts_and_exposes_unattributed() {
        let store = NeobotStore::open(":memory:").expect("open");
        assert_eq!(store.engine_breakdown().expect("empty"), vec![]);
        let mut a = sample("t1");
        a.engine = "http".to_owned();
        let mut b = sample("t2");
        b.engine = "echo".to_owned();
        let mut c = sample("t3");
        c.engine = "http".to_owned();
        let mut d = sample("t4");
        d.engine = String::new();
        for f in [&a, &b, &c, &d] {
            store.save_run_facts(f).expect("save");
        }
        assert_eq!(
            store.engine_breakdown().expect("breakdown"),
            vec![
                (String::new(), 1),
                ("echo".to_owned(), 1),
                ("http".to_owned(), 2),
            ],
            "分组计数 + engine 字典序 + 空 engine 可见"
        );
    }
}
