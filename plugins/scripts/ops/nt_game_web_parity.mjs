#!/usr/bin/env node
// nt_game_web_parity.mjs —— 生成式游戏的跨运行时对账门（Rust 规则 ↔ 浏览器规则）。
//
// 为什么需要它：`nt_web.rs` 导出的 HTML 内嵌 `nt_web_engine.js`，那是
// `nt_synth.rs` 的手工镜像。镜像会漂移，而「导出了一份 HTML」不等于
// 「那份 HTML 与 Rust 走同一步棋」。本门拿**同一份夹具**（
// `fixtures/web_parity.json`，由 Rust 侧生成）驱动两个运行时，逐手比对
// 状态指纹；任何一步不一致即判红。
//
// 用法：
//   node plugins/scripts/ops/nt_game_web_parity.mjs            # 真判
//   node plugins/scripts/ops/nt_game_web_parity.mjs --selftest # 机制自证（改坏规则必须红）
//
// 退出码：0 全绿 · 1 有漂移 · 2 环境/用法错（夹具缺失、引擎加载失败）。
// 依赖：node >= 18（仅标准库）。

import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, '../../..');
const ENGINE = join(
  REPO,
  'neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_engine.js'
);
const FIXTURE = join(
  REPO,
  'neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/fixtures/web_parity.json'
);
// 生成页模板：引擎再对账，页面自己把外部值拼进 innerHTML 照样能 XSS ⇒ 模板也要有判据。
const TEMPLATE = join(
  REPO,
  'neotrix-core/src/l5_cognition/nt_mind/nt_game/nt_generator/nt_web_template.html'
);

const require = createRequire(import.meta.url);

function loadEngine() {
  const source = readFileSync(ENGINE, 'utf8');
  const mod = { exports: {} };
  const sandbox = { module: mod, exports: mod.exports, console };
  vm.createContext(sandbox);
  vm.runInContext(source, sandbox, { filename: ENGINE });
  const api = mod.exports;
  if (!api || typeof api.createGame !== 'function') {
    throw new Error(`引擎未导出 createGame：${ENGINE}`);
  }
  return api;
}

function replay(engine, testCase) {
  const game = engine.createGame(testCase.spec, testCase.seed);
  const prints = [game.fingerprint()];
  for (const action of testCase.actions) {
    game.apply({ kind: action.kind, params: action.params });
    prints.push(game.fingerprint());
  }
  return prints;
}

function check(engine, fixture) {
  const failures = [];
  if (String(engine.version) !== String(fixture.engine_version)) {
    failures.push(
      `引擎版本漂移：JS ${engine.version} != 夹具 ${fixture.engine_version}` +
        '（格式即协议，改指纹格式必须同步递增 ENGINE_VERSION 并重生成夹具）'
    );
    return failures;
  }
  for (const testCase of fixture.cases) {
    let actual;
    try {
      actual = replay(engine, testCase);
    } catch (err) {
      failures.push(`${testCase.name}: JS 运行期异常 ${err && err.message}`);
      continue;
    }
    const expected = testCase.fingerprints;
    if (actual.length !== expected.length) {
      failures.push(
        `${testCase.name}: 指纹数量 ${actual.length} != ${expected.length}`
      );
      continue;
    }
    for (let i = 0; i < expected.length; i += 1) {
      if (actual[i] !== expected[i]) {
        failures.push(
          `${testCase.name}: 第 ${i} 步漂移\n  Rust: ${expected[i]}\n  JS  : ${actual[i]}`
        );
        break; // 一处不一致即定位到首因，后续差异是连带。
      }
    }
  }
  return failures;
}

// 变异：把 JS 源码里某个**规则**判据改坏，重跑同一夹具，必须判红。
// 模板判据：显示层只允许文本通道（textContent / createTextNode），不得出现 HTML 字符串 sink。
// 为什么单独判：`nt_web_engine.js` 与 Rust 的**规则**对账再严，也管不到页面把值怎么放进 DOM ——
// 2026-10-30 实测：同仓 nt_io_web/frontend.html 就是「规则没错、显示层拼 HTML」出的真实 XSS。
const HTML_SINK_RE = /\b(innerHTML|outerHTML|insertAdjacentHTML)\b|document\.write\s*\(/;

// 注释感知：裸 grep 会把注释里的 sink 名字当命中（本仓纪律「裸 grep 命中不构成证据」；
// 本判据首版就在自己写的说明注释上误报过一次）⇒ 先按引号状态剥掉 // 与 /* */，再判代码。
function stripComments(source) {
  let out = '';
  let quote = null;
  for (let i = 0; i < source.length; i += 1) {
    const c = source[i];
    const next = source[i + 1];
    if (quote) {
      out += c;
      if (c === '\\') { out += next || ''; i += 1; continue; }
      if (c === quote) quote = null;
      continue;
    }
    if (c === '"' || c === "'" || c === '`') { quote = c; out += c; continue; }
    if (c === '/' && next === '/') {
      while (i < source.length && source[i] !== '\n') i += 1;
      out += '\n';
      continue;
    }
    if (c === '/' && next === '*') {
      i += 2;
      while (i < source.length && !(source[i] === '*' && source[i + 1] === '/')) {
        out += source[i] === '\n' ? '\n' : ' ';
        i += 1;
      }
      i += 1;
      continue;
    }
    out += c;
  }
  return out;
}

function checkTemplateSinks(source) {
  const violations = [];
  stripComments(source).split('\n').forEach((line, idx) => {
    if (HTML_SINK_RE.test(line)) {
      violations.push(`nt_web_template.html:${idx + 1} 出现 HTML 字符串 sink：${line.trim().slice(0, 80)}`);
    }
  });
  return violations;
}

const MUTATIONS = [
  {
    name: '占据内核不再判连线',
    from: 'if (count >= length) { return true; }',
    to: 'if (count >= length + 1) { return true; }',
  },
  {
    name: '滑动合并得分多记一分',
    from: 'var gained = slideApply(core, w, h, action.params.dir);\n      core.score += gained;',
    to: 'var gained = slideApply(core, w, h, action.params.dir);\n      core.score += gained + 1;',
  },
  {
    name: '抽取内核记分改成固定值',
    from: 'core.scores[player] += value;',
    to: 'core.scores[player] += 1;',
  },
];

function loadMutated(mutation) {
  const source = readFileSync(ENGINE, 'utf8');
  if (!source.includes(mutation.from)) {
    throw new Error(`变异锚点不存在（引擎被改过？）：${mutation.name}`);
  }
  const patched = source.replace(mutation.from, mutation.to);
  const mod = { exports: {} };
  const sandbox = { module: mod, exports: mod.exports, console };
  vm.createContext(sandbox);
  vm.runInContext(patched, sandbox, { filename: `${ENGINE}#mutated` });
  return mod.exports;
}

function selftest(fixture) {
  const engine = loadEngine();
  const clean = check(engine, fixture);
  if (clean.length !== 0) {
    console.error('[selftest] 干净引擎就已判红，自证不成立：');
    for (const line of clean) console.error(`  ${line}`);
    return 1;
  }
  console.log('[selftest] 干净引擎：全绿（夹具可被满足）');
  let failures = 0;
  for (const mutation of MUTATIONS) {
    let mutated;
    try {
      mutated = loadMutated(mutation);
    } catch (err) {
      console.error(`[selftest] ${mutation.name}: ${err.message}`);
      failures += 1;
      continue;
    }
    const drift = check(mutated, fixture);
    if (drift.length === 0) {
      console.error(`[selftest] ${mutation.name}: 改坏了却仍判绿 ⇒ 本门结构上无法失败`);
      failures += 1;
    } else {
      console.log(`[selftest] ${mutation.name}: 判红（${drift.length} 处）`);
    }
  }
  // 模板 sink 判据自证：干净模板必须绿；内存里塞回一个 innerHTML 必须红（不写盘，无探针残留）
  const cleanTpl = readFileSync(TEMPLATE, 'utf8');
  const cleanTplHits = checkTemplateSinks(cleanTpl);
  if (cleanTplHits.length !== 0) {
    console.error('[selftest] 干净模板就判红：');
    for (const line of cleanTplHits) console.error(`  ${line}`);
    failures += 1;
  } else {
    console.log('[selftest] 干净模板：无 HTML sink（判据可被满足）');
  }
  const deadTpl = cleanTpl.replace(
    'el.scores.appendChild(span);',
    "span.innerHTML = '<strong>' + score + '</strong>';\n      el.scores.appendChild(span);"
  );
  if (deadTpl === cleanTpl) {
    console.error('[selftest] 模板变异锚点不存在（模板被改过？）⇒ 自证作废');
    failures += 1;
  } else if (checkTemplateSinks(deadTpl).length === 0) {
    console.error('[selftest] 模板塞回 innerHTML 却仍判绿 ⇒ 判据结构上无法失败');
    failures += 1;
  } else {
    console.log('[selftest] 模板塞回 innerHTML：判红（判据有效）');
  }
  if (failures !== 0) return 1;
  console.log(`[selftest] ${MUTATIONS.length} 个变异 + 模板 sink 判据全部判红 ⇒ 门有效`);
  return 0;
}

function main() {
  let fixture;
  try {
    fixture = JSON.parse(readFileSync(FIXTURE, 'utf8'));
  } catch (err) {
    console.error(`夹具不可读 ${FIXTURE}：${err.message}`);
    console.error(
      '生成方式：cargo test -p neotrix --lib emit_web_parity_fixture -- --ignored --nocapture'
    );
    return 2;
  }
  if (!Array.isArray(fixture.cases) || fixture.cases.length === 0) {
    console.error('夹具没有用例');
    return 2;
  }
  if (process.argv.includes('--selftest')) {
    return selftest(fixture);
  }
  let engine;
  try {
    engine = loadEngine();
  } catch (err) {
    console.error(`引擎不可加载 ${ENGINE}：${err.message}`);
    return 2;
  }
  const failures = check(engine, fixture);
  try {
    failures.push(...checkTemplateSinks(readFileSync(TEMPLATE, 'utf8')));
  } catch (err) {
    console.error(`模板不可读 ${TEMPLATE}：${err.message}`);
    return 2;
  }
  if (failures.length === 0) {
    console.log(
      `[web-parity] PASS：${fixture.cases.length} 个用例、` +
        `${fixture.cases.reduce((n, c) => n + c.fingerprints.length, 0)} 个状态与 Rust 逐字节一致`
    );
    return 0;
  }
  console.error(`[web-parity] FAIL：${failures.length} 个用例漂移`);
  for (const line of failures) console.error(`  ${line}`);
  return 1;
}

process.exit(main());
