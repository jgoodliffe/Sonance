import AppKit
import Observation
import SwiftUI
import UniformTypeIdentifiers

// MARK: - Engine state (decoded from sn_query("state"))

struct ClipState: Codable, Hashable {
    var start: Double
    var end: Double
}

struct TrackState: Codable, Identifiable, Hashable {
    var id: UInt64
    var name: String
    var channels: Int
    var gainDb: Double
    var pan: Double
    var mute: Bool
    var solo: Bool
    var selected: Bool
    var view: String
    var kind: String
    var labels: [LabelState]
    var clips: [ClipState]
    var isLabel: Bool { kind == "label" }
}

struct LabelState: Codable, Hashable {
    var t0: Double
    var t1: Double
    var text: String
}

/// Identifies one label: its track and its index in that track's sorted list.
struct LabelRef: Equatable {
    var track: UInt64
    var index: Int
}

struct ProjectState: Codable {
    var rate: Int = 44100
    var sel0: Double = 0
    var sel1: Double = 0
    var duration: Double = 0
    var version: UInt64 = 0
    var canUndo = false
    var canRedo = false
    var undoDesc = ""
    var redoDesc = ""
    var dirty = false
    var playing = false
    var paused = false
    var recording = false
    var clipboard = false
    var tracks: [TrackState] = []

    var hasSelection: Bool { sel1 > sel0 }
    var anyTrackSelected: Bool { tracks.contains { $0.selected } }
}

struct ParamSpec: Codable, Hashable {
    var key: String
    var label: String
    var kind: String
    var min: Double
    var max: Double
    var `default`: Double
    var unit: String
    var choices: [String]
}

struct EffectSpec: Codable, Hashable, Identifiable {
    var id: String
    var name: String
    var category: String
    var group: String
    var params: [ParamSpec]
}

struct SpectrumData: Codable {
    var rate: Int
    var size: Int
    var db: [Float]
}

struct HistoryData: Codable {
    var index: Int
    var entries: [String]
}

struct AlertInfo: Identifiable {
    let id = UUID()
    var title: String
    var message: String
}

enum SheetKind: Identifiable {
    case effect(EffectSpec, [String: Double])
    case spectrum
    case history
    case rename(UInt64, String)

    var id: String {
        switch self {
        case .effect(let s, _): "effect-\(s.id)"
        case .spectrum: "spectrum"
        case .history: "history"
        case .rename(let id, _): "rename-\(id)"
        }
    }
}

// MARK: - App model

@MainActor
@Observable
final class AppModel {
    static let shared = AppModel()

    let engine = Engine()
    var state = ProjectState()
    var catalog: [EffectSpec] = []

    // View state
    var pxPerSec: Double = 86
    var hOffset: Double = 0
    var laneWidth: CGFloat = 800
    var laneMinXInWindow: CGFloat = 0
    var heights: [UInt64: CGFloat] = [:]
    var collapsed: Set<UInt64> = []

    // Transport
    var playhead: Double = 0
    var playing = false
    var paused = false
    var recording = false
    var recordStart = 0.0
    var recordedSecs = 0.0
    var meters: [Float] = [0, 0, 0, 0]
    var meterHold: [Float] = [0, 0, 0, 0]
    var loop = false

    // UI
    var alert: AlertInfo?
    var sheet: SheetKind?
    var fileURL: URL?
    var exportBits = 16
    /// Mask the exported audio with imperceptible tweaks (pitch/detune/gain)
    /// so AI copyright detectors see a varied fingerprint.
    var exportMask = true
    var spectrumSize = 4096
    var lastEffect: (EffectSpec, [String: Double])?
    /// The label whose text is being edited inline, if any.
    var editingLabel: LabelRef?
    /// The label last clicked (target of Delete Label), if any.
    var activeLabel: LabelRef?

    @ObservationIgnored private var timer: Timer?
    @ObservationIgnored private var monitors: [Any] = []

    static let defaultTrackHeight: CGFloat = 150
    static let labelTrackHeight: CGFloat = 64
    static let tcpWidth: CGFloat = 176
    static let vrulerWidth: CGFloat = 36

    private init() {
        refresh()
        catalog = (try? engine.query("catalog", as: [EffectSpec].self)) ?? []
        timer = Timer.scheduledTimer(withTimeInterval: 1.0 / 30.0, repeats: true) { _ in
            MainActor.assumeIsolated { AppModel.shared.tick() }
        }
        installMonitors()
    }

    // MARK: Engine plumbing

    func refresh() {
        if let s = try? engine.query("state", as: ProjectState.self) {
            state = s
        }
    }

    @discardableResult
    func run(_ name: String, _ args: [String: Any] = [:]) -> Bool {
        defer { refresh() }
        do {
            try engine.command(name, args)
            return true
        } catch {
            alert = AlertInfo(title: "Sonance", message: error.localizedDescription)
            return false
        }
    }

    // MARK: Geometry

    func x(for t: Double) -> CGFloat { CGFloat((t - hOffset) * pxPerSec) }
    func time(at x: CGFloat) -> Double { max(0, hOffset + Double(x) / pxPerSec) }
    var visibleSeconds: Double { Double(laneWidth) / pxPerSec }

    func height(of id: UInt64) -> CGFloat {
        if let h = heights[id] { return collapsed.contains(id) ? 44 : h }
        if state.tracks.first(where: { $0.id == id })?.isLabel == true { return Self.labelTrackHeight }
        return collapsed.contains(id) ? 44 : Self.defaultTrackHeight
    }

    // MARK: Transport

    private func tick() {
        let t = engine.transport()
        let wasActive = playing || recording
        if t.playing != playing { playing = t.playing }
        if t.paused != paused { paused = t.paused }
        if t.recording != recording { recording = t.recording }
        if playing || recording {
            playhead = t.position
            recordedSecs = t.recordedSeconds
            // Page-scroll to follow the playhead, like the original.
            if playhead > hOffset + visibleSeconds * 0.98 || playhead < hOffset {
                hOffset = max(0, playhead - visibleSeconds * 0.02)
            }
        }
        for i in 0..<4 {
            let v = t.meters[i]
            let decayed = meters[i] * 0.86
            let nv = max(v, decayed < 0.001 ? 0 : decayed)
            if nv != meters[i] { meters[i] = nv }
            let hold = max(meterHold[i] * 0.995, v)
            if abs(hold - meterHold[i]) > 0.0005 { meterHold[i] = hold < 0.001 ? 0 : hold }
        }
        if wasActive && !(playing || recording) {
            refresh()
        }
    }

    func togglePlay(loopOverride: Bool? = nil) {
        if playing || recording {
            stop()
            return
        }
        let s = state
        let t0 = s.sel0
        let t1 = s.hasSelection ? s.sel1 : 0
        let shouldLoop = (loopOverride ?? loop) && s.hasSelection
        run("play", ["t0": t0, "t1": t1, "loop": shouldLoop])
        playhead = t0
    }

    func play(from t: Double) {
        if playing { run("stop") }
        run("play", ["t0": t, "t1": 0, "loop": false])
        playhead = t
    }

    func stop() {
        run("stop")
        playing = false
        paused = false
        recording = false
    }

    func pause() { run("pause") }

    func record() {
        if recording { stop(); return }
        if playing { run("stop") }
        recordStart = state.sel0
        recordedSecs = 0
        if run("record", ["t0": recordStart]) {
            recording = true
            playhead = recordStart
        }
    }

    func skipToStart() {
        run("set_selection", ["t0": 0, "t1": 0])
        hOffset = 0
    }

    func skipToEnd() {
        let d = state.duration
        run("set_selection", ["t0": d, "t1": d])
        if d > hOffset + visibleSeconds { hOffset = max(0, d - visibleSeconds * 0.8) }
    }

    func moveCursor(by seconds: Double, extend: Bool) {
        if extend {
            run("set_selection", ["t0": state.sel0, "t1": max(state.sel0, state.sel1 + seconds)])
        } else {
            let t = max(0, (seconds < 0 ? state.sel0 : state.sel1) + (state.hasSelection ? 0 : seconds))
            run("set_selection", ["t0": t, "t1": t])
        }
    }

    // MARK: Zoom

    private func clampZoom(_ z: Double) -> Double {
        min(Double(state.rate) * 40, max(0.0005, z))
    }

    func zoom(by factor: Double, around anchorX: CGFloat? = nil) {
        let ax = anchorX ?? (state.sel0 >= hOffset && state.sel0 <= hOffset + visibleSeconds ? x(for: state.sel0) : laneWidth / 2)
        let t = time(at: ax)
        pxPerSec = clampZoom(pxPerSec * factor)
        hOffset = max(0, t - Double(ax) / pxPerSec)
    }

    func zoomIn() { zoom(by: 2) }
    func zoomOut() { zoom(by: 0.5) }
    func zoomNormal() { pxPerSec = 86; hOffset = max(0, min(hOffset, state.duration)) }

    func zoomFit() {
        let d = max(state.duration, 1)
        pxPerSec = clampZoom(Double(laneWidth) * 0.97 / d)
        hOffset = 0
    }

    func zoomSelection() {
        guard state.hasSelection else { return }
        let d = state.sel1 - state.sel0
        pxPerSec = clampZoom(Double(laneWidth) * 0.94 / d)
        hOffset = max(0, state.sel0 - d * 0.03)
    }

    // MARK: Editing passthroughs (honour text fields first)

    private var textFieldFocused: Bool {
        NSApp.keyWindow?.firstResponder is NSTextView
    }

    func edit(_ cmd: String, textSelector: Selector? = nil) {
        if textFieldFocused, let sel = textSelector {
            NSApp.sendAction(sel, to: nil, from: nil)
            return
        }
        run(cmd)
    }

    func undo() {
        if textFieldFocused { NSApp.sendAction(Selector(("undo:")), to: nil, from: nil); return }
        run("undo")
    }

    func redo() {
        if textFieldFocused { NSApp.sendAction(Selector(("redo:")), to: nil, from: nil); return }
        run("redo")
    }

    func selectTrack(_ id: UInt64, extend: Bool, toggle: Bool) {
        run("select_tracks", ["ids": [id], "exclusive": !extend, "toggle": toggle])
    }

    func setTrack(_ id: UInt64, _ values: [String: Any]) {
        var a = values
        a["id"] = id
        run("set_track", a)
    }

    // MARK: Effects

    func invoke(_ spec: EffectSpec) {
        switch spec.id {
        case "plot_spectrum":
            sheet = .spectrum
            return
        case "measure":
            measure()
            return
        case "find_clipping":
            findClipping()
            return
        case "analyze_chords":
            analyzeMusic(chords: true, beats: false)
            return
        case "beat_finder":
            analyzeMusic(chords: false, beats: true)
            return
        default: break
        }
        if spec.category == "effect" && !(state.hasSelection && state.anyTrackSelected) {
            alert = AlertInfo(title: "No Audio Selected", message: "Select the audio for \(spec.name.replacingOccurrences(of: "…", with: "")) to use (for example, Cmd+A to select all), then try again.")
            return
        }
        if spec.params.isEmpty {
            applyEffect(spec, [:])
            return
        }
        var values: [String: Double] = [:]
        for p in spec.params { values[p.key] = p.default }
        if spec.id == "amplify",
           let r = try? engine.query("selection_peak"),
           let obj = try? JSONSerialization.jsonObject(with: r) as? [String: Any],
           let peak = obj["peak"] as? Double, peak > 0 {
            values["gain_db"] = (-20 * log10(peak) * 1000).rounded() / 1000
        }
        if spec.category == "generate", state.hasSelection, values["duration"] != nil {
            values["duration"] = state.sel1 - state.sel0
        }
        sheet = .effect(spec, values)
    }

    func applyEffect(_ spec: EffectSpec, _ values: [String: Double]) {
        if run("effect", ["id": spec.id, "args": values]) {
            lastEffect = (spec, values)
        }
    }

    func repeatLastEffect() {
        guard let (spec, values) = lastEffect else { return }
        if spec.category == "effect" && !(state.hasSelection && state.anyTrackSelected) { return }
        applyEffect(spec, values)
    }

    func previewEffect(_ spec: EffectSpec, _ values: [String: Double]) {
        run("preview", ["id": spec.id, "args": values])
    }

    private func measure() {
        guard let d = try? engine.query("measure"),
              let rows = try? JSONSerialization.jsonObject(with: d) as? [[String: Any]], !rows.isEmpty else {
            alert = AlertInfo(title: "Measure", message: "Select some audio first.")
            return
        }
        let text = rows.map { r in
            String(format: "%@\n  Peak: %.2f dBFS   RMS: %.2f dBFS   DC offset: %.5f",
                   (r["track"] as? String) ?? "", (r["peak_db"] as? Double) ?? 0, (r["rms_db"] as? Double) ?? 0, (r["dc"] as? Double) ?? 0)
        }.joined(separator: "\n\n")
        alert = AlertInfo(title: "Selection Measurements", message: text)
    }

    /// Detect chords, key, tempo and/or beats; results go on new label tracks.
    private func analyzeMusic(chords: Bool, beats: Bool) {
        let r: [String: Any]
        do {
            r = try engine.commandObject("analyze_music", ["chords": chords, "beats": beats])
        } catch {
            alert = AlertInfo(title: "Analyze", message: error.localizedDescription)
            refresh()
            return
        }
        refresh()
        alert = AlertInfo(title: chords ? "Chords, Key and Tempo" : "Beat Finder", message: Self.musicSummary(r, chords: chords, beats: beats))
    }

    static func musicSummary(_ r: [String: Any], chords: Bool, beats: Bool) -> String {
        var lines: [String] = []
        if let key = r["key"] as? String {
            let conf = (r["key_confidence"] as? Double) ?? 0
            lines.append("Key: \(key)" + (conf < 0.25 ? " (uncertain)" : ""))
        } else {
            lines.append("Key: not found")
        }
        let tempo = (r["tempo"] as? Double) ?? 0
        lines.append(tempo > 0 ? String(format: "Tempo: %.0f BPM", tempo) : "Tempo: no steady beat found")
        if chords {
            let n = (r["chords"] as? Int) ?? 0
            lines.append(n > 0 ? "\(n) chord changes added to a new \"Chords\" label track." : "No chords found.")
        }
        if beats {
            let n = (r["beats"] as? Int) ?? 0
            lines.append(n > 0 ? "\(n) beats added to a new \"Beats\" label track." : "No beats found.")
        }
        lines.append(chords
            ? "\nAnalysis is automatic and can be wrong, especially for busy mixes or chords beyond major, minor and 7ths. Edit the labels to fix it."
            : "\nBeat finding is automatic and works best on music with a steady beat. Edit the labels to fix it.")
        return lines.joined(separator: "\n")
    }

    private func findClipping() {
        guard let d = try? engine.query("find_clipping"),
              let rows = try? JSONSerialization.jsonObject(with: d) as? [[String: Any]] else { return }
        if rows.isEmpty {
            alert = AlertInfo(title: "Find Clipping", message: "No clipping found in the selection.")
        } else {
            let list = rows.prefix(40).map { "\($0["track"] as? String ?? ""): \(Fmt.time(($0["time"] as? Double) ?? 0))" }
            alert = AlertInfo(title: "Find Clipping", message: "\(rows.count) clipped region(s):\n" + list.joined(separator: "\n") + (rows.count > 40 ? "\n…" : ""))
        }
    }

    // MARK: Files

    static var projectUTType: UTType { UTType(filenameExtension: "sonance") ?? .data }

    func confirmDiscard() -> Bool {
        guard state.dirty, !state.tracks.isEmpty else { return true }
        let a = NSAlert()
        a.messageText = "Save changes before closing?"
        a.informativeText = "If you don't save, your changes will be lost."
        a.addButton(withTitle: "Save")
        a.addButton(withTitle: "Don't Save")
        a.addButton(withTitle: "Cancel")
        switch a.runModal() {
        case .alertFirstButtonReturn: return save()
        case .alertSecondButtonReturn: return true
        default: return false
        }
    }

    func newProject() {
        guard confirmDiscard() else { return }
        run("new")
        fileURL = nil
        hOffset = 0
        pxPerSec = 86
    }

    func openDialog() {
        let p = NSOpenPanel()
        p.allowedContentTypes = [.audio, Self.projectUTType]
        p.allowsMultipleSelection = true
        guard p.runModal() == .OK else { return }
        open(urls: p.urls)
    }

    func open(urls: [URL]) {
        for url in urls {
            if url.pathExtension.lowercased() == "sonance" {
                guard confirmDiscard() else { return }
                if run("open", ["path": url.path]) {
                    fileURL = url
                    NSDocumentController.shared.noteNewRecentDocumentURL(url)
                    zoomFit()
                }
            } else {
                importAudio(url)
            }
        }
    }

    func importDialog() {
        let p = NSOpenPanel()
        p.allowedContentTypes = [.audio]
        p.allowsMultipleSelection = true
        p.message = "Select one or more audio files"
        guard p.runModal() == .OK else { return }
        p.urls.forEach(importAudio)
    }

    func importAudio(_ url: URL) {
        let wasEmpty = state.tracks.isEmpty
        if run("import", ["path": url.path]) {
            NSDocumentController.shared.noteNewRecentDocumentURL(url)
            if wasEmpty { zoomFit() }
        }
    }

    @discardableResult
    func save() -> Bool {
        guard let url = fileURL else { return saveAs() }
        return run("save", ["path": url.path])
    }

    @discardableResult
    func saveAs() -> Bool {
        let p = NSSavePanel()
        p.allowedContentTypes = [Self.projectUTType]
        p.nameFieldStringValue = fileURL?.lastPathComponent ?? "Untitled.sonance"
        guard p.runModal() == .OK, let url = p.url else { return false }
        if run("save", ["path": url.path]) {
            fileURL = url
            return true
        }
        return false
    }

    func export(selectionOnly: Bool) {
        if selectionOnly && !(state.hasSelection && state.anyTrackSelected) {
            alert = AlertInfo(title: "Export Selected Audio", message: "Select some audio to export first.")
            return
        }
        let p = NSSavePanel()
        p.allowedContentTypes = [.wav]
        p.title = selectionOnly ? "Export Selected Audio" : "Export Audio"
        p.nameFieldStringValue = (fileURL?.deletingPathExtension().lastPathComponent ?? state.tracks.first?.name ?? "untitled") + ".wav"
        let host = NSHostingView(rootView: ExportOptions().environment(self))
        host.frame = NSRect(x: 0, y: 0, width: 360, height: 72)
        p.accessoryView = host
        guard p.runModal() == .OK, let url = p.url else { return }
        run("export", ["path": url.path, "bits": exportBits, "selection": selectionOnly, "mask": exportMask])
    }

    var windowTitle: String {
        (fileURL?.deletingPathExtension().lastPathComponent ?? "Untitled") + (state.dirty && !state.tracks.isEmpty ? " — Edited" : "")
    }

    // MARK: Keyboard and scroll wheel

    private func installMonitors() {
        // Local event monitors always run on the main thread.
        let key = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { ev in
            nonisolated(unsafe) let ev = ev
            let handled = MainActor.assumeIsolated { AppModel.shared.handleKey(ev) }
            return handled ? nil : ev
        }
        let wheel = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { ev in
            nonisolated(unsafe) let ev = ev
            let handled = MainActor.assumeIsolated { AppModel.shared.handleWheel(ev) }
            return handled ? nil : ev
        }
        monitors = [key as Any, wheel as Any]
    }

    private func handleKey(_ ev: NSEvent) -> Bool {
        if textFieldFocused || sheet != nil { return false }
        if NSApp.keyWindow?.attachedSheet != nil { return false }
        let mods = ev.modifierFlags.intersection([.command, .option, .control])
        guard mods.isEmpty else { return false }
        let shift = ev.modifierFlags.contains(.shift)
        switch ev.keyCode {
        case 49: togglePlay(loopOverride: shift ? true : nil); return true // space
        case 51, 117: // backspace / forward delete
            if let l = activeLabel, label(l) != nil { deleteLabel(l) } else { edit("delete") }
            return true
        case 115: skipToStart(); return true // home
        case 119: skipToEnd(); return true // end
        case 123: moveCursor(by: -max(1 / pxPerSec * 5, 0.0001), extend: false); return true // left
        case 124: moveCursor(by: max(1 / pxPerSec * 5, 0.0001), extend: shift); return true // right
        case 53: if playing || recording { stop() } else { run("set_selection", ["t0": state.sel0, "t1": state.sel0]) }; return true // esc
        default: break
        }
        switch ev.charactersIgnoringModifiers?.lowercased() {
        case "r": record(); return true
        case "p": pause(); return true
        case "x": togglePlay(); return true
        case "l": loop.toggle(); return true
        case "j": run("set_selection", ["t0": 0, "t1": shift ? state.sel1 : 0]); return true
        case "k": run("set_selection", ["t0": shift ? state.sel0 : state.duration, "t1": state.duration]); return true
        default: return false
        }
    }

    private func handleWheel(_ ev: NSEvent) -> Bool {
        guard let win = ev.window, win == NSApp.mainWindow || win == NSApp.keyWindow, sheet == nil else { return false }
        let mx = ev.locationInWindow.x - laneMinXInWindow
        guard mx >= 0 else { return false }
        if ev.modifierFlags.contains(.command) || ev.modifierFlags.contains(.control) {
            let dy = ev.hasPreciseScrollingDeltas ? ev.scrollingDeltaY / 30 : ev.scrollingDeltaY
            zoom(by: pow(1.15, Double(dy)), around: mx)
            return true
        }
        var dx = ev.scrollingDeltaX
        if ev.modifierFlags.contains(.shift) && dx == 0 { dx = ev.scrollingDeltaY }
        if abs(dx) > abs(ev.scrollingDeltaY) || ev.modifierFlags.contains(.shift) {
            let px = ev.hasPreciseScrollingDeltas ? dx : dx * 20
            hOffset = max(0, hOffset - Double(px) / pxPerSec)
            return true
        }
        return false
    }
}

// MARK: - Formatting

enum Fmt {
    static func time(_ t: Double) -> String {
        let t = max(0, t)
        let h = Int(t / 3600)
        let m = Int(t.truncatingRemainder(dividingBy: 3600) / 60)
        let s = t.truncatingRemainder(dividingBy: 60)
        return String(format: "%02d h %02d m %06.3f s", h, m, s)
    }

    static func short(_ t: Double) -> String {
        let t = max(0, t)
        let m = Int(t / 60)
        let s = t.truncatingRemainder(dividingBy: 60)
        return String(format: "%d:%06.3f", m, s)
    }

    /// Parses "1:02.5", "00 h 01 m 02.500 s", "62.5" etc. into seconds.
    static func parse(_ s: String) -> Double? {
        let cleaned = s.replacingOccurrences(of: "h", with: ":").replacingOccurrences(of: "m", with: ":")
            .replacingOccurrences(of: "s", with: "").replacingOccurrences(of: " ", with: "")
        let parts = cleaned.split(separator: ":").map(String.init)
        var total = 0.0
        for p in parts {
            guard let v = Double(p) else { return nil }
            total = total * 60 + v
        }
        return parts.isEmpty ? nil : total
    }
}
