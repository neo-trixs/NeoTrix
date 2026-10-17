---
name: crates
description: Rust 包管理技能入口
---

# Crates

## Purpose
Rust 包管理：核心类型、系统控制、语言编译器

## Trigger Words
- crates
- rust packages
- neotrix-types
- neotrix-sysctl
- nt-lang
- Rust 包
- 类型系统

## Available Crates

| Crate | Purpose | Files |
|-------|---------|-------|
| [neotrix-types](neotrix-types/) | 核心类型和结构 | 137 files |
| [neotrix-sysctl](neotrix-sysctl/) | 系统指标 FFI | 1 file |
| [nt-lang](nt-lang/) | NeoTrix 语言编译器 | 5 files |

## Location
`crates/` directory

## Usage
这些 crate 是 NeoTrix 的核心依赖，被 `neotrix-core` 和 `src-tauri` 引用。
