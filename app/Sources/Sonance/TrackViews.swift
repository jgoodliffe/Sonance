import AppKit
import SwiftUI

// MARK: - Ruler

struct RulerView: View {
    @Environment(AppModel.self) private var model

    static func tickInterval(pxPerSec: Double) -> Double {
        let steps: [Double] = [0.0001, 0.0005, 0.001, 0.005, 0.01, 0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200]
        return steps.first { $0 * pxPerSec >= 72 } ?? 7200
    }

    static func label(_ t: Double, interval: Double) -> String {
        if interval >= 60 {
            let h = Int(t) / 3600, m = (Int(t) % 3600) / 60, s = Int(t) % 60
            return h > 0 ? String(format: "%d:%02d:%02d", h, m, s) : String(format: "%d:%02d", m, s)
        }
        let decimals = interval >= 1 ? 0 : interval >= 0.1 ? 1 : interval >= 0.01 ? 2 : interval >= 0.001 ? 3 : 4
        if t >= 60 {
            let m = Int(t) / 60
            return String(format: "%d:%0\(decimals == 0 ? 2 : decimals + 3).\(decimals)f", m, t - Double(m * 60))
        }
        return String(format: "%.\(decimals)f", t)
    }

    var body: some View {
        let hOffset = model.hOffset, pps = model.pxPerSec
        let sel0 = model.state.sel0, sel1 = model.state.sel1
        let playhead = model.playhead, showPlayhead = model.playing || model.recording
        Canvas { ctx, size in
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Theme.tcp))
            if sel1 > sel0 {
                let x0 = CGFloat((sel0 - hOffset) * pps), x1 = CGFloat((sel1 - hOffset) * pps)
                ctx.fill(Path(CGRect(x: x0, y: 0, width: x1 - x0, height: size.height)), with: .color(.accentColor.opacity(0.18)))
            }
            let iv = Self.tickInterval(pxPerSec: pps)
            let minor = iv / (iv >= 60 ? 6 : 5)
            let tEnd = hOffset + Double(size.width) / pps
            var t = (hOffset / minor).rounded(.down) * minor
            while t <= tEnd {
                let x = CGFloat((t - hOffset) * pps)
                let isMajor = abs((t / iv).rounded() * iv - t) < minor * 0.01
                let h: CGFloat = isMajor ? 10 : 5
                ctx.fill(Path(CGRect(x: x, y: size.height - h, width: 1, height: h)), with: .color(.secondary))
                if isMajor {
                    ctx.draw(Text(Self.label(max(0, t), interval: iv)).font(.system(size: 10)).foregroundColor(.primary),
                             at: CGPoint(x: x + 3, y: 3), anchor: .topLeading)
                }
                t += minor
            }
            if showPlayhead {
                let x = CGFloat((playhead - hOffset) * pps)
                var tri = Path()
                tri.move(to: CGPoint(x: x - 6, y: size.height - 12))
                tri.addLine(to: CGPoint(x: x + 6, y: size.height - 12))
                tri.addLine(to: CGPoint(x: x, y: size.height))
                ctx.fill(tri, with: .color(Theme.playhead))
            }
        }
        .contentShape(Rectangle())
        .onTapGesture(coordinateSpace: .local) { p in model.play(from: model.time(at: p.x)) }
        .help("Click to start playback here")
    }
}

// MARK: - Tracks area

struct TracksArea: View {
    @Environment(AppModel.self) private var model
    var laneWidth: CGFloat

    var body: some View {
        ScrollView(.vertical) {
            HStack(alignment: .top, spacing: 0) {
                VStack(spacing: 0) {
                    ForEach(model.state.tracks) { t in
                        TrackControlPanel(track: t)
                            .frame(width: AppModel.tcpWidth, height: model.height(of: t.id))
                    }
                }
                VStack(spacing: 0) {
                    ForEach(model.state.tracks) { t in
                        VRuler(channels: t.channels, collapsed: model.collapsed.contains(t.id))
                            .frame(width: AppModel.vrulerWidth, height: model.height(of: t.id))
                    }
                }
                LanesView(laneWidth: laneWidth)
                    .contextMenu { LaneContextMenu() }
                    .background(GeometryReader { g in
                        Color.clear
                            .onAppear { model.laneMinXInWindow = g.frame(in: .global).minX }
                            .onChange(of: g.frame(in: .global).minX) { _, v in model.laneMinXInWindow = v }
                    })
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Theme.laneEmpty)
        .overlay {
            if model.state.tracks.isEmpty && !model.recording {
                ContentUnavailableView {
                    Label { Text("No Audio") } icon: {
                        Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 64, height: 64)
                    }
                } description: {
                    Text("Drop audio files here, choose File ▸ Import Audio…, or press R to record.")
                }
                .allowsHitTesting(false)
            }
        }
    }
}

// MARK: - Lanes (waveforms + selection interaction)

struct LanesView: View {
    @Environment(AppModel.self) private var model
    var laneWidth: CGFloat

    @State private var anchorT: Double?
    @State private var anchorIdx = 0
    @State private var lastRange: ClosedRange<Int>?
    @State private var resizing: (UInt64, CGFloat)?
    /// What the current mouse drag is doing (decided on mouse-down).
    @State private var mode: DragMode?
    @State private var labelWasActive = false

    enum DragMode {
        case select
        case none
        /// Dragging a clip by its header. `grab` = offset (s) from the clip start.
        case clip(track: UInt64, index: Int, grab: Double)
        /// Dragging a label's left/right edge or the whole label by its tag.
        case label(LabelRef, LabelLane.Part, grab: Double, length: Double)
    }

    private func trackTop(_ idx: Int) -> CGFloat {
        model.state.tracks.prefix(idx).reduce(CGFloat(0)) { $0 + model.height(of: $1.id) }
    }

    private func trackIndex(at y: CGFloat) -> Int {
        var acc: CGFloat = 0
        for (i, t) in model.state.tracks.enumerated() {
            acc += model.height(of: t.id)
            if y < acc { return i }
        }
        return max(0, model.state.tracks.count - 1)
    }

    var body: some View {
        let tracks = model.state.tracks
        let totalH = tracks.reduce(CGFloat(0)) { $0 + model.height(of: $1.id) }
        ZStack(alignment: .topLeading) {
            VStack(spacing: 0) {
                ForEach(tracks) { t in
                    Group {
                        if t.isLabel {
                            LabelLane(track: t, width: laneWidth)
                        } else {
                            TrackLane(track: t, width: laneWidth)
                        }
                    }
                    .frame(width: laneWidth, height: model.height(of: t.id))
                    .overlay(alignment: .bottom) { resizeHandle(t.id) }
                }
                if model.recording {
                    RecordingLane(width: laneWidth).frame(width: laneWidth, height: AppModel.defaultTrackHeight)
                }
            }
            CursorOverlay()
                .frame(width: laneWidth, height: totalH + (model.recording ? AppModel.defaultTrackHeight : 0))
                .allowsHitTesting(false)
        }
        .frame(width: laneWidth, height: max(totalH + (model.recording ? AppModel.defaultTrackHeight : 0), 1), alignment: .topLeading)
        .clipped()
        .contentShape(Rectangle())
        .gesture(selectGesture)
        .simultaneousGesture(SpatialTapGesture(count: 2).onEnded { v in doubleClick(at: v.location) })
        .onContinuousHover { phase in
            guard case .active(let p) = phase, !model.state.tracks.isEmpty else { return }
            let i = trackIndex(at: p.y), tr = model.state.tracks[i], y = p.y - trackTop(i)
            if tr.isLabel, let (_, part) = LabelLane.hit(tr, x: p.x, y: y, model: model) {
                (part == .tag ? NSCursor.openHand : NSCursor.resizeLeftRight).set()
            } else if !tr.isLabel, !model.collapsed.contains(tr.id), y < 17,
                      tr.clips.contains(where: { model.x(for: $0.start) <= p.x && p.x < model.x(for: $0.end) }) {
                NSCursor.openHand.set()
            } else {
                NSCursor.iBeam.set()
            }
        }
    }

    private func resizeHandle(_ id: UInt64) -> some View {
        Rectangle()
            .fill(Color.black.opacity(0.35))
            .frame(height: 3)
            .contentShape(Rectangle().inset(by: -3))
            .onHover { inside in if inside { NSCursor.resizeUpDown.push() } else { NSCursor.pop() } }
            .gesture(DragGesture(minimumDistance: 1).onChanged { g in
                if resizing == nil || resizing?.0 != id { resizing = (id, model.height(of: id)) }
                model.collapsed.remove(id)
                model.heights[id] = max(48, (resizing?.1 ?? 150) + g.translation.height)
            }.onEnded { _ in resizing = nil })
    }

    private var selectGesture: some Gesture {
        DragGesture(minimumDistance: 0)
            .onChanged { g in
                guard !model.state.tracks.isEmpty else { return }
                let flags = NSEvent.modifierFlags
                let idx = trackIndex(at: g.location.y)
                let t = model.time(at: g.location.x)
                if mode == nil { mode = beginDrag(g, flags: flags) }
                switch mode {
                case .clip(let tid, let ci, let grab):
                    let target = model.state.tracks[idx]
                    let to: UInt64? = (target.id != tid && !target.isLabel) ? target.id : nil
                    let (nt, ni) = model.moveClip(track: tid, index: ci, start: max(0, t - grab), toTrack: to, commit: false)
                    mode = .clip(track: nt, index: ni, grab: grab)
                    return
                case .label(let ref, let part, let grab, let length):
                    guard let l = model.label(ref) else { return }
                    var args: [String: Any] = ["track": ref.track, "index": ref.index, "commit": false]
                    switch part {
                    case .tag: args["t0"] = max(0, t - grab); args["t1"] = max(0, t - grab) + length
                    case .leftEdge: args["t0"] = t; args["t1"] = l.t1 < t && length == 0 ? t : l.t1
                    case .rightEdge: args["t0"] = l.t0; args["t1"] = t
                    case .body: return
                    }
                    if let r = try? model.engine.commandObject("set_label", args),
                       let i = (r["index"] as? NSNumber)?.intValue {
                        model.refresh()
                        let nr = LabelRef(track: ref.track, index: i)
                        mode = .label(nr, part, grab: grab, length: length)
                        model.activeLabel = nr
                        if let nl = model.label(nr) { model.run("set_selection", ["t0": nl.t0, "t1": nl.t1]) }
                    }
                    return
                case .none?: return
                default: break
                }
                if anchorT == nil {
                    let s = model.state
                    let startT = model.time(at: g.startLocation.x)
                    let startIdx = trackIndex(at: g.startLocation.y)
                    if flags.contains(.command) {
                        model.selectTrack(s.tracks[startIdx].id, extend: true, toggle: true)
                        anchorT = .nan
                        return
                    }
                    let nearEdge: (Double) -> Bool = { abs(model.x(for: $0) - g.startLocation.x) < 6 }
                    if flags.contains(.shift) {
                        anchorT = abs(startT - s.sel0) < abs(startT - s.sel1) ? s.sel1 : s.sel0
                        anchorIdx = s.tracks.firstIndex(where: \.selected) ?? startIdx
                    } else if s.hasSelection && s.tracks[startIdx].selected && nearEdge(s.sel0) {
                        anchorT = s.sel1
                        anchorIdx = s.tracks.firstIndex(where: \.selected) ?? startIdx
                    } else if s.hasSelection && s.tracks[startIdx].selected && nearEdge(s.sel1) {
                        anchorT = s.sel0
                        anchorIdx = s.tracks.firstIndex(where: \.selected) ?? startIdx
                    } else {
                        anchorT = startT
                        anchorIdx = startIdx
                    }
                    lastRange = nil
                }
                guard let a = anchorT, !a.isNaN else { return }
                model.run("set_selection", ["t0": min(a, t), "t1": max(a, t)])
                let range = min(anchorIdx, idx)...max(anchorIdx, idx)
                if range != lastRange {
                    lastRange = range
                    let ids = model.state.tracks[range].map(\.id)
                    model.run("select_tracks", ["ids": ids, "exclusive": true])
                }
            }
            .onEnded { g in
                switch mode {
                case .clip(let tid, let ci, _):
                    // Record a single undo step for the whole drag.
                    if let c = model.state.tracks.first(where: { $0.id == tid })?.clips[safe: ci] {
                        model.moveClip(track: tid, index: ci, start: c.start, commit: true)
                    }
                case .label(let ref, let part, _, _):
                    let moved = hypot(g.translation.width, g.translation.height) > 2
                    if moved, let l = model.label(ref) {
                        model.run("set_label", ["track": ref.track, "index": ref.index, "t0": l.t0, "t1": l.t1, "commit": true])
                    } else if part == .tag && labelWasActive {
                        model.editingLabel = ref
                    }
                default: break
                }
                mode = nil
                anchorT = nil
                lastRange = nil
            }
    }

    /// Decide what a drag starting at `g.startLocation` does.
    private func beginDrag(_ g: DragGesture.Value, flags: NSEvent.ModifierFlags) -> DragMode {
        let i = trackIndex(at: g.startLocation.y)
        let tr = model.state.tracks[i]
        let y = g.startLocation.y - trackTop(i)
        let t = model.time(at: g.startLocation.x)
        if model.editingLabel != nil { model.commitLabelEdit() }
        let previouslyActive = model.activeLabel
        model.activeLabel = nil
        if tr.isLabel, !flags.contains(.shift), !flags.contains(.command),
           let (li, part) = LabelLane.hit(tr, x: g.startLocation.x, y: y, model: model) {
            let ref = LabelRef(track: tr.id, index: li)
            let l = tr.labels[li]
            model.selectLabel(ref)
            model.activeLabel = ref
            labelWasActive = previouslyActive == ref
            return .label(ref, part, grab: t - l.t0, length: l.t1 - l.t0)
        }
        if !tr.isLabel, !model.collapsed.contains(tr.id), y < 17, !flags.contains(.shift), !flags.contains(.command),
           let ci = tr.clips.firstIndex(where: { $0.start <= t && t < $0.end }) {
            NSCursor.closedHand.set()
            if !tr.selected { model.selectTrack(tr.id, extend: false, toggle: false) }
            return .clip(track: tr.id, index: ci, grab: t - tr.clips[ci].start)
        }
        return .select
    }

    private func doubleClick(at p: CGPoint) {
        guard !model.state.tracks.isEmpty else { return }
        let i = trackIndex(at: p.y), tr = model.state.tracks[i]
        if tr.isLabel {
            if let (li, _) = LabelLane.hit(tr, x: p.x, y: p.y - trackTop(i), model: model) {
                model.editingLabel = LabelRef(track: tr.id, index: li)
            }
            return
        }
        selectClip(at: p)
    }

    private func selectClip(at p: CGPoint) {
        guard !model.state.tracks.isEmpty else { return }
        let tr = model.state.tracks[trackIndex(at: p.y)]
        let t = model.time(at: p.x)
        if let c = tr.clips.first(where: { $0.start <= t && t < $0.end }) {
            model.run("set_selection", ["t0": c.start, "t1": c.end])
            model.run("select_tracks", ["ids": [tr.id], "exclusive": true])
        }
    }
}

struct CursorOverlay: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        let s = model.state
        let showPlay = model.playing || model.recording
        let ph = model.playhead
        let hOffset = model.hOffset, pps = model.pxPerSec
        Canvas { ctx, size in
            if !s.hasSelection {
                let x = CGFloat((s.sel0 - hOffset) * pps)
                ctx.fill(Path(CGRect(x: x, y: 0, width: 1, height: size.height)), with: .color(Theme.cursor))
            }
            if showPlay {
                let x = CGFloat((ph - hOffset) * pps)
                ctx.fill(Path(CGRect(x: x - 0.5, y: 0, width: 2, height: size.height)), with: .color(Theme.playhead))
            }
        }
    }
}

struct RecordingLane: View {
    @Environment(AppModel.self) private var model
    var width: CGFloat
    var body: some View {
        let x0 = model.x(for: model.recordStart)
        let x1 = model.x(for: model.recordStart + model.recordedSecs)
        ZStack(alignment: .topLeading) {
            Theme.laneEmpty
            Rectangle().fill(Color.red.opacity(0.25))
                .frame(width: max(1, x1 - x0))
                .offset(x: x0)
            Text("Recording… \(Fmt.short(model.recordedSecs))")
                .font(.caption).padding(4)
                .offset(x: max(0, x0))
        }
    }
}

// MARK: - A single track lane

struct TrackLane: View {
    @Environment(AppModel.self) private var model
    var track: TrackState
    var width: CGFloat

    var body: some View {
        let collapsed = model.collapsed.contains(track.id)
        let h = model.height(of: track.id) - 3
        let channels = track.channels
        let chH = (h - 16) / CGFloat(channels)
        let spp = 1 / model.pxPerSec
        let w = Int(width)
        let t0 = model.hOffset
        let isSpectro = track.view == "spectrogram"
        let s = model.state
        let _ = s.version // redraw whenever audio changes
        let cols: [Engine.Columns] = (collapsed || isSpectro) ? [] :
            (0..<channels).map { model.engine.waveform(track: track.id, channel: $0, t0: t0, secondsPerPixel: spp, width: w) }
        let collapsedCols: [Engine.Columns] = collapsed ? [model.engine.waveform(track: track.id, channel: 0, t0: t0, secondsPerPixel: spp, width: w)] : []
        let images: [CGImage?] = (isSpectro && !collapsed) ?
            (0..<channels).map { ch in
                let hh = max(1, Int(chH))
                let data = model.engine.spectrogram(track: track.id, channel: ch, t0: t0, secondsPerPixel: spp, width: w, height: hh)
                return Spectro.image(data, width: w, height: hh)
            } : []
        let pps = model.pxPerSec
        let samplesPerPixel = spp * Double(s.rate)
        let ns = Theme.trackNSColor(s.tracks.firstIndex { $0.id == track.id } ?? 0)
        let tint = Color(nsColor: ns)
        let waveColor = tint
        let rmsColor = Color(nsColor: ns.blended(withFraction: 0.45, of: .white) ?? ns)

        Canvas { ctx, size in
            let sel = track.selected && s.hasSelection
            let selX0 = CGFloat((s.sel0 - t0) * pps), selX1 = CGFloat((s.sel1 - t0) * pps)
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(track.selected ? Theme.laneEmptySelected : Theme.laneEmpty))
            if sel {
                ctx.fill(Path(CGRect(x: selX0, y: 0, width: selX1 - selX0, height: h)), with: .color(.primary.opacity(0.07)))
            }
            let headerH: CGFloat = collapsed ? 0 : 16
            for c in track.clips {
                let x0 = CGFloat((c.start - t0) * pps), x1 = CGFloat((c.end - t0) * pps)
                if x1 < 0 || x0 > size.width { continue }
                let r = CGRect(x: x0, y: 1, width: x1 - x0, height: h - 2)
                let shape = Path(roundedRect: r, cornerRadius: 6, style: .continuous)
                ctx.fill(shape, with: .color(tint.opacity(track.selected ? 0.22 : 0.16)))
                if sel {
                    var c = ctx
                    c.clip(to: shape)
                    c.fill(Path(CGRect(x: selX0, y: 0, width: selX1 - selX0, height: h)), with: .color(tint.opacity(0.30)))
                }
                if headerH > 0 {
                    var c = ctx
                    c.clip(to: shape)
                    c.fill(Path(CGRect(x: x0, y: 0, width: x1 - x0, height: headerH + 1)), with: .color(tint.opacity(track.selected ? 0.95 : 0.7)))
                    if x1 - x0 > 50 {
                        c.draw(Text(track.name).font(.system(size: 10, weight: .semibold)).foregroundColor(.white),
                               at: CGPoint(x: max(x0, 0) + 7, y: 2), anchor: .topLeading)
                    }
                }
                ctx.stroke(shape, with: .color(tint.opacity(track.selected ? 0.9 : 0.5)), lineWidth: track.selected ? 1 : 0.5)
            }

            if collapsed, let c = collapsedCols.first {
                drawWave(ctx, c, top: 0, height: h, spp: samplesPerPixel, wave: waveColor, rms: rmsColor)
                return
            }
            for ch in 0..<channels {
                let top = headerH + CGFloat(ch) * chH
                if isSpectro {
                    if let img = images[ch] {
                        var cc = ctx
                        cc.clip(to: Path(track.clips.map { CGRect(x: CGFloat(($0.start - t0) * pps), y: top, width: CGFloat(($0.end - $0.start) * pps), height: chH) }.reduce(CGRect.null) { $0.union($1) }))
                        cc.draw(Image(decorative: img, scale: 1), in: CGRect(x: 0, y: top, width: CGFloat(w), height: chH))
                    }
                    if sel {
                        ctx.fill(Path(CGRect(x: selX0, y: top, width: selX1 - selX0, height: chH)), with: .color(.white.opacity(0.18)))
                    }
                } else {
                    drawWave(ctx, cols[ch], top: top, height: chH, spp: samplesPerPixel, wave: waveColor, rms: rmsColor)
                }
                if ch > 0 {
                    ctx.fill(Path(CGRect(x: 0, y: top, width: size.width, height: 0.5)), with: .color(tint.opacity(0.35)))
                }
            }
        }
    }

    private func drawWave(_ ctx: GraphicsContext, _ c: Engine.Columns, top: CGFloat, height: CGFloat, spp: Double, wave: Color, rms rmsColor: Color) {
        let mid = top + height / 2
        let half = height / 2 - 1
        if spp < 1 {
            // Individual samples: connect with lines, dots when very zoomed in.
            var path = Path()
            var started = false
            for x in 0..<c.min.count {
                let v = c.min[x]
                if v.isNaN { started = false; continue }
                let p = CGPoint(x: CGFloat(x), y: mid - CGFloat(v) * half)
                if started { path.addLine(to: p) } else { path.move(to: p); started = true }
            }
            ctx.stroke(path, with: .color(wave), lineWidth: 1)
            return
        }
        var peak = Path()
        var rms = Path()
        for x in 0..<c.min.count {
            let mn = c.min[x], mx = c.max[x]
            if mn.isNaN { continue }
            let y0 = mid - CGFloat(min(1, mx)) * half
            let y1 = mid - CGFloat(max(-1, mn)) * half
            peak.addRect(CGRect(x: CGFloat(x), y: y0, width: 1, height: max(1, y1 - y0)))
            let r = CGFloat(min(c.rms[x], min(abs(mn), abs(mx)) > 0 ? 1 : c.rms[x]))
            let ry0 = max(y0, mid - r * half), ry1 = min(y1, mid + r * half)
            if ry1 > ry0 { rms.addRect(CGRect(x: CGFloat(x), y: ry0, width: 1, height: ry1 - ry0)) }
        }
        ctx.fill(peak, with: .color(wave))
        ctx.fill(rms, with: .color(rmsColor))
    }
}

enum Spectro {
    /// Map dB magnitudes (-100..0) to a heat palette.
    static func image(_ db: [Float], width: Int, height: Int) -> CGImage? {
        guard width > 0, height > 0, db.count == width * height else { return nil }
        var px = [UInt8](repeating: 0, count: width * height * 4)
        let stops: [(Float, Float, Float)] = [(0.02, 0.0, 0.08), (0.25, 0.05, 0.45), (0.65, 0.05, 0.45), (0.95, 0.35, 0.1), (1, 0.85, 0.2), (1, 1, 0.9)]
        for i in 0..<(width * height) {
            let v = max(0, min(1, (db[i] + 100) / 100))
            let f = v * Float(stops.count - 1)
            let k = min(stops.count - 2, Int(f))
            let tt = f - Float(k)
            let a = stops[k], b = stops[k + 1]
            px[i * 4] = UInt8(255 * (a.0 + (b.0 - a.0) * tt))
            px[i * 4 + 1] = UInt8(255 * (a.1 + (b.1 - a.1) * tt))
            px[i * 4 + 2] = UInt8(255 * (a.2 + (b.2 - a.2) * tt))
            px[i * 4 + 3] = 255
        }
        let cs = CGColorSpaceCreateDeviceRGB()
        guard let provider = CGDataProvider(data: Data(px) as CFData) else { return nil }
        return CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4, space: cs,
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.noneSkipLast.rawValue), provider: provider,
                       decode: nil, shouldInterpolate: false, intent: .defaultIntent)
    }
}

// MARK: - Vertical amplitude ruler

struct VRuler: View {
    var channels: Int
    var collapsed: Bool
    var body: some View {
        Canvas { ctx, size in
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Theme.tcp))
            ctx.fill(Path(CGRect(x: size.width - 1, y: 0, width: 1, height: size.height)), with: .color(.black.opacity(0.2)))
            guard !collapsed, channels > 0 else {
                ctx.fill(Path(CGRect(x: 0, y: size.height - 3, width: size.width, height: 3)), with: .color(.black.opacity(0.35)))
                return
            }
            let h = size.height - 3
            let chH = (h - 16) / CGFloat(channels)
            for ch in 0..<channels {
                let top = 14 + CGFloat(ch) * chH
                for v in stride(from: 1.0, through: -1.0, by: -0.5) {
                    let y = top + chH / 2 - CGFloat(v) * (chH / 2 - 1)
                    ctx.fill(Path(CGRect(x: size.width - 6, y: y, width: 5, height: 1)), with: .color(.secondary))
                    if chH > 60 || v == 0 {
                        let label = v == 0 ? "0.0" : String(format: "%.1f", v)
                        ctx.draw(Text(label).font(.system(size: 8)).foregroundColor(.secondary),
                                 at: CGPoint(x: size.width - 8, y: min(max(y, top + 5), top + chH - 5)), anchor: .trailing)
                    }
                }
            }
            ctx.fill(Path(CGRect(x: 0, y: size.height - 3, width: size.width, height: 3)), with: .color(.black.opacity(0.35)))
        }
    }
}

// MARK: - Track control panel

struct TrackControlPanel: View {
    @Environment(AppModel.self) private var model
    var track: TrackState

    var body: some View {
        let collapsed = model.collapsed.contains(track.id)
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 4) {
                Button { model.run("remove_tracks", ["id": track.id]) } label: {
                    Image(systemName: "xmark").font(.system(size: 9, weight: .bold)).frame(width: 16, height: 16)
                }
                .buttonStyle(.borderless)
                .help("Close track")
                Menu {
                    Button("Name…") { model.sheet = .rename(track.id, track.name) }
                    Divider()
                    Button("Move Track Up") { model.run("move_track", ["id": track.id, "to": "up"]) }
                    Button("Move Track Down") { model.run("move_track", ["id": track.id, "to": "down"]) }
                    Button("Move Track to Top") { model.run("move_track", ["id": track.id, "to": "top"]) }
                    Button("Move Track to Bottom") { model.run("move_track", ["id": track.id, "to": "bottom"]) }
                    if !track.isLabel {
                    Divider()
                    Picker("View", selection: Binding(get: { track.view }, set: { model.setTrack(track.id, ["view": $0]) })) {
                        Text("Waveform").tag("waveform")
                        Text("Spectrogram").tag("spectrogram")
                    }
                    Divider()
                    if track.channels == 2 {
                        Button("Make Mono") {
                            model.selectTrack(track.id, extend: false, toggle: false)
                            model.run("stereo_to_mono")
                        }
                    } else {
                        Button("Make Stereo") {
                            model.selectTrack(track.id, extend: false, toggle: false)
                            model.run("make_stereo")
                        }
                    }
                    }
                } label: {
                    Text(track.name).font(.system(size: 12, weight: .semibold)).lineLimit(1)
                }
                .menuStyle(.borderlessButton)
                .fixedSize(horizontal: false, vertical: true)
            }
            if track.isLabel {
                Text("\(track.labels.count) label\(track.labels.count == 1 ? "" : "s")")
                    .font(.system(size: 9)).foregroundStyle(.secondary)
                Button("Add Label") {
                    model.selectTrack(track.id, extend: false, toggle: false)
                    model.addLabelAtSelection()
                }
                .controlSize(.mini)
                .help("Add a label at the selection (⌘B)")
                Spacer(minLength: 0)
            } else {
            HStack(spacing: 4) {
                PillToggle(title: "Mute", on: track.mute, color: Color(nsColor: .systemTeal)) { model.setTrack(track.id, ["mute": !track.mute]) }
                PillToggle(title: "Solo", on: track.solo, color: Color(nsColor: .systemYellow)) { model.setTrack(track.id, ["solo": !track.solo]) }
            }
            if !collapsed {
                HStack(spacing: 3) {
                    Image(systemName: "speaker.fill").font(.system(size: 8)).foregroundStyle(.secondary)
                    Slider(value: Binding(get: { track.gainDb }, set: { model.setTrack(track.id, ["gain_db": ($0 * 2).rounded() / 2]) }), in: -36...36)
                        .controlSize(.mini)
                        .help(String(format: "Gain: %+.1f dB (double-click to reset)", track.gainDb))
                        .onTapGesture(count: 2) { model.setTrack(track.id, ["gain_db": 0]) }
                    Image(systemName: "speaker.wave.3.fill").font(.system(size: 8)).foregroundStyle(.secondary)
                }
                HStack(spacing: 3) {
                    Text("L").font(.system(size: 8)).foregroundStyle(.secondary)
                    Slider(value: Binding(get: { track.pan }, set: { model.setTrack(track.id, ["pan": ($0 * 20).rounded() / 20]) }), in: -1...1)
                        .controlSize(.mini)
                        .help(track.pan == 0 ? "Pan: Center" : String(format: "Pan: %.0f%% %@", abs(track.pan) * 100, track.pan < 0 ? "Left" : "Right"))
                        .onTapGesture(count: 2) { model.setTrack(track.id, ["pan": 0]) }
                    Text("R").font(.system(size: 8)).foregroundStyle(.secondary)
                }
            }
            Spacer(minLength: 0)
            HStack {
                if !collapsed {
                    Text("\(track.channels == 2 ? "Stereo" : "Mono"), \(model.state.rate)Hz\n32-bit float")
                        .font(.system(size: 9)).foregroundStyle(.secondary)
                }
                Spacer()
                Button {
                    if collapsed { model.collapsed.remove(track.id) } else { model.collapsed.insert(track.id) }
                } label: {
                    Image(systemName: collapsed ? "chevron.down" : "chevron.up").font(.system(size: 9))
                }
                .buttonStyle(.borderless)
                .help(collapsed ? "Expand" : "Collapse")
            }
            }
        }
        .padding(.leading, 10)
        .padding(.trailing, 6)
        .padding(.top, 5)
        .padding(.bottom, 6)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(track.selected ? Theme.tcpSelected : Color.clear)
        .background(Theme.tcp)
        .overlay(alignment: .leading) {
            Rectangle().fill(track.isLabel ? Color(nsColor: .systemYellow) : Theme.track(model.state.tracks.firstIndex { $0.id == track.id } ?? 0))
                .frame(width: 4)
        }
        .overlay(alignment: .bottom) { Rectangle().fill(Theme.separator).frame(height: 1) }
        .overlay(alignment: .trailing) { Rectangle().fill(Theme.separator).frame(width: 1) }
        .contentShape(Rectangle())
        .contextMenu { TrackContextMenu(track: track) }
        .onTapGesture {
            let f = NSEvent.modifierFlags
            if f.contains(.command) {
                model.selectTrack(track.id, extend: true, toggle: true)
            } else {
                model.selectTrack(track.id, extend: f.contains(.shift), toggle: false)
                if !model.state.hasSelection {
                    model.run("set_selection", ["t0": 0, "t1": model.state.duration])
                }
            }
        }
    }
}

/// Right-click menu for a track header.
struct TrackContextMenu: View {
    @Environment(AppModel.self) private var model
    var track: TrackState
    var body: some View {
        Button("Rename…") { model.sheet = .rename(track.id, track.name) }
        if !track.isLabel {
            Button(track.mute ? "Unmute" : "Mute") { model.setTrack(track.id, ["mute": !track.mute]) }
            Button(track.solo ? "Unsolo" : "Solo") { model.setTrack(track.id, ["solo": !track.solo]) }
            Divider()
            Picker("View", selection: Binding(get: { track.view }, set: { model.setTrack(track.id, ["view": $0]) })) {
                Text("Waveform").tag("waveform")
                Text("Spectrogram").tag("spectrogram")
            }
            Button(track.channels == 2 ? "Make Mono" : "Make Stereo") {
                model.selectTrack(track.id, extend: false, toggle: false)
                model.run(track.channels == 2 ? "stereo_to_mono" : "make_stereo")
            }
        } else {
            Button("Add Label at Selection") {
                model.selectTrack(track.id, extend: false, toggle: false)
                model.addLabelAtSelection()
            }
        }
        Divider()
        Menu("Move Track") {
            Button("Up") { model.run("move_track", ["id": track.id, "to": "up"]) }
            Button("Down") { model.run("move_track", ["id": track.id, "to": "down"]) }
            Button("To Top") { model.run("move_track", ["id": track.id, "to": "top"]) }
            Button("To Bottom") { model.run("move_track", ["id": track.id, "to": "bottom"]) }
        }
        Button(model.collapsed.contains(track.id) ? "Expand" : "Collapse") {
            if model.collapsed.contains(track.id) { model.collapsed.remove(track.id) } else { model.collapsed.insert(track.id) }
        }
        Divider()
        Button("Delete Track", role: .destructive) { model.run("remove_tracks", ["id": track.id]) }
    }
}

/// Right-click menu for the waveform and label lanes: acts on the current selection.
struct LaneContextMenu: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        let has = model.state.hasSelection && model.state.anyTrackSelected
        Button("Cut") { model.edit("cut") }.disabled(!has)
        Button("Copy") { model.edit("copy") }.disabled(!has)
        Button("Paste") { model.edit("paste") }.disabled(!model.state.clipboard)
        Button("Delete") { model.edit("delete") }.disabled(!has)
        Divider()
        Button("Split at Selection") { model.edit("split") }
        Button("Split New") { model.edit("split_new") }.disabled(!has)
        Button("Join") { model.edit("join") }.disabled(!has)
        Button("Duplicate") { model.edit("duplicate") }.disabled(!has)
        Divider()
        Button("Silence Audio") { model.edit("silence") }.disabled(!has)
        Button("Trim Audio") { model.edit("trim") }.disabled(!has)
        Divider()
        Button("Add Label at Selection") { model.addLabelAtSelection() }
        Button("Zoom to Selection") { model.zoomSelection() }.disabled(!model.state.hasSelection)
        Button("Play Selection") { model.togglePlay() }
    }
}

struct PillToggle: View {
    var title: String
    var on: Bool
    var color: Color
    var action: () -> Void
    var body: some View {
        Button(action: action) {
            Text(title)
                .font(.system(size: 10, weight: .medium))
                .frame(maxWidth: .infinity)
                .padding(.vertical, 3)
                .background(Capsule().fill(on ? color : Color.primary.opacity(0.08)))
                .foregroundStyle(on ? Color.black : Color.primary)
        }
        .buttonStyle(.plain)
    }
}

extension Array {
    subscript(safe i: Int) -> Element? { indices.contains(i) ? self[i] : nil }
}
