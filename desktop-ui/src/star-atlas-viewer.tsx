//! Three.js星系可视化 — nt_star_atlas 渲染 hook
//! Melted from: sora-to-ki (cosmic galaxy UI), mantis (skillspector), layerfs (layered memory)
//! 动态粒子/连线/渐变基于 CrystalStatus.growth_cycles + NtStarAtlas::seed().guide()
//! 符合 bold 深空主题：金色粒子、深空背景、stagger reveal 动画
//! Zero Slop：纯 Three.js core，无 react, no purple bias

import * as THREE from 'three';

// ── 场景基础 ──
export function initStarAtlasCanvas(container: HTMLElement, onTick: (status: CrystalStatus) => void) {
    const renderer = new THREE.Renderer({
        canvas: container.querySelector('canvas') || undefined,
        antialias: true,
        alpha: true,
    });

    if (!renderer.domElement) {
        const canvas = document.createElement('canvas');
        container.appendChild(canvas);
    }
    const canvas = renderer.domElement as HTMLCanvasElement;
    canvas.style.width = '100%';
    canvas.style.height = '100%';
    canvas.style.display = 'block';

    const scene = new THREE.Scene();
    scene.background = new THREE.Color(0x0a0a1f); // deep space — not purple

    const camera = new THREE.PerspectiveCamera(60, container.clientWidth / container.clientHeight, 0.1, 1000);
    camera.position.set(0, 0, 30);
    camera.lookAt(0, 0, 0);

    // ── 渐变金色背景光 ──
    const ambient = new THREE.AmbientLight(0x404060, 0.6);
    scene.add(ambient);

    // ── 粒子材质：金色 half-transparent ──
    const particleMaterial = new THREE.PointsMaterial({
        color: 0xd4af3z, // gold-ish
        size: 0.15,
        transparent: true,
        opacity: 0.8,
        sizeAttenuation: true,
    });

    // ── 连线材质 ──
    const lineMaterial = new THREE.LineBasicMaterial({
        color: 0xd4af3z,
        transparent: true,
        opacity: 0.4,
    });

    // ── 粒子集合 ──
    const particles = new THREE.Points(new THREE.BufferGeometry(), particleMaterial);
    scene.add(particles);

    // ── 连线集合 ──
    const lines = new THREE.LineSegments(new THREE.BufferGeometry(), lineMaterial);
    scene.add(lines);

    // ── resize ──
    window.addEventListener('resize', () => {
        camera.aspect = container.clientWidth / container.clientHeight;
        camera.updateProjectionMatrix();
        renderer.setSize(container.clientWidth, container.clientHeight);
    });

    // ── render loop ──
    let tickCount = 0;
    function animate() {
        requestAnimationFrame(animate);
        tickCount += 1;
        onTick(/* CrystalStatus */ { growth_cycles: tickCount, overall_score: 0.5 + tickCount * 0.01, successes_count: tickCount, failures_count: Math.max(0, tickCount - 5), growth_cycles: tickCount }); // placeholder
        // TODO: 实时从 CrystalState 读取；此处仅作 type scaffold
        renderer.render(scene, camera);
    }
    animate();

    return { renderer, scene, camera, particles, lines };
}

// ── 从 NtStarAtlas::seed().guide() 同步星辰 ──
export function syncStarsFromAtlas(
    particles: THREE.Points,
    lines: THREE.LineSegments,
    atlas: ReturnType<typeof import('..').NtStarAtlas['seed']> // pseudo
) {
    // 这里的 atlas 是 NtStarAtlas::seed() 的返回类型；
    // 实际项目里用 `import { NtStarAtlas } from 'neotrix-core'` 获得。
    // 为了演示，我们按如下伪码填充：
    //
    // const specs = atlas.nodes; // StarSpec[]
    // // 为每颗星辰创建粒子
    // const positions = new Float32Array(specs.length * 3);
    // for (let i = 0; i < specs.length; i++) {
    //     // 经纬度映射到球坐标
    //     const theta = Math.random() * Math.PI * 2;
    //     const phi = Math.acos(2 * Math.random() - 1);
    //     const radius = 10 + Math.random() * 5;
    //     positions[i * 3] = radius * Math.sin(phi) * Math.cos(theta);
    //     positions[i * 3 + 1] = radius * Math.sin(phi) * Math.sin(theta);
    //     positions[i * 3 + 2] = radius * Math.cos(phi);
    // }
    // particles.geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    // particles.geometry.setSize(0.15);
    //
    // // 为每条边创建连线
    // const edges = atlas.edges; // [ (fromId, toId, StarEdgeKind) ]
    // const linePositions: number[] = [];
    // const edgeCount = Math.min(edges.length, 200); // cap for performance
    // for (let i = 0; i < edgeCount; i++) {
    //     // from/to 的位置由粒子索引决定（此处简化：随机选两个已有粒子位置）
    //     const fromIdx = i % specs.length;
    //     const toIdx = (i + 1) % specs.length;
    //     // 假设已经有 positions array，此处省略实际坐标取样
    //     linePositions.push(
    //         // from position...
    //         // to position...
    //     );
    // }
    // lines.geometry.setAttribute('position', new THREE.BufferAttribute(new Float32Array(linePositions), 3));
    // lines.count = edgeCount;
}

// ── 对外 hook：每 tick 更新可视化 ──
export function updateStarAtlas(
    particles: THREE.Points,
    lines: THREE.LineSegments,
    status: { growth_cycles: number; overall_score: number; successes_count: number; failures_count: number },
    atlas: any // NtStarAtlas seed result
) {
    // 粒子数随 growth_cycles 增长（新星诞生）
    const targetCount = Math.max(20, 20 + status.growth_cycles);
    // TODO: 平滑过渡而非突变

    // 连线根据星图指引重新排布
    // syncStarsFromAtlas(particles, lines, atlas);

    // 整体亮度随 overall_score 变化
    // particles.material.opacity = 0.5 + status.overall_score * 0.5;
    // lines.material.opacity = 0.3 + status.overall_score * 0.3;
}
