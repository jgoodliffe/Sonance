// Renders the Sonance logo ("S" drawn as a single sound-wave stroke) at any
// size. Usage: swift tools/make_icon.swift <out.png> <size> [--flat]
// --flat renders the mark without the app-icon tile (for docs/README).
import AppKit
import CoreGraphics

let args = CommandLine.arguments
let out = args[1]
let size = Int(args[2])!
let flat = args.contains("--flat")

let cs = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0, space: cs,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
let k = CGFloat(size) / 1024
// Work in a 1024×1024, y-down canvas (same as docs/logo.svg).
ctx.translateBy(x: 0, y: CGFloat(size))
ctx.scaleBy(x: k, y: -k)

func rgb(_ h: UInt32, _ a: CGFloat = 1) -> CGColor {
    CGColor(srgbRed: CGFloat(h >> 16 & 255) / 255, green: CGFloat(h >> 8 & 255) / 255, blue: CGFloat(h & 255) / 255, alpha: a)
}

// The "S": one continuous stroke, like a sound wave bent into a letter.
let s = CGMutablePath()
s.move(to: CGPoint(x: 676, y: 318))
s.addCurve(to: CGPoint(x: 392, y: 352), control1: CGPoint(x: 612, y: 238), control2: CGPoint(x: 420, y: 236))
s.addCurve(to: CGPoint(x: 632, y: 628), control1: CGPoint(x: 364, y: 470), control2: CGPoint(x: 612, y: 488))
s.addCurve(to: CGPoint(x: 348, y: 706), control1: CGPoint(x: 652, y: 772), control2: CGPoint(x: 424, y: 812))

let tile = CGRect(x: 100, y: 100, width: 824, height: 824)
let tilePath = CGPath(roundedRect: tile, cornerWidth: 186, cornerHeight: 186, transform: nil)

if !flat {
    // Drop shadow under the tile (macOS icon grid style).
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: 10), blur: 28, color: rgb(0x000000, 0.35))
    ctx.addPath(tilePath)
    ctx.setFillColor(rgb(0x3B2FC9))
    ctx.fillPath()
    ctx.restoreGState()

    ctx.saveGState()
    ctx.addPath(tilePath)
    ctx.clip()
    let g = CGGradient(colorsSpace: cs, colors: [rgb(0x6D6CF5), rgb(0x4A3BE0), rgb(0x24145E)] as CFArray, locations: [0, 0.5, 1])!
    ctx.drawLinearGradient(g, start: CGPoint(x: 300, y: 100), end: CGPoint(x: 724, y: 924), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    // Waveform bars behind the letter.
    let bars: [CGFloat] = [70, 130, 210, 150, 260, 190, 320, 230, 170, 280, 200, 120, 240, 160, 90, 140, 60]
    let bw: CGFloat = 26, gap: CGFloat = 20
    var x = 512 - (CGFloat(bars.count) * (bw + gap) - gap) / 2
    for h in bars {
        let r = CGRect(x: x, y: 512 - h / 2, width: bw, height: h)
        ctx.addPath(CGPath(roundedRect: r, cornerWidth: bw / 2, cornerHeight: bw / 2, transform: nil))
        x += bw + gap
    }
    ctx.setFillColor(rgb(0xFFFFFF, 0.13))
    ctx.fillPath()
    // Soft top highlight.
    let hl = CGGradient(colorsSpace: cs, colors: [rgb(0xFFFFFF, 0.18), rgb(0xFFFFFF, 0)] as CFArray, locations: [0, 1])!
    ctx.drawLinearGradient(hl, start: CGPoint(x: 512, y: 100), end: CGPoint(x: 512, y: 480), options: [])
    ctx.restoreGState()
}

// The letter, with a gentle shadow so it lifts off the tile.
ctx.saveGState()
if !flat { ctx.setShadow(offset: CGSize(width: 0, height: 14), blur: 24, color: rgb(0x10063A, 0.45)) }
ctx.addPath(s)
ctx.setLineWidth(128)
ctx.setLineCap(.round)
ctx.setStrokeColor(flat ? rgb(0x4A3BE0) : rgb(0xFFFFFF))
ctx.strokePath()
ctx.restoreGState()
if !flat {
    // Accent: a thin teal "signal" line running through the stroke.
    ctx.addPath(s)
    ctx.setLineWidth(22)
    ctx.setLineCap(.round)
    ctx.setStrokeColor(rgb(0x2DD4BF))
    ctx.strokePath()
} else {
    ctx.addPath(s)
    ctx.setLineWidth(22)
    ctx.setLineCap(.round)
    ctx.setStrokeColor(rgb(0x2DD4BF))
    ctx.strokePath()
}

let img = ctx.makeImage()!
let rep = NSBitmapImageRep(cgImage: img)
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: out))
