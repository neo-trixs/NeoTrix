#!/usr/bin/env python3
"""补齐 plugins/skills/index.json 的 55 条缺失三段式字段。

背景：check-skill-gate.sh --strict 要求 categories.*.skills 每条有
exclusions（何时不用）与 output_contract（交付物契约）。2026-10-24 实测
62 条中 55 条缺这两个字段。

做法：按 skill 名称/描述/分类给**领域相关**的排除项与契约，不用同一句模板。
"""
import json
import sys

PATH = "plugins/skills/index.json"

# (category, skill) -> (exclusions, output_contract)
SPEC = {
    # ── architecture-auditor ──────────────────────────────────────────
    ("architecture-auditor", "architecture-auditor"): (
        ["单文件小改动（直接改，不必起审计流程）",
         "纯事实门可判的项（层依赖/命名/契约 ⇒ 跑门而非审计）",
         "真窗 UI 回归（用 real-window-probe）"],
        "审计报告：findings[{file,line,severity,claim,evidence}] + 每条的可复跑判据 + verdict{pass|fail} + 未覆盖面清单（须显式列出）",
    ),
    ("architecture-auditor", "diagnose"): (
        ["已知单点 bug（用 systematic-debugging）",
         "需要真实流量才能判定的性能问题（用 perf 工具）",
         "纯代码风格（用 clippy/fmt）"],
        "诊断报告：问题清单[{现象,根因层级,证据 file:line,影响面}] + 每条的判定依据 + 建议处置优先级",
    ),
    ("architecture-auditor", "domain-modeling"): (
        ["纯 CRUD 表结构（无领域行为，直接建表）",
         "已有成熟领域模型且无需调整",
         "基础设施层（DB 驱动/HTTP 客户端）"],
        "领域模型：聚合根/实体/值对象清单 + 边界上下文划分 + 不变量列表（每条可写成断言）+ 术语表",
    ),
    ("architecture-auditor", "grill-me"): (
        ["需要正式书面报告的评审（用 rev-officer）",
         "纯事实门可判的项",
         "无代码可读的纯设计讨论"],
        "对话式审查记录：逐条挑战[{主张,反例/证据,结论 accept|reject|needs-evidence}] + 未解决项清单",
    ),
    ("architecture-auditor", "improve-architecture"): (
        ["缺陷尚未定位（先 diagnose）",
         "改动面跨他窗在途文件（按归属纪律暂缓）",
         "无判据可验证的重构（先补判据）"],
        "改进方案：目标态 + 分步迁移路径（每步可独立验证）+ 每步的回滚点 + 判据（改前/改后各一条命令）",
    ),
    ("architecture-auditor", "observability"): (
        ["纯离线批处理（无运行时观测需求）",
         "已有成熟 APM 接入且无需调整",
         "日志文案微调"],
        "可观测性方案：指标清单[{名称,类型,标签,判读阈值}] + 日志字段契约 + 告警规则（每条可复跑）+ 缺失面显式声明",
    ),
    ("architecture-auditor", "performance"): (
        ["未建立基线的优化（先测基线）",
         "功能未完成前的性能调优",
         "微优化（<5% 且无可测影响）"],
        "性能报告：基线值 + 优化后值 + 测量命令（可复跑）+ 瓶颈归因[{hotspot,证据,置信度}] + 未测量面声明",
    ),
    ("architecture-auditor", "tdd"): (
        ["探索性原型（先跑通再补测）",
         "纯配置/文档改动",
         "无法构造断言的场景（须显式说明为何不可测）"],
        "TDD 循环记录：红（失败断言+报错）+ 绿（实现+通过输出）+ 重构（等价性判据）+ 覆盖的边界清单",
    ),
    ("architecture-auditor", "testing"): (
        ["已有覆盖且无新增分支",
         "纯文档改动",
         "需要真实外部服务且无 mock 方案的场景（须显式声明）"],
        "测试策略：分层覆盖表[{层,测什么,不测什么,判据}] + 关键用例清单 + 已知盲区（须显式列出）",
    ),
    ("architecture-auditor", "zoom-out"): (
        ["需要逐行审查（用 code-review-dual-axis）",
         "单模块内部结构（用 diagnose）",
         "需要真实运行数据才能判断的项"],
        "系统总览：分层图 + 跨层依赖边清单 + 关键数据流 + 单点风险列表（每条附 file:line）",
    ),
    # ── config ────────────────────────────────────────────────────────
    ("config", "config"): (
        ["需要改代码才能实现的配置项",
         "环境相关的一次性设置（写进 .env 而非本 skill）",
         "他窗正在改的配置文件"],
        "配置清单：{文件路径, 用途, 关键字段, 默认值, 变更影响面} + 变更前备份路径",
    ),
    ("config", "cliff"): (
        ["无 git 历史的新仓",
         "手工维护的 CHANGELOG（会与自动生成冲突）"],
        "cliff.toml 配置 + 生成命令 + 样例输出片段（验证格式正确）",
    ),
    ("config", "deny"): (
        ["非 Rust 项目的依赖审计（用对应生态工具）",
         "仅需漏洞扫描不需许可检查（用 cargo-audit）"],
        "deny.toml 配置 + `cargo deny check` 输出 + 每条豁免的理由与复审条件",
    ),
    ("config", "env"): (
        ["含真实密钥的值（⛔ 只写占位符）",
         "已由平台注入的环境变量"],
        ".env.example 模板 + 每个变量的用途注释 + 必填/可选标注",
    ),
    ("config", "gitleaks"): (
        ["非 git 仓库",
         "已用其他 secret 扫描器且覆盖等价"],
        "gitleaks.toml 配置 + 扫描命令 + 允许列表（每条附理由）",
    ),
    ("config", "package"): (
        ["非 Node.js 项目",
         "已用 pnpm/yarn 且 lockfile 策略不同"],
        "package.json 关键字段说明 + 依赖分组理由 + lockfile 策略",
    ),
    # ── crates ────────────────────────────────────────────────────────
    ("crates", "crates"): (
        ["单个 crate 的内部实现（读该 crate 的 README）",
         "依赖版本升级（用 cargo update 流程）"],
        "crate 清单：{名称, 层归属, 职责, 依赖方向, 消费者数} + 层违规项（如有）",
    ),
    ("crates", "neotrix-sysctl"): (
        ["跨平台抽象层（用 nt_core_platform）",
         "纯业务逻辑（不放 sysctl）"],
        "API 清单：{函数签名, 平台差异, 失败模式} + 平台门控说明",
    ),
    ("crates", "neotrix-types"): (
        ["仅在单 crate 内使用的类型（就近定义）",
         "含业务逻辑的类型（用 newtype 包一层）"],
        "类型清单：{名称, 语义, 不变量, 序列化契约} + 跨 crate 消费者列表",
    ),
    ("crates", "nt-lang"): (
        ["通用编程语言实现（本仓只做 NT 专用）",
         "语法糖扩展（先证明有消费者）"],
        "语言定义：词法/语法/语义规则 + 与 Rust 的边界 + 可执行的解析样例",
    ),
    # ── design ────────────────────────────────────────────────────────
    ("design", "design-core"): (
        ["后端/CLI 界面（无视觉设计需求）",
         "已有成熟设计系统且无需扩展",
         "纯原型验证（用 design-identity 的原型流程）"],
        "组件实现：组件清单[{名称,props,状态,可访问性}] + token 引用（非硬编码值）+ 视觉回归截图",
    ),
    ("design", "design-audit"): (
        ["实现前的设计（用 design-identity）",
         "纯功能正确性（用 testing）",
         "无 UI 的服务端代码"],
        "审计报告：10 维评分表 + 每维证据（截图/代码位置）+ 反模式清单 + 修复优先级",
    ),
    ("design", "design-identity"): (
        ["已有锁定 VI 的项目（直接消费 token）",
         "单页一次性页面（用 design-core）"],
        "VI 定义：色板/字体/间距/圆角 token + Guard Rules + 原型验证截图 + 蒸馏出的设计语言条目",
    ),
    # ── dev-tools ─────────────────────────────────────────────────────
    ("dev-tools", "dev-tools"): (
        ["生产环境操作（本 skill 只做开发工具）",
         "需要专用硬件的场景"],
        "工具清单：{名称, 用途, 何时别用} + 每条的调用示例",
    ),
    ("dev-tools", "build-desktop"): (
        ["Web-only 构建（用前端构建流程）",
         "CI 上的构建（用 workflow 而非本地命令）"],
        "构建产物路径 + 构建命令 + 平台差异说明 + 签名/公证状态",
    ),
    ("dev-tools", "daemon-monitor"): (
        ["一次性脚本（无需常驻）",
         "已有 systemd/launchd 原生监控"],
        "监控项清单 + 采样命令 + 异常判定阈值 + 日志位置",
    ),
    ("dev-tools", "git-hook"): (
        ["CI 侧检查（hook 只做本地前置）",
         "需要绕过 hook 的紧急提交（用 --no-verify 并留痕）"],
        "hook 清单：{触发点, 检查内容, 失败行为, 绕过方式} + 安装命令",
    ),
    ("dev-tools", "launchd-service"): (
        ["Linux/Windows 服务（用对应平台的 init 系统）",
         "前台常驻进程（用终端或 supervisor）"],
        "plist 内容 + 安装/卸载命令 + 日志路径 + 自启动验证方法",
    ),
    ("dev-tools", "pre-build-check"): (
        ["已确认环境的快速迭代（可跳过）",
         "CI 已覆盖的检查项（不重复跑）"],
        "检查项清单[{项, 命令, 期望, 失败处置}] + 全部通过的输出摘要",
    ),
    ("dev-tools", "project-map"): (
        ["单个文件的定位（用 grep/nt_locate）",
         "需要语义搜索的场景（用 codebase-exploration）"],
        "项目结构图 + 模块清单 + 关键入口点 + 生成命令（可复跑）",
    ),
    # ── docs ──────────────────────────────────────────────────────────
    ("docs", "docs"): (
        ["代码内注释（就地写）",
         "临时笔记（用 notes 而非正式文档）"],
        "文档清单：{路径, 读者, 维护责任, 更新触发条件} + 死链检查结果",
    ),
    ("docs", "adr"): (
        ["可逆的小决策（直接改代码并留注释）",
         "已有 ADR 覆盖的决策（引用而非重写）"],
        "ADR：{编号, 标题, 状态, 背景, 决策, 后果, 替代方案, 复审触发器}",
    ),
    ("docs", "agent-instructions"): (
        ["项目专属规则（写进该项目的 AGENTS.md）",
         "一次性任务指令（直接对话）"],
        "指令文档：路由表 + 每条规则的判据与指针 + 超帽检查（always_on ≤ cap）",
    ),
    ("docs", "architecture"): (
        ["实现细节（写在代码注释或 ADR）",
         "已被取代的架构描述（标 retired）"],
        "架构文档：分层图 + 关键决策链接 + 现状与图纸的差异清单 + 最后核实日期",
    ),
    ("docs", "changelog"): (
        ["无发布计划的内部重构",
         "git log 已能完整表达的改动"],
        "变更记录：{版本, 日期, 类型(新增/修复/破坏), 影响面, 迁移指引}",
    ),
    ("docs", "contribution"): (
        ["个人项目（无需外部贡献流程）",
         "已有 CONTRIBUTING.md 且无需调整"],
        "贡献指南：环境搭建 + 提交规范 + 审查流程 + 测试要求 + 联系方式",
    ),
    ("docs", "design"): (
        ["设计 token 定义（用 design-language）",
         "组件 API 文档（用代码注释）"],
        "设计文档：目标 + 方案对比 + 取舍理由 + 验收判据",
    ),
    ("docs", "development-rules"): (
        ["项目专属规则（写进该项目的 AGENTS.md）",
         "工具用法说明（写在工具自己的 --help）"],
        "规则清单：{编号, 规则, 判据, 违反后果} + 每条的可复跑检查命令",
    ),
    ("docs", "domain-language"): (
        ["通用编程术语（用官方文档）",
         "一次性讨论的临时术语"],
        "术语表：{术语, 定义, 反例, 代码中的对应符号} + 歧义词消歧说明",
    ),
    ("docs", "guides"): (
        ["API 参考（用 rustdoc/OpenAPI）",
         "一次性操作（写在 PR 描述）"],
        "指南：目标读者 + 前置条件 + 分步操作（每步可验证）+ 常见错误",
    ),
    ("docs", "license-exceptions"): (
        ["标准开源许可（用 LICENSE 文件）",
         "依赖许可审计（用 cargo-deny）"],
        "例外清单：{模块, 许可, 理由, 复审日期, 法务确认状态}",
    ),
    ("docs", "project-overview"): (
        ["详细架构（用 architecture）",
         "安装步骤（用 guides）"],
        "概述：一句话定位 + 核心能力清单 + 快速开始 + 关键路径指引",
    ),
    ("docs", "security"): (
        ["代码级漏洞修复（用对应修复 skill）",
         "依赖漏洞扫描（用 cargo-audit）"],
        "安全策略：威胁模型 + 报告渠道 + 响应时限 + 已知风险清单（含处置状态）",
    ),
    ("docs", "todo"): (
        ["一次性任务（直接做）",
         "长期路线图（用 roadmap 文档）"],
        "任务清单：{id, 标题, 状态, 优先级, 证据/判据, 退场条件} + molt 校验结果",
    ),
    # ── productivity ──────────────────────────────────────────────────
    ("productivity", "caveman"): (
        ["需要精确表达的契约/API 文档",
         "面向外部用户的正式文案"],
        "极简表达：结论先行 + 每条一句话 + 删掉的冗余清单（可选）",
    ),
    # ── root ──────────────────────────────────────────────────────────
    ("root", "code-expert"): (
        ["架构级改造（用 improve-architecture）",
         "需要真窗验证的 UI 改动"],
        "代码交付：改动清单[{file, 变更, 理由}] + 验证命令与输出 + 未覆盖面声明",
    ),
    ("root", "external-absorption"): (
        ["无许可的外部代码（⛔ 不吸收）",
         "已有等价实现的重复吸收（先查仓内）"],
        "吸收记录：{源 URL, 许可, 吸收内容, 我方落点 file:line, 同会话接线证据} + 未吸收部分及理由",
    ),
    ("root", "law-expert"): (
        ["需要正式法律意见的场景（须执业律师）",
         "非法律领域的合规问题（用对应领域 skill）"],
        "法律分析：适用法条 + 事实对应 + 风险等级 + 建议动作 + ⛔ 免责声明（非法律意见）",
    ),
    ("root", "mcp-gateway"): (
        ["单个 MCP server 的本地调试（直接跑该 server）",
         "无需聚合的场景"],
        "网关配置：{server 清单, 传输方式, 工具命名空间, 鉴权} + 连通性验证输出",
    ),
    ("root", "self-health"): (
        ["需要外部服务的健康检查（用该服务的探活）",
         "单点故障排查（用 systematic-debugging）"],
        "健康报告：{维度, 指标, 实测值, 阈值, 状态} + 异常项处置建议",
    ),
    ("root", "self-iteration-agent"): (
        ["一次性小改动（直接做）",
         "需要用户裁决的方向性决策"],
        "迭代记录：{轮次, 目标, 动作, 判据, 结果, 下轮输入} + 退场条目",
    ),
    ("root", "design-patrol"): (
        ["实现前的设计评审（用 design-audit）",
         "单文件风格问题（用 clippy/fmt）"],
        "巡检报告：6 规则各自的命中清单[{规则, file:line, 证据}] + 修复优先级 + 未覆盖面",
    ),
    # ── shield ────────────────────────────────────────────────────────
    ("shield", "scope-guard"): (
        ["非授权目标的测试（⛔ 硬停）",
         "生产环境的未经批准操作",
         "纯代码审查（不涉及执行）"],
        "scope 检查结果：{目标, 授权依据, CIDR/RoE 匹配, 判定 allow|deny} + 拒绝理由（如 deny）",
    ),
    ("shield", "bola-check"): (
        ["非授权目标的测试（⛔ 硬停）",
         "无对象级授权的系统（先建授权模型）"],
        "验证清单：{端点, 对象引用方式, 越权尝试, 期望响应, 实测响应, 结论} + 未测端点声明",
    ),
    ("shield", "injection-guard"): (
        ["纯内部可信输入（无外部内容）",
         "非 LLM 系统的注入（用传统 WAF）"],
        "防线清单：{面(外部内容/工具调用/高危动作), 现有防线, 测试载荷, 实测结果} + 缺口与处置",
    ),
}


def main() -> int:
    with open(PATH, encoding="utf-8") as f:
        data = json.load(f)

    missing_spec = []
    filled = 0
    for cat_name, cat in data.get("categories", {}).items():
        for skill_name, s in cat.get("skills", {}).items():
            if s.get("exclusions") and s.get("output_contract"):
                continue
            key = (cat_name, skill_name)
            if key not in SPEC:
                missing_spec.append(f"{cat_name}/{skill_name}")
                continue
            excl, contract = SPEC[key]
            s["exclusions"] = excl
            s["output_contract"] = contract
            filled += 1

    if missing_spec:
        print(f"ERROR: {len(missing_spec)} 条无 SPEC:", file=sys.stderr)
        for m in missing_spec:
            print("  " + m, file=sys.stderr)
        return 1

    with open(PATH, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=2)
        f.write("\n")

    print(f"补齐 {filled} 条三段式字段")
    return 0


if __name__ == "__main__":
    sys.exit(main())
