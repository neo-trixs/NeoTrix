# Handoff 2026-10-15（补充：registry 登记 + find 时间谓词失效）

## 本窗补记两件事

### 1. 安全门已登记（`gate-registry.tsv` +1 行）

`check-path-rewrite-safety.sh` 登记为 **opaque**，注记诚实：
探针需写工作树 `.md`，在共享树下探针自身即污染 ⇒ 不固化探针，
有效性以干净检出实测为准（四判据死/活两态均已实测）。

### 2. ⭐ 方法论级发现：本环境 `find -mmin` 时间谓词全坏

**实证**（2026-10-15，可复现）：

```
touch -t 202510150900 /tmp/oldfile   # 约 1 年前的文件
find /tmp/oldfile -mmin -10  → HOT   # 错：应为 COLD
find /tmp/oldfile -mmin +60  → MATCH # 对
```

1 年前的文件同时匹配 `-10` 和 `+60` ⇒ `-N`（less than）语义失效。
连带结论：本窗及之前用 `find … -mmin -10` 做的 **HOT/COLD 判定全部不可信**。

**为什么没出事故**：每次实质动作都另有 git-status/内容归属双重验证；
mtime 只是辅助信号。但"辅助信号恒报 HOT"会让人**过度保守**
（不敢碰实际已冷的文件）或在某天反转成恒报 COLD 时**误碰热文件**。

**替代判据**（已验证有效）：

```python
(time.time() - os.path.getmtime(f)) / 60  # 真实 age（分钟）
```

建议：把这条写进 RUST-STANDARDS / AGENTS 的取证纪律（`find -mmin`
在本机不可用），或修一个 `nt_hot.py` 小门统一热度判定。

## 门态

registry 登记后未跑全门（单行 TSV 追加，零行为影响）；
drift 仍 7 新增（他窗 HOT 文件，触发器未到）。
