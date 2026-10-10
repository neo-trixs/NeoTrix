import { defineConfig } from "vite";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));

/**
 * `neobot/` 在**仓库根**，不在 `frontend/` 里。
 *
 * Vite 默认只服务 root 之下的文件，直接 import 会被 `fs.allow` 挡掉 ——
 * 不配这条的话，新架构目录就是一堆永远加载不到的死文件（而且报错发生在
 * 运行时，tsc 那关根本拦不住，因为它按 `include` 只查 `src`）。
 */
// ⭐ 2026-10-09 核实：`neobot-ui/` 与原项目的 `frontend/` **同深度**
//   （都在 `apps/neobot-desktop/` 下）⇒ 别名保持上三级不变。
//   ⛔ 我曾误改成上两级，构建立刻 ENOENT —— 别名错只在构建时暴露。
const neobotRoot = resolve(root, "..", "..", "..", "neobot");

export default defineConfig({
  clearScreen: false,
  server: {
    port: 1422,
    strictPort: true,
    fs: { allow: [root, neobotRoot] },
  },
  resolve: {
    alias: { "@neobot": neobotRoot },
  },
  build: {
    outDir: "dist",
    target: "es2021",
    rollupOptions: {
      input: {
        main: resolve(root, "index.html"),
        /* 2026-10-10 恢复 settings 入口：改回独立窗。 */
        settings: resolve(root, "settings.html"),
        pet: resolve(root, "pet.html"),
      },
    },
  },
});
