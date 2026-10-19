// nt-owner-auth：主人认证（Touch ID，回退登录密码）—— 审批决议等安全操作的人本面证明。
// 吸收自 amontlabs/lcu 的 scripts/native/lcu-owner-auth.swift（MIT License, © Amont Labs）。
// 判据同源：模型可唤起提示，但无法代为作答（提示只能由在场的人应答）。
//
// 退出码协议：0 认证通过 / 1 取消或失败 / 2 不可用（无图形会话或缺认证方式）/ 64 用法错误。
import Foundation
import LocalAuthentication
import CoreGraphics

func finish(_ code: Int32, _ message: String? = nil) -> Never {
    if let message = message { FileHandle.standardError.write(Data((message + "\n").utf8)) }
    exit(code)
}

let arguments = Array(CommandLine.arguments.dropFirst())
guard arguments.count == 2, arguments[0] == "--reason", !arguments[1].isEmpty else {
    finish(64, "usage: nt-owner-auth --reason TEXT")
}

// 无图形会话（SSH 登录无人看屏、后台启动）时提示无法展示 ⇒ 直接判不可用（LCU 同款边界）。
let session = CGSessionCopyCurrentDictionary() as? [String: Any]
guard let onConsole = session?["kCGSSessionOnConsoleKey"] as? Bool, onConsole else {
    finish(2, "no graphical login session is active for this account, so the prompt cannot be shown")
}

let context = LAContext()
var error: NSError?
guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &error) else {
    finish(2, "owner authentication is unavailable: \(error?.localizedDescription ?? "unknown reason")")
}

let answered = DispatchSemaphore(value: 0)
var approved = false
context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: arguments[1]) { ok, _ in
    approved = ok
    answered.signal()
}
answered.wait()
finish(approved ? 0 : 1)
