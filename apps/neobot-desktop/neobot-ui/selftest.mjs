// 自测入口（2026-09-29 补）。
//
// 为什么是这个文件而不是让 `selftest.ts` 自己跑：tsc 编译出的 `.js` 在
// 本仓 `package.json` 没有 `"type"` 字段时会被 node 当 **ESM**（node ≥ 20 的
// 行为），而 tsc `--module commonjs` 产出的是 CJS —— `exports is not defined`
// 与 `loadESMFromCJS` 两轮报错就是这么来的。与其和 node 的模块探测较劲，
// 不如**在 node 里直接跑 TS 源**：node 25 支持类型擦除（`--experimental-strip-types`
// 默认开），零构建步骤。
import { runSelfTest } from "./src/selftest.ts";
const failures = runSelfTest();
if (failures.length === 0) {
  console.log("selftest: 全部通过");
} else {
  console.error(`selftest: ${failures.length} 项失败`);
  for (const f of failures) console.error("  " + f);
  process.exitCode = 1;
}
