# 加固与静态还原 — 从「DEX 被抽空」到「可校验的方法体」

> 以商业壳（360 加固一类）为案例的**通用判据链**，不绑定某一版本偏移。
> 核心纪律：**先证明壳存在，再谈还原**；每一步产物标 E1（实取字节）或 E3（等价模型）。
> ⛔ 还原产物只用于分析验证，不重新分发、不用于绕过他人授权。

## 1. 壳存在性判据（缺一条就只是「疑似」）

| 信号 | 怎么看 | 说明 |
|---|---|---|
| DEX 头异常 | `magic` 正常但 `file_size`/`map_off`/`data_off` 不自洽 | 抽空/加密后的典型形态 |
| 方法体为空 | `class_data` 里 `code_off == 0`，或 `insns_size` 异常小 | 方法被抽取 |
| 类加载器链 | `Application` 子类指向壳；`ClassLoader` 多层委托 | 壳在运行时补方法 |
| native 痕迹 | 壳 so（命名/节区/导入表异常）、`JNI_OnLoad` | 解密与注册多在 native |
| 反调试/反注入 | 轮询 `/proc/self/status`、`ptrace`、端口扫描 | 影响动态阶段，不影响静态结论 |
| 多 dex 结构 | 主 dex 只有壳类，业务类在加密块 | 需要先定位解密入口 |

闸门：**没有 `class_data`/`code_item` 层的异常证据** ⇒ 不要进 §2（那只是在猜）。

## 2. DEX 与代码项的最小结构地图

```text
header
  ├─ string_ids / type_ids / proto_ids / field_ids / method_ids
  └─ class_defs[]
        └─ class_data_off → encoded_method[]
              └─ code_off → code_item
                    registers_size u16
                    ins_size       u16
                    outs_size      u16
                    tries_size     u16
                    debug_info_off u32
                    insns_size     u32
                    insns[]        u16
```

判据：

- `code_off` 指向的区域是否在 `data` 段内、长度是否越界 ⇒ 抽取/加密的第一手证据（E1）。
- `insns_size` 与 `registers_size`/`ins_size` 是否可能自洽（下界检查）⇒ 过滤「看起来像代码的随机字节」。
- 同一 class 内方法体的**分布**（全空 / 部分空 / 全有）决定还原策略。

## 3. 厂商私有方法记录（`lm` 一类）

商业壳常有一张「方法索引 → 代码位置/长度/标志」的私有表：

1. **定位表**：从壳 so 的初始化路径或 DEX 尾部数据反向找（E1：表在文件中的偏移）。
2. **解外层**：表常有 XOR/校验（密钥可能由多段拼接）；解完必须做**结构自洽**校验
   （条目数、偏移单调性、长度上界），否则只是「解出了一堆数」。
3. **绑定**：`method_idx` → `code_item` 的位置；建立「方法 → 密文块」映射。
4. 记录**未解出**的条目（缺口比错误结论更有价值）。

⛔ 反模式：拿一段能「解出可打印字符」的密钥就宣布解密成功——必须过结构校验。

## 4. 密钥表与解码单元

- 密钥来源三类：内嵌常量、由设备/账号派生、运行时从服务端取。
- 解码单元（unit）大小与轮数决定循环形状；先确定 **unit 边界**，再谈算法。
- 常见组合：XOR 链 + 轻量置换 / AES-CTR / 自定义表驱动。
- 判据：同一密钥解出的**多条**记录都能过结构校验 ⇒ 才认为密钥正确（单条可能是巧合）。

## 5. 注册与 thunk（Java 方法如何落到 native）

```text
Java 声明（native）
  → class_data 中的 method（无 code_item 或占位）
  → 壳执行 RegisterNatives / 改写 ArtMethod
  → 每个方法一个 thunk（按地址/索引标识）
  → 共用解释器/handler
```

判据：

- `JNI_OnLoad` → `RegisterNatives` 的 `JNINativeMethod[]`（name/signature/fnPtr）是**最强 E1**：
  能直接得到「Java 方法 ↔ native 函数」映射。
- 没有 `RegisterNatives` ⇒ 可能是**直接改写 ArtMethod 入口**；此时 `ArtMethod` 布局随
  Android 版本/ART 实现变化，⛔ 偏移不得写死，必须用版本表或符号确认。
- thunk 常常是「分发器」而不是业务实现：跟到 handler 表，别在 thunk 里找业务逻辑。

## 6. 帧与参数（AArch64 / ART）

- JNI 入口签名：`JNIEnv*`、`jobject|jclass`，其后是 Java 参数（宽类型占两个槽）。
- AArch64 上 `va_list` 是结构体（通用寄存器区/向量寄存器区/栈区指针），
  `jvalue` 数组布局随 ABI；**按结构读，不要按数组强转**。
- 解释器帧通常含：方法 ID、寄存器文件（v0..vN）、PC、异常状态。
- 判据：能在帧里找到「与 Java 层入参一致」的值 ⇒ 帧布局假设成立（E2）。

## 7. 隐藏 code_item 的还原

最小可行路径：

1. 取密文块（E1）→ 按 §4 解码 → 得到候选 `insns[]`。
2. 用 §2 的字段重建 `code_item`：`registers_size`/`ins_size`/`outs_size`/`tries_size`/
   `insns_size`；`debug_info_off` 可置 0（会丢行号，不影响执行）。
3. **结构校验**：`insns_size` 与实际长度一致；操作码序列在合法范围内；
   `tries` 覆盖的区间不越界。
4. **行为校验**：在隔离环境加载还原后的 dex，跑该方法的最小用例；与原始 App 的
   可观测行为对照（日志/返回值/副作用）。

⛔ 只做 1–3 不做 4 ⇒ 只是「看起来像代码」。

## 8. handler 语义与「等价 C」

- 解释器是**通用**的：同一 handler 服务所有方法；不要期望「onCreate 专属机器码」。
- 还原「等价 C」的正确做法：把该方法用到的每个 handler 的效果**展开**，得到等价语义。
- **必须标注 E3**：等价 C 不是样本中的函数原文。样本 README 自己也强调了这一点——
  照抄成「原函数」就是证据级造假。

## 9. 失败模式表

| 现象 | 根因 | 处理 |
|---|---|---|
| 解出的 insns 全是非法操作码 | 密钥错 / unit 边界错 | 回到 §4 用多条记录交叉验证 |
| 能加载但一调用就崩 | `registers_size`/`ins_size` 错 | 用方法签名反推寄存器下界 |
| 方法能跑但结果不对 | 漏了异常表/tries | 重建 `tries`，或先只还原无 try 的方法 |
| 一还原就触发反调试 | 壳在 native 侧校验 | 静态优先；动态只在授权环境做 |
| 不同 Android 版本表现不同 | ART 布局/内联策略变化 | 固定版本做基线，结论标注版本 |

## 10. 交付边界

- 交付：判据链、结构表、还原方法与**可复现校验**；不交付成品壳绕过工具。
- 数据：样本、密钥、还原产物**不入仓**；报告只放必要的结构化摘要。
- 许可：第三方壳/样本的代码与数据不复制进仓；本文件为方法论原创表述。
