# 动态面 — Hook、抓包与同窗取证

> 目标不是「跑起来」，而是**把 P1 的 open-questions 逐条回答掉**。
> 每条答案必须带：触发条件、观测值、时间戳、证据级（E2）。
> ⛔ 反调试/证书固定是**评估对象**：只验控制是否生效，不产出通用绕过成品、不写进交付物。

## 1. spawn vs attach（先选对，否则永远错过）

| 方式 | 适用 | 代价 |
|---|---|---|
| **spawn**（启动时接管） | 启动期注册、解密、壳的自解压、`JNI_OnLoad` | 需要能重放冷启动；可能触发反调试 |
| attach（运行中注入） | 已登录后的业务逻辑、长连接帧 | **错过启动期一切** |

判据：要回答的问题涉及「初始化/密钥/注册」⇒ 必须 spawn。

```sh
frida-ps -U                       # 设备与进程
frida -U -f <package> -l hook.js  # spawn
frida -U <name-or-pid> -l hook.js # attach
```

## 2. Java 层配方

```js
Java.perform(function () {
  const C = Java.use('com.example.Crypto');
  C.decrypt.implementation = function (a, b) {
    const out = this.decrypt(a, b);
    console.log('[E2] decrypt in=', a, 'out=', out);
    return out;
  };
});
```

要点：

- 重载方法用 `C.f.overload('java.lang.String','int')` 明确签名；不写会随机命中。
- 构造函数同理（`$init`）；字段读写用 `.value`。
- 静态初始化早于 `Java.perform` 时，用 `Java.use(...).$clinit()` 之后再 hook。
- 只 hook **返回值**先建立因果，再 hook 入参；一次改多个点会让归因失效。

## 3. native 层配方

```js
const p = Module.getExportByName(null, 'strcmp');
Interceptor.attach(p, {
  onEnter(args) { this.a = args[0].readUtf8String(); this.b = args[1].readUtf8String(); },
  onLeave(ret) { console.log('[E2] strcmp', this.a, this.b, '=>', ret.toInt32()); }
});
```

- 无导出符号：`Module.findBaseAddress('libx.so')` + 偏移；偏移来自 P1 的 E3 结论 ⇒ **必须回验**。
- 大块内存：`Memory.scan(base, size, '41 42 ?? 43', cb)`；先小范围，别全进程扫。
- ARM64 参数按 x0..x7 读；结构体按 P1 猜的布局读，**标注为假设**。

## 4. 抓包（与 hook 同窗）

设备侧（需权限）：

```sh
adb shell tcpdump -i any -s 0 -w /sdcard/cap.pcap
adb exec-out cat /sdcard/cap.pcap > cap.pcap
```

host 侧（Windows/macOS）：`pktmon` / `tcpdump -i any -w cap.pcap`，或代理工具的镜像口。

帧提取：

```sh
tshark -r cap.pcap -Y websocket -T fields -e ip.src -e ip.dst -e websocket.payload
tshark -r cap.pcap -Y tcp -T fields -e tcp.payload | head
```

**同窗判据**（缺一不可）：

1. hook 日志与 pcap 用**同一时钟**（记录起始时间，换算偏移）。
2. 每次关键调用都能在 pcap 找到对应帧；找不到 ⇒ 走了别的通道（DoH/QUIC/本地 socket）。
3. 帧顺序与调用顺序一致；不一致 ⇒ 有批处理/压缩/多路复用。

## 5. 传输层与「看不到明文」的分诊

| 现象 | 可能原因 | 下一步 |
|---|---|---|
| TLS 握手失败 | 证书固定 / 双向认证 | 验控制是否生效；授权下用测试证书链观测 |
| 有流量但无可读内容 | 应用层 AEAD / 压缩 / protobuf | 回到 P1 找加解密函数，hook 明文边界 |
| 只有 DNS，无后续 | DoH / IP 直连 / 隧道 | 查 socket 层与本地代理 |
| 帧乱序 / 丢帧 | 多路复用、序号、重传 | 先解复用再解帧 |

⛔ 不要用「中间人一定能看明文」当假设；先证明加密边界在哪一层。

## 6. 环境一致性（减少假阴性）

- 真机 vs 模拟器：模拟器常缺 TEE/传感器/运营商信息 ⇒ 触发不同分支。
- 时间：设备时钟偏差会让 nonce/HMAC 校验失败；先对齐再判定「签名错」。
- 网络：代理会改变 TLS 指纹与 MTU；对照直连与代理两轮。
- 账号/地域：灰度开关会让同一版本走不同协议。

## 7. P2 出口

| 产物 | 判据 |
|---|---|
| `observations.md` | 每条答案：问题 → 观测 → 证据级 E2 → 时间戳 |
| `trace.jsonl` | hook 事件与帧序号的对应关系（可复跑） |
| `env.md` | 设备/系统/版本/时钟/网络四要素 |
| `pcap/` | 原始抓包（**不入仓**，仓外任务目录） |

⛔ 只有截图没有 trace ⇒ 不可复跑，不算 P2 完成。
