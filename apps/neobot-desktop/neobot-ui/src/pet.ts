// ══ 桌宠窗（2026-10-10，对标 DSH pet.html：透明 sprite + 拖拽 + 状态订阅）══
// 后端 pet.rs 建窗即载本页（`pet.html`），初始隐藏；set_pet_enabled(true) 后 show。
//  ⛔ 本页只渲染 + 上报拖拽位移；开关/选宠/大小在设置里（与 DSH pet 设置页同职责切分）。

import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ntInvoke } from "./invoke";

interface PetStatus {
  enabled: boolean;
  visible: boolean;
  active_pet: string;
  pet_size?: number | null;
}
interface PetAsset {
  id: string;
  spritesheet: string;
  columns: number;
  rows: number;
}

const sprite = document.querySelector<HTMLElement>("#sprite");
const fallback = document.querySelector<HTMLElement>("#fallback");

function showFallback(): void {
  sprite?.classList.add("hidden");
  fallback?.classList.remove("hidden");
}

async function renderPet(status: PetStatus): Promise<void> {
  if (!status.enabled || !status.active_pet) { showFallback(); return; }
  try {
    const a = await ntInvoke<PetAsset>("get_pet_asset", { id: status.active_pet });
    if (!a?.spritesheet || !sprite) { showFallback(); return; }
    // 精灵表首行动画：background-size 按列数拉伸 + steps 单步进。
    // ⛔ 只播首行（待机）；多行动画（走/跳）等后端行为态，⛔ 不猜行号。
    const cols = Math.max(1, a.columns || 1);
    sprite.style.backgroundImage = `url("${convertFileSrc(a.spritesheet)}")`;
    sprite.style.backgroundSize = `${cols * 100}% 100%`;
    sprite.style.animation = `pet-step 1s steps(${cols}) infinite`;
    if (!document.querySelector("#pet-anim")) {
      const st = document.createElement("style");
      st.id = "pet-anim";
      st.textContent = `@keyframes pet-step { from { background-position-x: 0; } to { background-position-x: 100%; } }`;
      document.head.appendChild(st);
    }
    sprite.classList.remove("hidden");
    fallback?.classList.add("hidden");
  } catch {
    showFallback();
  }
}

// 拖拽移动（整窗无边框，拖 sprite 即拖窗；位移量调 move_pet_window，后端落盘 pet_x/y）。
(function drag() {
  const root = document.querySelector<HTMLElement>("#pet");
  if (!root) return;
  let sx = 0, sy = 0, down = false;
  root.addEventListener("mousedown", (e) => { down = true; sx = e.screenX; sy = e.screenY; });
  window.addEventListener("mousemove", (e) => {
    if (!down) return;
    const dx = Math.round(e.screenX - sx), dy = Math.round(e.screenY - sy);
    if (dx === 0 && dy === 0) return;
    sx = e.screenX; sy = e.screenY;
    // ⛔ 形参是 camel（Rust `delta_x` 经 Tauri 实为 deltaX；门 ② 抓获过 snake 版必失败）。
    void ntInvoke("move_pet_window", { deltaX: dx, deltaY: dy }).catch(() => {});
  });
  window.addEventListener("mouseup", () => { down = false; });
})();

// 启动：读状态渲染 + 订阅变更（后端改动推 pet://status）。
void (async () => {
  try {
    const st = await ntInvoke<PetStatus>("get_pet_status");
    await renderPet(st);
  } catch { showFallback(); }
})();
void listen<PetStatus>("pet://status", (e) => { void renderPet(e.payload); });
