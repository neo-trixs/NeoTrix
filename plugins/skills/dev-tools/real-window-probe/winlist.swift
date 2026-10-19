// winlist.swift — 枚举屏幕上的窗口（id / owner / title / bounds，逻辑 pt，z 序前→后）。
//
// 用法：
//   swiftc -O winlist.swift -o winlist     # 一次编译
//   ./winlist [owner过滤子串]              # 无参 = 全部；给了子串 = 按 owner 过滤（不区分大小写）
//
// 输出：<windowID>\t<owner>\t<title>\t<x>,<y>,<w>,<h>
// 末行：count=<屏上窗口总数>
//
// 为什么需要它（见 SKILL.md 判据 3/4）：
//   真窗操控第一步必须知道「窗口在哪、有没有被压住」—— screencapture -l <id>
//   需要 windowID；屏幕坐标 = bounds 原点 + 图 px/2。窗口一动旧坐标全废。
import CoreGraphics
import Foundation

let filter = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ""
let opts = CGWindowListOption(arrayLiteral: .optionOnScreenOnly, .excludeDesktopElements)
if let list = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) as? [[String: Any]] {
  for w in list {
    let owner = w[kCGWindowOwnerName as String] as? String ?? "?"
    if !filter.isEmpty && !owner.localizedCaseInsensitiveContains(filter) { continue }
    let name = w[kCGWindowName as String] as? String ?? ""
    let num = w[kCGWindowNumber as String] as? Int ?? 0
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    print("\(num)\t\(owner)\t\(name)\t\(b["X"] ?? ""),\(b["Y"] ?? ""),\(b["Width"] ?? ""),\(b["Height"] ?? "")")
  }
  print("count=\(list.count)")
}
