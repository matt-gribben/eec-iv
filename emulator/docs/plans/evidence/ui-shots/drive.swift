// Screenshot driver for eec-ui: list windows, click, scroll.
//   drive windows <owner>          -> "id x y w h title" per on-screen window of that process
//   drive click <x> <y>            -> left click at global point
//   drive scroll <x> <y> <dy>      -> scroll wheel (lines, negative = down) at point
//   drive move <x> <y>             -> move the mouse (hover)
import CoreGraphics
import Foundation

let a = CommandLine.arguments
func post(_ e: CGEvent?) { e?.post(tap: .cghidEventTap) }
func pt(_ i: Int) -> CGPoint { CGPoint(x: Double(a[i])!, y: Double(a[i + 1])!) }

switch a.count > 1 ? a[1] : "" {
case "windows":
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as! [[String: Any]]
    for w in list where (w[kCGWindowOwnerName as String] as? String) == a[2] {
        let b = w[kCGWindowBounds as String] as! [String: Double]
        let id = w[kCGWindowNumber as String] as! Int
        let title = w[kCGWindowName as String] as? String ?? ""
        print("\(id) \(Int(b["X"]!)) \(Int(b["Y"]!)) \(Int(b["Width"]!)) \(Int(b["Height"]!)) \(title)")
    }
case "click":
    let p = pt(2)
    post(CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left))
    usleep(80_000)
    post(CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: p, mouseButton: .left))
    usleep(60_000)
    post(CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: p, mouseButton: .left))
case "move":
    post(CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: pt(2), mouseButton: .left))
case "scroll":
    let p = pt(2)
    post(CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left))
    usleep(80_000)
    let dy = Int32(a[4])!
    let step: Int32 = dy < 0 ? -1 : 1
    for _ in 0..<abs(dy) {
        post(CGEvent(scrollWheelEvent2Source: nil, units: .line, wheelCount: 1, wheel1: step * 3, wheel2: 0, wheel3: 0))
        usleep(15_000)
    }
default:
    print("usage: drive windows <owner> | click x y | move x y | scroll x y dy")
}
