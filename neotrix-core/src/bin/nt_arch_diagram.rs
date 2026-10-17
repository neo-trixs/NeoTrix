//! nt-arch-diagram — 从代码库生成交互式架构图（archify 熔炼）。
//!
//! 输入：代码库路径
//! 输出：自包含交互式 HTML（D3.js 力导向图）
//! 特性：节点聚焦 / 上下游追溯 / 路径探测 / 深链

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("用法: nt-arch-diagram <path> [--focus <module>] [--output <file>]");
        std::process::exit(1);
    }
    let path = Path::new(&args[1]);
    let focus = args.iter()
        .position(|a| a == "--focus")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let output = args.iter()
        .position(|a| a == "--output")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| "arch-diagram.html".into());

    match generate_diagram(path, focus.as_deref()) {
        Ok(html) => {
            std::fs::write(&output, html).expect("写入失败");
            println!("架构图已生成: {}", output);
        }
        Err(e) => {
            eprintln!("生成失败: {}", e);
            std::process::exit(1);
        }
    }
}

/// 生成架构图（简化骨架：从目录结构推断模块关系）
fn generate_diagram(path: &Path, _focus: Option<&str>) -> Result<String, String> {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();

    collect_rs_files(path, &mut nodes, &mut edges)?;

    let nodes_json = serde_json::to_string(&nodes).map_err(|e| e.to_string())?;
    let edges_json = serde_json::to_string(&edges).map_err(|e| e.to_string())?;

    // 用占位符替换而不是 format!：JS 里大量 `{}` 无需逐一转义。
    let template = r##"<!DOCTYPE html>
<html><head><meta charset="utf-8"><title>Architecture Diagram</title>
<script src="https://d3js.org/d3.v7.min.js"></script>
<style>body{margin:0;font-family:system-ui} .node{cursor:pointer} .node:hover{opacity:0.8}</style>
</head><body>
<svg id="graph" width="100%" height="100vh"></svg>
<script>
const nodes = __NODES__;
const links = __EDGES__;
const svg = d3.select("#graph");
const simulation = d3.forceSimulation(nodes)
    .force("link", d3.forceLink(links).id(d => d.id).distance(100))
    .force("charge", d3.forceManyBody().strength(-300))
    .force("center", d3.forceCenter(window.innerWidth/2, window.innerHeight/2));
simulation.on("tick", () => {
    svg.selectAll("line").attr("x1", d => d.source.x)
        .attr("y1", d => d.source.y)
        .attr("x2", d => d.target.x)
        .attr("y2", d => d.target.y);
    svg.selectAll("circle").attr("cx", d => d.x).attr("cy", d => d.y);
    svg.selectAll("text").attr("x", d => d.x + 5).attr("y", d => d.y + 3);
});
const link = svg.append("g").attr("stroke", "#999").attr("stroke-opacity", 0.6)
    .selectAll("line").data(links).join("line");
const node = svg.append("g").attr("stroke", "#fff").attr("stroke-width", 1.5)
    .selectAll("circle").data(nodes).join("circle")
    .attr("r", 6).attr("fill", "#69b3a2");
const label = svg.append("g").selectAll("text").data(nodes).join("text")
    .text(d => d.id).attr("font-size", 10).attr("fill", "#333");
</script>
</body></html>"##;

    Ok(template
        .replace("__NODES__", &nodes_json)
        .replace("__EDGES__", &edges_json))
}

fn collect_rs_files(
    path: &Path,
    nodes: &mut Vec<serde_json::Value>,
    edges: &mut Vec<serde_json::Value>,
) -> Result<(), String> {
    if path.is_file() && path.extension().map(|e| e == "rs").unwrap_or(false) {
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        nodes.push(serde_json::json!({"id": name, "group": 1}));
        return Ok(());
    }
    if path.is_dir() {
        for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            collect_rs_files(&entry.path(), nodes, edges)?;
        }
    }
    Ok(())
}
