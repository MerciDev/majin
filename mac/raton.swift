// Mueve y pulsa el ratón en el Mac de pruebas: raton x y [izq|der|cmd|mover]
import CoreGraphics
import Foundation
let a = CommandLine.arguments
let p = CGPoint(x: Double(a[1])!, y: Double(a[2])!), que = a.count > 3 ? a[3] : "izq"
func pon(_ t: CGEventType, _ b: CGMouseButton) {
    let e = CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: b)!
    if que == "cmd" { e.flags = .maskCommand }
    e.post(tap: .cghidEventTap)
    usleep(120_000)
}
pon(.mouseMoved, .left)
pon(.mouseMoved, .left)
if que == "der" { pon(.rightMouseDown, .right); pon(.rightMouseUp, .right) }
else if que != "mover" { pon(.leftMouseDown, .left); pon(.leftMouseUp, .left) }
