// Renders the background of the Mac disk image window: a light lavender
// "timeline" with the app on the left, Applications on the right, and a
// waveform that swells into an arrow between them.
//
// Usage: swift tools/make_dmg_background.swift <out.png> <scale>
// tools/make_dmg.sh combines the 1x and 2x renders into one Retina TIFF.
// The layout constants match the icon positions in tools/dmg_settings.py.
// It is light because Finder draws the icon names in dark text over a
// background picture. Everything that matters sits in the top 300 points,
// because Finder's tab, path and status bars (when the user has them on)
// cover the bottom of the window.
import AppKit
import CoreGraphics

let args = CommandLine.arguments
let out = args[1]
let scale = CGFloat(Double(args[2]) ?? 1)

let W: CGFloat = 640, H: CGFloat = 460
let app = CGPoint(x: 160, y: 150), apps = CGPoint(x: 480, y: 150)

let cs = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(data: nil, width: Int(W * scale), height: Int(H * scale), bitsPerComponent: 8, bytesPerRow: 0,
                    space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
// y-down canvas in points.
ctx.translateBy(x: 0, y: H * scale)
ctx.scaleBy(x: scale, y: -scale)
NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)

func rgb(_ h: UInt32, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat(h >> 16 & 255) / 255, green: CGFloat(h >> 8 & 255) / 255, blue: CGFloat(h & 255) / 255, alpha: a)
}
let teal: UInt32 = 0x14B8A6, indigo: UInt32 = 0x4A3BE0, ink: UInt32 = 0x24145E

// 1. Background: pale lavender, deepening toward the bottom right.
let bg = CGGradient(colorsSpace: cs, colors: [rgb(0xFBFAFF), rgb(0xEEEBFF), rgb(0xD9D4FA)] as CFArray, locations: [0, 0.5, 1])!
ctx.drawLinearGradient(bg, start: .zero, end: CGPoint(x: W * 0.75, y: H), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])

// 2. A soft spotlight behind each icon.
for (p, a) in [(app, 0.9), (apps, 0.7)] {
    let g = CGGradient(colorsSpace: cs, colors: [rgb(0xFFFFFF, a), rgb(0xFFFFFF, 0)] as CFArray, locations: [0, 1])!
    ctx.drawRadialGradient(g, startCenter: p, startRadius: 0, endCenter: p, endRadius: 130, options: [])
}

// 3. Oscilloscope traces drifting across the whole window.
for (i, (amp, freq, phase, alpha)) in [(34.0, 1.6, 0.0, 0.35), (22.0, 2.7, 1.9, 0.14), (46.0, 1.1, 3.4, 0.10)].enumerated() {
    let p = CGMutablePath()
    for x in stride(from: CGFloat(-10), through: W + 10, by: 2) {
        let t = Double(x / W)
        let y = 372 + CGFloat(i) * 6 + CGFloat(amp * sin(t * .pi * 2 * freq + phase) * (0.6 + 0.4 * sin(t * .pi)))
        x < -9 ? p.move(to: CGPoint(x: x, y: y)) : p.addLine(to: CGPoint(x: x, y: y))
    }
    ctx.addPath(p)
    ctx.setStrokeColor(rgb(i == 0 ? teal : indigo, alpha))
    ctx.setLineWidth(1.5)
    ctx.strokePath()
}

// 4. A timeline ruler along the top, with a playhead parked over the app.
ctx.setFillColor(rgb(indigo, 0.05))
ctx.fill(CGRect(x: 0, y: 0, width: W, height: 34))
ctx.setStrokeColor(rgb(indigo, 0.28))
ctx.setLineWidth(1)
for x in stride(from: CGFloat(20), to: W, by: 16) {
    let major = Int(x - 20) % 80 == 0
    ctx.move(to: CGPoint(x: x + 0.5, y: 34))
    ctx.addLine(to: CGPoint(x: x + 0.5, y: major ? 22 : 29))
}
ctx.strokePath()
let rulerFont = NSFont.monospacedDigitSystemFont(ofSize: 9, weight: .medium)
for (n, x) in stride(from: CGFloat(20), to: W - 30, by: 80).enumerated() {
    NSString(string: String(format: "0:%02d", n * 5)).draw(at: CGPoint(x: x + 4, y: 10),
        withAttributes: [.font: rulerFont, .foregroundColor: NSColor(cgColor: rgb(indigo, 0.5))!])
}
let head = app.x
ctx.setFillColor(rgb(teal))
ctx.move(to: CGPoint(x: head - 6, y: 22)); ctx.addLine(to: CGPoint(x: head + 6, y: 22)); ctx.addLine(to: CGPoint(x: head, y: 31))
ctx.fillPath()
let line = CGGradient(colorsSpace: cs, colors: [rgb(teal, 0.8), rgb(teal, 0)] as CFArray, locations: [0, 1])!
ctx.saveGState()
ctx.clip(to: CGRect(x: head - 0.75, y: 31, width: 1.5, height: 50))
ctx.drawLinearGradient(line, start: CGPoint(x: head, y: 31), end: CGPoint(x: head, y: 81), options: [])
ctx.restoreGState()

// 5. The arrow: waveform bars that swell from the app toward Applications,
//    then fold into a rounded chevron.
let x0: CGFloat = 238, x1: CGFloat = 384, y = app.y
let bars = 17
ctx.setLineCap(.round)
for i in 0..<bars {
    let t = CGFloat(i) / CGFloat(bars - 1)
    let x = x0 + (x1 - x0) * t
    let swell = 0.25 + 0.75 * t                              // grows toward the target
    let wobble = 0.55 + 0.45 * abs(sin(Double(i) * 1.7 + 0.6)) // looks like audio
    let h = 6 + 46 * swell * CGFloat(wobble)
    // teal fading into indigo
    func mix(_ a: UInt32, _ b: UInt32, _ shift: UInt32) -> CGFloat {
        let x = CGFloat(a >> shift & 255), y = CGFloat(b >> shift & 255)
        return (x + (y - x) * t) / 255
    }
    ctx.setStrokeColor(CGColor(srgbRed: mix(teal, indigo, 16), green: mix(teal, indigo, 8), blue: mix(teal, indigo, 0), alpha: 0.45 + 0.55 * t))
    ctx.setLineWidth(4)
    ctx.move(to: CGPoint(x: x, y: y - h / 2)); ctx.addLine(to: CGPoint(x: x, y: y + h / 2))
    ctx.strokePath()
}
// Chevron with a glow.
ctx.saveGState()
ctx.setShadow(offset: .zero, blur: 10, color: rgb(teal, 0.7))
ctx.setStrokeColor(rgb(indigo))
ctx.setLineWidth(6)
ctx.setLineJoin(.round)
ctx.move(to: CGPoint(x: x1 + 14, y: y - 22)); ctx.addLine(to: CGPoint(x: x1 + 34, y: y)); ctx.addLine(to: CGPoint(x: x1 + 14, y: y + 22))
ctx.strokePath()
ctx.restoreGState()

// 6. Caption.
func centered(_ s: String, y: CGFloat, size: CGFloat, weight: NSFont.Weight, alpha: CGFloat) {
    var font = NSFont.systemFont(ofSize: size, weight: weight)
    if let d = font.fontDescriptor.withDesign(.rounded) { font = NSFont(descriptor: d, size: size) ?? font }
    let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor(cgColor: rgb(ink, alpha))!, .kern: 0.2]
    let w = NSString(string: s).size(withAttributes: attrs).width
    NSString(string: s).draw(at: CGPoint(x: (W - w) / 2, y: y), withAttributes: attrs)
}
centered("Drag Sonance into Applications", y: 250, size: 16, weight: .semibold, alpha: 0.92)
centered("Then open it from Launchpad or Spotlight. Updates arrive by themselves.", y: 274, size: 11.5, weight: .regular, alpha: 0.55)

let img = ctx.makeImage()!
let rep = NSBitmapImageRep(cgImage: img)
rep.size = NSSize(width: W, height: H) // 72 dpi at 1x, 144 dpi at 2x
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: out))
