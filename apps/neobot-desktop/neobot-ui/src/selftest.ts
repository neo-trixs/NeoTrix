/**
 * 自测台 — 纯函数模块的 node 直跑校验（无 vitest 依赖）。
 *
 * 本项目的前端没有测试框架（`package.json` 只有 vite + tsc）。而 diff
 * 这类算法**不能靠肉眼验收**：画错了 diff 没人会发现，只会让人以为代码
 * 真的改了那一行。故给纯函数模块配一个零依赖自测台，用 tsc 编译后
 * `node` 直跑。
 *
 * 跑法（仓库 apps/neobot-desktop/frontend 下）：
 *   npm run selftest
 *
 * 只测**纯函数**（diff / highlight）。凡是要 DOM 或 IPC 的都不在这儿测 ——
 * 那是类型系统的事，不是这个台子的职责。
 */

import { MAX_EDITS, charSpans, diffLines, diffStat, splitLines } from "./diff.ts";
import { detectLanguage, highlight } from "./highlight.ts";
import { ancestorsOf, flattenTree, parentOf, sameEntries, type TreeEntry, type TreeRow } from "./tree.ts";
import { geomOf, mountLatestFloat, shouldFollow, syncFloat, type FloatEl, type FloatHost } from "./follow.ts";
import { LOCAL_COMMAND_STATUS, RUN_TURN_STATUSES, turnRanEngine, turnTaskToAttach } from "./turn_task.ts";

/** 失败项收集器。 */
class Failures {
  readonly items: string[] = [];

  /** 断言相等（消息里带上下文，便于定位）。 */
  eq<T>(actual: T, expected: T, what: string): void {
    const a = JSON.stringify(actual);
    const b = JSON.stringify(expected);
    if (a !== b) this.items.push(`${what}\n    实际 ${a}\n    期望 ${b}`);
  }

  /** 断言为真。 */
  ok(cond: boolean, what: string): void {
    if (!cond) this.items.push(what);
  }
}

function testSplitLines(f: Failures): void {
  f.eq(splitLines(""), [], "splitLines(空串) 应为 0 行");
  f.eq(splitLines("a"), ["a"], "splitLines(单行无换行)");
  f.eq(splitLines("a\n"), ["a"], "末尾换行不算多一行");
  f.eq(splitLines("a\n\n"), ["a", ""], "空行是真实的行");
  f.eq(splitLines("a\r\nb"), ["a\r", "b"], "CRLF 保留在行尾（不擅自归一）");
}

function testIdentity(f: Failures): void {
  const same = diffLines("a\nb\nc", "a\nb\nc");
  f.eq(same.hunks.length, 0, "完全相同 → 无 hunk");
  f.eq(same.added, 0, "完全相同 → added=0");
  f.eq(diffStat(same), "", "完全相同 → stat 为空串");
}

function testPureAddRemove(f: Failures): void {
  const add = diffLines("a\nb", "a\nb\nc");
  f.eq(add.added, 1, "纯新增 added=1");
  f.eq(add.removed, 0, "纯新增 removed=0");
  f.eq(add.hunks.length, 1, "纯新增 → 1 个 hunk");

  const del = diffLines("a\nb\nc", "a\nb");
  f.eq(del.added, 0, "纯删除 added=0");
  f.eq(del.removed, 1, "纯删除 removed=1");

  // 从空到有 = 全新增。
  const fromEmpty = diffLines("", "x\ny");
  f.eq(fromEmpty.added, 2, "空 → 两行 = added 2");
  const toEmpty = diffLines("x\ny", "");
  f.eq(toEmpty.removed, 2, "两行 → 空 = removed 2");
}

function testReplacementIsPaired(f: Failures): void {
  const got = diffLines("alpha\nbeta\ngamma", "alpha\nBETA\ngamma");
  f.eq(got.added, 1, "改一行 = added 1");
  f.eq(got.removed, 1, "改一行 = removed 1");
  const del = got.hunks[0].lines.filter((l) => l.op === "del");
  const add = got.hunks[0].lines.filter((l) => l.op === "add");
  f.eq(del.length, 1, "恰好 1 个 del 行");
  f.eq(add.length, 1, "恰好 1 个 add 行");
  // 配对 → 两行都该有 spans（「改蓝配对」的前提）。
  f.ok(del[0].spans !== undefined, "配对的 del 行应带行内 spans");
  f.ok(add[0].spans !== undefined, "配对的 add 行应带行内 spans");
  // 行内：只有 BETA→BETA 是改的，"eta" 与 "ETA" 是不同的。
  const spans = del[0].spans ?? [];
  const delText = spans.filter((s) => s.kind === "del").map((s) => s.text).join("");
  const addText = spans.filter((s) => s.kind === "add").map((s) => s.text).join("");
  f.eq(delText, "beta", "行内 del 片段应拼回原行");
  f.eq(addText, "BETA", "行内 add 片段应拼回新行");
}

function testCharSpansRoundTrip(f: Failures): void {
  // 不变：单段 eq。
  f.eq(charSpans("abc", "abc"), [{ kind: "eq", text: "abc" }], "相同串 → 单 eq 段");
  // 纯插入。
  const ins = charSpans("ac", "abc");
  f.eq(
    ins.filter((s) => s.kind === "add").map((s) => s.text).join(""),
    "b",
    "纯插入：add 片段 = 'b'",
  );
  // 纯删除。
  const rem = charSpans("abc", "ac");
  f.eq(
    rem.filter((s) => s.kind === "del").map((s) => s.text).join(""),
    "b",
    "纯删除：del 片段 = 'b'",
  );
  // 换字：两侧各只含变化的那个字符。
  const sub = charSpans("cat", "cut");
  f.eq(sub.filter((s) => s.kind === "del").map((s) => s.text).join(""), "a", "换字 del='a'");
  f.eq(sub.filter((s) => s.kind === "add").map((s) => s.text).join(""), "u", "换字 add='u'");
  // 关键不变式：eq+del 拼起来 === 原串；eq+add 拼起来 === 新串。
  const samples: Array<[string, string]> = [
    ["hello world", "hello brave world"],
    ["fn main() {}", "fn main() -> i32 {}"],
    ["a\nb\nc", "a\nx\nc"],
    ["完全一样的行", "换了一行的内容"],
    ["", "x"],
    ["x", ""],
  ];
  for (const [before, after] of samples) {
    const spans = charSpans(before, after);
    const oldText = spans.filter((s) => s.kind !== "add").map((s) => s.text).join("");
    const newText = spans.filter((s) => s.kind !== "del").map((s) => s.text).join("");
    f.eq(oldText, before, `charSpans 旧侧可还原：${before} → ${after}`);
    f.eq(newText, after, `charSpans 新侧可还原：${before} → ${after}`);
  }
}

function testAdjacentSpansAreMerged(f: Failures): void {
  // 相邻同类必须合并，否则一行能出几百个 span。
  const spans = charSpans("aaaa", "aabb");
  for (let i = 1; i < spans.length; i += 1) {
    f.ok(
      spans[i - 1].kind !== spans[i].kind,
      `相邻同类 span 未合并：${spans[i - 1].kind} 后又是 ${spans[i].kind}`,
    );
  }
}

function testContextFolding(f: Failures): void {
  // 25 行里只改第 12 行 → 应该只有一个 hunk，且不含首尾行。
  const lines: string[] = [];
  for (let i = 1; i <= 25; i += 1) lines.push(`line ${i}`);
  const after = lines.slice();
  after[11] = "line 12 CHANGED";
  const got = diffLines(lines.join("\n"), after.join("\n"));
  f.eq(got.hunks.length, 1, "单点改动 → 1 个 hunk");
  const texts = got.hunks[0].lines.map((l) => l.text);
  f.ok(!texts.includes("line 1"), "上下文折叠应丢掉第 1 行");
  f.ok(!texts.includes("line 25"), "上下文折叠应丢掉第 25 行");
  f.ok(texts.includes("line 12 CHANGED"), "改动行必须在");
  f.ok(texts.includes("line 9"), "改动行前 3 行上下文在");
  f.ok(texts.includes("line 15"), "改动行后 3 行上下文在");
  f.ok(got.hunks[0].header.startsWith("@@"), "hunk 必须有 @@ 表头");
}

function testDistantChangesMakeTwoHunks(f: Failures): void {
  const lines: string[] = [];
  for (let i = 1; i <= 40; i += 1) lines.push(`l${i}`);
  const after = lines.slice();
  after[1] = "l2 X";
  after[37] = "l38 Y";
  const got = diffLines(lines.join("\n"), after.join("\n"));
  f.eq(got.hunks.length, 2, "相距很远的两处改动 → 2 个 hunk");
  f.eq(got.added, 2, "两处改动 added=2");
  f.eq(got.removed, 2, "两处改动 removed=2");
}

function testLineNumbers(f: Failures): void {
  const got = diffLines("a\nb\nc", "a\nB\nc");
  const del = got.hunks[0].lines.find((l) => l.op === "del");
  const add = got.hunks[0].lines.find((l) => l.op === "add");
  // b 在旧侧是第 2 行。
  f.eq(del?.oldNo, 2, "del 行的旧侧行号");
  f.eq(del?.newNo, null, "del 行没有新侧行号");
  f.eq(add?.newNo, 2, "add 行的新侧行号");
  f.eq(add?.oldNo, null, "add 行没有旧侧行号");
}

function testUnbalancedPairIsNotForced(f: Failures): void {
  // 删 2 行、加 1 行：只能配 1 对，多出的那个 del 整体标。
  const got = diffLines("k\na\nb\nz", "k\nz");
  const delLines = got.hunks[0].lines.filter((l) => l.op === "del");
  const addLines = got.hunks[0].lines.filter((l) => l.op === "add");
  f.eq(delLines.length, 2, "删 2 行");
  f.eq(addLines.length, 0, "纯删除不该有 add 行");
  // 纯删除时每行都该整体标 del。
  for (const line of delLines) {
    f.ok(line.spans !== undefined, "未配对的 del 行也应有 spans（整体标）");
  }
}

function testDegradationIsLabelled(f: Failures): void {
  // 构造改动量超过 MAX_EDITS 的输入 → 必须降级并**标注**。
  // 纯替换的 D 约等于 2×改动行数，故行数取到 MAX_EDITS 以上才够触发。
  const before: string[] = [];
  const after: string[] = [];
  for (let i = 0; i < MAX_EDITS; i += 1) {
    before.push(`old ${i}`);
    after.push(`new ${i}`);
  }
  const got = diffLines(before.join("\n"), after.join("\n"));
  f.ok(got.truncated, "超限必须标 truncated");
  f.ok(got.note.length > 0, "超限必须给出降级原因（不能静默）");
  f.ok(got.note.includes("不是精确 diff"), "降级说明要讲清不是精确 diff");
  // 降级后仍然是**诚实的**：增删行数对得上。
  f.eq(got.added, MAX_EDITS, "降级后 added 仍要准确");
  f.eq(got.removed, MAX_EDITS, "降级后 removed 仍要准确");
}

function testModerateRewriteStaysExact(f: Failures): void {
  // 上限不能「一碰就降级」：中等规模的重写必须仍是精确 diff。
  const before: string[] = [];
  const after: string[] = [];
  for (let i = 0; i < 200; i += 1) {
    before.push(`keep ${i}`);
    after.push(`keep ${i}`);
  }
  for (let i = 0; i < 100; i += 1) {
    before.push(`old ${i}`);
    after.push(`new ${i}`);
  }
  const got = diffLines(before.join("\n"), after.join("\n"));
  f.ok(!got.truncated, "200 行级重写不该降级");
  f.eq(got.note, "", "未降级时 note 应为空");
  f.eq(got.added, 100, "精确 diff 的 added 要准");
  f.eq(got.removed, 100, "精确 diff 的 removed 要准");
}

function testAddBeforeDelStillPairs(f: Failures): void {
  // 回归锁：Myers 回溯可能输出「add 在前、del 在后」。
  // 曾因配对循环只找「del 段 → 其后 add 段」而整块丢失行内高亮。
  // 逐个枚举单字符替换，验证**每个**被改的行都拿到了 spans。
  const alphabet = ["a", "b", "c", "d"];
  for (const before of alphabet) {
    for (const after of alphabet) {
      if (before === after) continue;
      const got = diffLines(`x\n${before}\ny`, `x\n${after}\ny`);
      const del = got.hunks[0].lines.find((l) => l.op === "del");
      const add = got.hunks[0].lines.find((l) => l.op === "add");
      f.ok(del !== undefined, `${before}→${after}: 应有 del 行`);
      f.ok(add !== undefined, `${before}→${after}: 应有 add 行`);
      if (!del || !add) continue;
      f.ok(del.spans !== undefined, `${before}→${after}: del 行应有行内 spans`);
      f.ok(add.spans !== undefined, `${before}→${after}: add 行应有行内 spans`);
      if (!del.spans || !add.spans) continue;
      // 两侧各自能还原（行内片段拼回去 = 原行/新行）。
      const delText = del.spans.filter((s) => s.kind !== "add").map((s) => s.text).join("");
      const addText = add.spans.filter((s) => s.kind !== "del").map((s) => s.text).join("");
      f.eq(delText, before, `${before}→${after}: 旧侧可还原`);
      f.eq(addText, after, `${before}→${after}: 新侧可还原`);
    }
  }
}

function testHighlightEscapesFirst(f: Failures): void {
  // 高亮的头号不变式：先转义，再切 token。忘了转义就是 XSS。
  const evil = `<script>alert(1)</script>`;
  const out = highlight(evil, "plain");
  f.ok(!out.includes("<script>"), "高亮必须转义 <script>");
  f.ok(out.includes("&lt;"), "尖括号应被转义成实体");
  // 注意别断言「不含 &」—— `&lt;` 本身就含 &。真正的不变式是
  // **没有裸的尖括号漏网**。
  f.ok(!out.includes("<script"), "不应有裸 <");
  f.ok(!out.includes(">"), "不应有裸 >");
  f.ok(out.includes("&amp;") || out.includes("&lt;"), "特殊字符应成实体");
  // 标签只有我们自己的 span，不含用户可控标签名。
  f.ok(!/<\/?(?!span\b)[a-z]/i.test(out), `输出里出现了非 span 标签：${out}`);
}

function testHighlightRoundTripsText(f: Failures): void {
  const samples: Array<[string, string]> = [
    ["const a = 1;", "ts"],
    ["fn main() { println!(\"hi\"); }", "rust"],
    ["{\n  \"a\": [1, 2]\n}", "json"],
    ["# 标题\n\n正文 **粗** `码`", "markdown"],
    ["plain text, nothing to do", "plain"],
  ];
  for (const [src, lang] of samples) {
    const html = highlight(src, lang);
    // 去掉所有标签后，文本必须与源文一致（丢了字符就是切错了）。
    const text = html
      .replace(/<[^>]*>/g, "")
      .replace(/&lt;/g, "<")
      .replace(/&gt;/g, ">")
      .replace(/&quot;/g, '"')
      .replace(/&#39;/g, "'")
      .replace(/&amp;/g, "&");
    f.eq(text, src, `高亮丢字符（${lang}）：${JSON.stringify(src)} → ${JSON.stringify(text)}`);
  }
}

function testLanguageDetection(f: Failures): void {
  f.eq(detectLanguage("a.rs"), "rust", "按 .rs 判 rust");
  f.eq(detectLanguage("a.TS"), "ts", "扩展名大写不敏感");
  f.eq(detectLanguage("x.py"), "python", ".py → python");
  f.eq(detectLanguage("x.json"), "json", ".json → json");
  f.eq(detectLanguage("README.md"), "markdown", ".md → markdown");
  // 认得出 Makefile / Dockerfile 这类**知名**文件名不是瞎猜。
  f.eq(detectLanguage("Makefile"), "shell", "Makefile → shell");
  f.eq(detectLanguage("package.json"), "json", "package.json → json");
  // 真认不出的才回落 plain。
  f.eq(detectLanguage("x.unknownext"), "plain", "未知扩展名 → plain");
  f.eq(detectLanguage("some-random-file"), "plain", "无扩展名未知名 → plain");
  f.eq(detectLanguage(""), "plain", "空名 → plain");
}

function testPathHelpers(f: Failures): void {
  f.eq(parentOf("a/b/c.txt"), "a/b", "parentOf 取到目录");
  f.eq(parentOf("top.txt"), "", "顶层文件的父是空串（= 工作区根）");
  f.eq(parentOf(""), "", "空串的父还是空串");

  f.eq(ancestorsOf("a/b/c.txt"), ["a", "a/b"], "祖先含每一级目录，不含文件本身");
  f.eq(ancestorsOf("top.txt"), [], "顶层文件没有祖先目录");
  f.eq(ancestorsOf("a/b"), ["a"], "目录的祖先不含自己");
  f.eq(ancestorsOf(""), [], "空路径无祖先");
  // 祖先顺序必须是根→深（面包屑要按这个顺序逐个展开）。
  f.eq(ancestorsOf("x/y/z/w.txt"), ["x", "x/y", "x/y/z"], "祖先由浅到深");
}

// ---- 侧边栏渲染（`render.ts`）----
//
// 前面那几节验的是「算得对不对」，这一节验的是**画出来对不对**。
// 两类都出过事，且都不可能被 `tsc` 抓到：
// 1. **XSS**：文件名、git 提交信息、diff 片段全来自磁盘 / 模型 / 远端，
//    拼进 `innerHTML` 前不转义就是一个存储型 XSS（本项目 CSP 是
//    `script-src 'self'`，拦不住 `<img onerror>`）；
// 2. **画反**：行号取错侧、a11y 属性漏了、少说一句「已截断」——
//    编译全过，肉眼扫一眼也看不出来。
// 故这里**不测「字符串等于某串」**，而测**结构 + 不变式**：
// 标签只能是我们的、属性齐全、行号在正确的一侧。

/**
 * 抽出输出里出现的**全部标签名**。
 *
 * 「转义了没有」不能断言 `!out.includes("<img")` 就算完 —— 那只查了一个
 * payload。真正的不变式是**白名单**：输出里除我们自己那几个标签外，
 * 不该出现任何别的标签名（攻击者的标签名由磁盘决定，不受我们控制）。
 */

/** 跑全部自测；返回失败项（空数组 = 全过）。 */
/**
 * 任务卡归属（`turn_task`）。
 *
 * 这组用例是**回归锁**：曾经收尾处无条件取 `tasks[0]`，于是本地指令
 * （`/help` 之类，**不进跑轮**）也会把**上一轮真实对话**的任务卡挂到自己气泡下。
 * 修法是改用**语义判据**（这一轮到底跑没跑轮），所以这里特意包含一条
 * 「列表非空也必须不挂」——防止有人后来把判据退化成「列表空不空」而测试照样绿。
 */
function testTurnTaskAttribution(f: Failures): void {
  const before = new Set(["old-1", "old-2"]);
  const stale = [
    { id: "old-2", conversation_id: "g1" },
    { id: "old-1", conversation_id: "g1" },
  ];
  const fresh = [
    { id: "t-new", conversation_id: "g1" },
    { id: "old-2", conversation_id: "g1" },
  ];

  f.ok(!turnRanEngine(LOCAL_COMMAND_STATUS), "本地指令不算跑轮");
  f.ok(turnRanEngine("done"), "done 算跑轮");
  f.ok(turnRanEngine("continue"), "continue 算跑轮");
  f.ok(turnRanEngine("needs_clarification"), "needs_clarification 算跑轮");
  f.ok(turnRanEngine("blocked"), "blocked 算跑轮");
  f.ok(turnRanEngine("waiting"), "waiting 算跑轮");
  f.ok(!turnRanEngine(""), "空 status 必须 fail-closed");
  f.ok(!turnRanEngine("随便什么"), "未知 status 必须 fail-closed");
  f.ok(
    !RUN_TURN_STATUSES.includes(LOCAL_COMMAND_STATUS),
    "本地指令不得混进跑轮终态白名单（否则语义闸自己就漏了）",
  );

  // 缺陷现场：本地指令 + 库里全是上一轮任务 → 绝不挂
  f.eq(
    turnTaskToAttach(LOCAL_COMMAND_STATUS, "g1", before, stale)?.id,
    undefined,
    "本地指令绝不挂上一轮的任务卡（缺陷现场）",
  );
  // 判据必须是语义而非存在性：列表**非空**也照样不挂
  f.eq(
    turnTaskToAttach(LOCAL_COMMAND_STATUS, "g1", new Set<string>(), [])?.id,
    undefined,
    "本地指令 + 空库 → 也不挂（不许用『列表空不空』当判据）",
  );
  // 真实跑轮：只认窗口内新建的那条
  f.eq(
    turnTaskToAttach("done", "g1", before, fresh)?.id,
    "t-new",
    "真实跑轮挂本轮新建的任务",
  );
  f.eq(
    turnTaskToAttach("done", "g1", before, stale)?.id,
    undefined,
    "真实跑轮但无新建 → 不挂，且**不退回 tasks[0]**",
  );
  // 别人的任务不认
  f.eq(
    turnTaskToAttach("done", "g1", before, [{ id: "t-x", conversation_id: "g9" }])?.id,
    undefined,
    "别的会话的新任务不挂",
  );
  f.eq(
    turnTaskToAttach("done", "g1", before, [{ id: "t-x", conversation_id: null }])?.id,
    undefined,
    "无归属的新任务不挂",
  );
  // 读不到就不猜（宁可少挂一张卡，也不挂错）
  f.eq(turnTaskToAttach("done", "g1", null, fresh)?.id, undefined, "起点快照缺失 → 不挂");
  f.eq(turnTaskToAttach("done", "g1", before, null)?.id, undefined, "终点列表缺失 → 不挂");
  // 未知本地标记变体也 fail-closed
  f.eq(
    turnTaskToAttach("本地指令v2", "g1", before, fresh)?.id,
    undefined,
    "未知的本地标记变体必须 fail-closed",
  );
}

export function runSelfTest(): string[] {
  const f = new Failures();
  testScrollFollow(f);
  testLatestFloat(f);
  testTurnTaskAttribution(f);
  testSplitLines(f);
  testIdentity(f);
  testPureAddRemove(f);
  testReplacementIsPaired(f);
  testCharSpansRoundTrip(f);
  testAdjacentSpansAreMerged(f);
  testContextFolding(f);
  testDistantChangesMakeTwoHunks(f);
  testLineNumbers(f);
  testUnbalancedPairIsNotForced(f);
  testAddBeforeDelStillPairs(f);
  testDegradationIsLabelled(f);
  testModerateRewriteStaysExact(f);
  testHighlightEscapesFirst(f);
  testHighlightRoundTripsText(f);
  testLanguageDetection(f);
  testPathHelpers(f);
  return f.items;
}

/**
 * 滚动跟随判据 —— 防回归：用户往上翻历史**不得**被拽回底部。
 *
 * 这条判据反了不会崩，只会「一直往下滑」，肉眼极易漏；
 * 而 3 处调用点（首帧 / 每帧流式 / 工具步骤）全靠它，所以必须钉死。
 */
function testScrollFollow(f: Failures): void {
  const T = 100;
  // 距底 12px（贴着底部）→ 跟随
  f.eq(shouldFollow({ distance: 12, threshold: T, viewport: 600, content: 3000 }), true, "滚动/贴底跟随")
  // 距底 99px（阈值内）→ 跟随
  f.eq(shouldFollow({ distance: 99, threshold: T, viewport: 600, content: 3000 }), true, "滚动/阈值内跟随")
  // 距底 100px（**恰好**等于阈值）→ 不跟随
  // 判据是 `distance < threshold`，不是 `<=`。
  f.eq(shouldFollow({ distance: 100, threshold: T, viewport: 600, content: 3000 }), false, "滚动/阈值边界不跟随")
  // 距底 2400px（翻到很上面）→ 浮出「Latest messages」
  f.eq(shouldFollow({ distance: 2400, threshold: T, viewport: 600, content: 3000 }), false, "滚动/翻历史浮出浮层")
  // 内容不溢出 → 恒跟随，且**不**浮层（「底部」无从谈起）
  f.eq(shouldFollow({ distance: 300, threshold: T, viewport: 600, content: 600 }), true, "滚动/不溢出恒跟随")
  // 刚好装满 → 同上
  f.eq(shouldFollow({ distance: 0, threshold: T, viewport: 600, content: 600 }), true, "滚动/刚好装满恒跟随")
  // 浮点容差：距底 -0.4px 不该让浮层闪一下
  f.eq(shouldFollow({ distance: -0.4, threshold: T, viewport: 600, content: 3000 }), true, "滚动/浮点容差")

  // geomOf：从真实滚动几何算出 distance，别手算错符号。
  f.eq(geomOf({ scrollTop: 0, scrollHeight: 3000, clientHeight: 600 }, T).distance, 2400, "滚动/geomOf 距底")
  f.eq(geomOf({ scrollTop: 2400, scrollHeight: 3000, clientHeight: 600 }, T).distance, 0, "滚动/geomOf 在底")
  // 端到端：滚到顶 ⇒ 不跟随（这是历史上被强制拽回的那一帧）
  f.eq(shouldFollow(geomOf({ scrollTop: 0, scrollHeight: 3000, clientHeight: 600 }, T)), false, "滚动/端到端顶部不跟随")
}

/** 造一个够用的假滚动容器 / 假按钮（plain node，无 jsdom 依赖）。 */
function stubHost(over: Partial<{ scrollTop: number; scrollHeight: number; clientHeight: number }> = {}) {
  const kids: any[] = [];
  const host = {
    scrollTop: over.scrollTop ?? 0,
    scrollHeight: over.scrollHeight ?? 3000,
    clientHeight: over.clientHeight ?? 600,
    appendChild(el: unknown) { kids.push(el); },
    querySelector(sel: string) { return sel === ".latest-float" ? (kids[0] ?? null) : null; },
    count: () => kids.length,
  };
  return host;
}
function stubBtn(): FloatEl {
  const cls = new Set<string>();
  return {
    className: "", textContent: "", type: "", onclick: null,
    classList: { toggle: (c, on) => (on ? cls.add(c) : cls.delete(c)),
                 contains: (c) => cls.has(c) },
  };
}

/**
 * 浮层**接线** —— 防回归：读错滚动元素 / 懒建 / 点不回底。
 *
 * 这三条全是「判据对但接线错」型 bug，纯函数测试一条都抓不到。
 */
function testLatestFloat(f: Failures): void {
  const T = 100;
  // ① 启动即建：贴底状态下挂载，DOM 里就该有按钮（且隐藏）
  const h1 = stubHost({ scrollTop: 2400 });
  const b1 = mountLatestFloat(h1, T, stubBtn);
  f.eq(b1.classList.contains("hidden"), true, "浮层/贴底时隐藏");
  f.eq(b1.textContent, "Latest messages ↓", "浮层/文案对齐 openmuse");
  f.eq(b1.type, "button", "浮层/是 button");

  // ② 翻上去 → 显示
  h1.scrollTop = 0;
  f.eq(syncFloat(b1, h1, T), true, "浮层/翻历史显示");
  f.eq(b1.classList.contains("hidden"), false, "浮层/显示时无 hidden");

  // ③ 点浮层 → 回到底且隐藏
  b1.onclick?.();
  f.eq(h1.scrollTop, h1.scrollHeight, "浮层/点击回底");
  f.eq(b1.classList.contains("hidden"), true, "浮层/回底后隐藏");

  // ④ 幂等：重复挂载不再 append 第二个
  const before = h1.querySelector(".latest-float");
  mountLatestFloat(h1, T, stubBtn);
  f.ok(h1.querySelector(".latest-float") === before, "浮层/幂等（同一性，非深比较）");
  f.eq(h1.count(), 1, "浮层/只挂了一个");

  // ⑤ ⛔ 内容不溢出时**不得**显示浮层（没有「底部」可言）
  const h2 = stubHost({ scrollHeight: 400, clientHeight: 600, scrollTop: 0 });
  const b2 = mountLatestFloat(h2, T, stubBtn);
  f.eq(b2.classList.contains("hidden"), true, "浮层/不溢出不显示");
}
