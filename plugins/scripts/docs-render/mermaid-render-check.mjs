#!/usr/bin/env node
// NeoTrix 文档图离线渲染门 —— docs/ 下所有 ```mermaid 块经 pele 离线渲染（免浏览器、构建期只读）。
//
// 立门依据（2026-10-19 本机实锤，见 docs/architecture/absorption/ABSORPTION-PELE-EVAL-2026-10-19.md）：
//   MASTER-BLUEPRINT 2 处块因「方括号标签内含未引号圆括号」被 mermaid 本体三版（11.17/12.1/12.2）
//   一致拒绝 —— 26 块手工审图不可持续，故门禁化。
// 判据：ERR>0 ⇒ rc=1；blocks==0 ⇒ rc=1（拒绝真空通过，RUST-STANDARDS §17.11 家族）。
// 用法：
//   node mermaid-render-check.mjs [docsRoot]   # 默认 <repo>/docs；root 不存在 fail-closed
//   node mermaid-render-check.mjs --selftest   # 死/活/真空 三态合成夹具自证（先探针后门）
//
// 纪律：不引 setup-node（runner 自带 node，版本打进 CI 日志）；pele 精确钉版 + 锁文件入库。

import {
  existsSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { render } from 'pele';

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, '..', '..', '..');
const BLOCK_RE = /```mermaid\r?\n([\s\S]*?)```/g;

function walkMd(dir, out = []) {
  for (const e of readdirSync(dir)) {
    const p = join(dir, e);
    if (statSync(p).isDirectory()) walkMd(p, out);
    else if (e.endsWith('.md')) out.push(p);
  }
  return out;
}

function check(root) {
  const files = walkMd(root);
  const errs = [];
  let blocks = 0;
  for (const f of files) {
    const src = readFileSync(f, 'utf8');
    for (const [i, m] of [...src.matchAll(BLOCK_RE)].entries()) {
      blocks += 1;
      try {
        render(m[1]);
      } catch (e) {
        const msg = String((e && e.message) || e).split('\n')[0].slice(0, 80);
        errs.push(`${relative(root, f)}#${i + 1} :: ${msg}`);
      }
    }
  }
  return { files: files.length, blocks, errs };
}

// 统一判决：空集守卫 + 渲染错误，两态任一红即红（真判与 selftest 共用同一判据）
function verdict({ blocks, errs }) {
  if (blocks === 0) return { red: true, why: 'refusing to pass vacuously (0 mermaid blocks)' };
  if (errs.length > 0) return { red: true, why: `${errs.length} block(s) failed to render` };
  return { red: false, why: 'ok' };
}

if (process.argv.includes('--selftest')) {
  const dir = mkdtempSync(join(tmpdir(), 'nt-docs-render-selftest-'));
  const state = {};
  try {
    writeFileSync(join(dir, 'good.md'), '# t\n\n```mermaid\ngraph LR\nA[Hello] --> B[Done]\n```\n');
    state.live = !verdict(check(dir)).red; // 活态：合法块 ⇒ 绿
    writeFileSync(join(dir, 'bad.md'), '# t\n\n```mermaid\ngraph LR\nA[Hello (World)] --> B[Done]\n```\n');
    state.dead = verdict(check(dir)).red; // 死态：未引号圆括号 ⇒ 必红
    rmSync(join(dir, 'good.md'));
    rmSync(join(dir, 'bad.md'));
    state.vacuous = verdict(check(dir)).red; // 真空态：0 块 ⇒ 必红（守卫）
    const pass = state.live && state.dead && state.vacuous;
    console.log(
      `selftest: live=${state.live} dead=${state.dead} vacuous-guard=${state.vacuous} => ${pass ? 'OK' : 'FAIL'}`,
    );
    process.exit(pass ? 0 : 1);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const root = resolve(process.argv[2] || join(REPO, 'docs'));
if (!existsSync(root)) {
  console.log(`docs-render: root not found: ${root} => FAIL (fail-closed)`);
  process.exit(1);
}
const { files, blocks, errs } = check(root);
console.log(`docs-render: files=${files} blocks=${blocks} OK=${blocks - errs.length} ERR=${errs.length}`);
for (const e of errs) console.log('ERR', e);
const v = verdict({ blocks, errs });
console.log(`docs-render: ${v.red ? 'FAIL' : 'PASS'} (${v.why})`);
process.exit(v.red ? 1 : 0);
