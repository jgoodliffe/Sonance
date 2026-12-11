import AppKit
import SwiftUI

/// The window toolbar: transport on the left, the time display in the middle,
/// editing, zoom and meters on the right (like Logic Pro's control bar).
struct MainToolbar: ToolbarContent {
    let model: AppModel

    /// Toolbars draw symbols as templates (grey); a non-template image keeps the red.
    static func recordIcon(filled: Bool) -> NSImage {
        let cfg = NSImage.SymbolConfiguration(pointSize: 15, weight: .regular).applying(.init(paletteColors: [.systemRed]))
        let img = NSImage(systemSymbolName: filled ? "record.circle.fill" : "record.circle", accessibilityDescription: "Record")?
            .withSymbolConfiguration(cfg) ?? NSImage()
        img.isTemplate = false
        return img
    }

    var body: some ToolbarContent {
        ToolbarItem(placement: .navigation) {
            ControlGroup {
                Button { model.skipToStart() } label: { Label("Skip to Start", systemImage: "backward.end.fill") }
                    .help("Skip to Start (Home)")
                Button {
                    if model.playing || model.paused { model.pause() } else { model.togglePlay() }
                } label: {
                    Label(model.playing && !model.paused ? "Pause" : "Play",
                          systemImage: model.playing && !model.paused ? "pause.fill" : "play.fill")
                }
                .help("Play (Space), Pause (P)")
                Button { model.stop() } label: { Label("Stop", systemImage: "stop.fill") }
                    .help("Stop")
                Button { model.record() } label: {
                    Label {
                        Text("Record")
                    } icon: {
                        Image(nsImage: Self.recordIcon(filled: model.recording))
                    }
                }
                .help("Record (R)")
                Button { model.skipToEnd() } label: { Label("Skip to End", systemImage: "forward.end.fill") }
                    .help("Skip to End (End)")
            }
            .controlGroupStyle(.navigation)
        }
        ToolbarItem(placement: .navigation) {
            Toggle(isOn: Binding(get: { model.loop }, set: { model.loop = $0 })) {
                Label("Loop", systemImage: "repeat")
            }
            .toggleStyle(.button)
            .help("Enable Looping (L)")
        }

        ToolbarItem(placement: .principal) {
            TimeDisplay()
        }

        ToolbarItem(placement: .primaryAction) {
            ControlGroup {
                Button { model.undo() } label: { Label("Undo", systemImage: "arrow.uturn.backward") }
                    .disabled(!model.state.canUndo).help("Undo (⌘Z)")
                Button { model.redo() } label: { Label("Redo", systemImage: "arrow.uturn.forward") }
                    .disabled(!model.state.canRedo).help("Redo (⇧⌘Z)")
            }
        }
        ToolbarItem(placement: .primaryAction) {
            ControlGroup {
                Button { model.zoomOut() } label: { Label("Zoom Out", systemImage: "minus.magnifyingglass") }.help("Zoom Out (⌘3)")
                Button { model.zoomIn() } label: { Label("Zoom In", systemImage: "plus.magnifyingglass") }.help("Zoom In (⌘1)")
                Button { model.zoomFit() } label: { Label("Fit Project", systemImage: "arrow.left.and.right") }.help("Fit project to width (⌘F)")
            }
        }
        ToolbarItem(placement: .primaryAction) {
            VStack(alignment: .leading, spacing: 3) {
                MeterBar(symbol: "mic.fill", l: model.meters[2], r: model.meters[3], holdL: model.meterHold[2], holdR: model.meterHold[3])
                MeterBar(symbol: "speaker.wave.2.fill", l: model.meters[0], r: model.meters[1], holdL: model.meterHold[0], holdR: model.meterHold[1])
            }
            .frame(width: 150)
            .help("Recording and playback levels")
        }
    }
}

/// Large time display in the toolbar. Click the time to switch between
/// elapsed time and a countdown to the end of the selection or project.
struct TimeDisplay: View {
    @Environment(AppModel.self) private var model
    @AppStorage("timeDisplayCountdown") private var countdown = false

    static func lcd(_ t: Double) -> String {
        let t = max(0, t)
        let ms = Int((t * 1000).rounded())
        return String(format: "%02d:%02d:%02d.%03d", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
    }

    var body: some View {
        let s = model.state
        let active = model.playing || model.recording
        let pos = model.recording ? model.recordedSecs : (active ? model.playhead : s.sel0)
        let end = s.hasSelection && pos <= s.sel1 ? s.sel1 : s.duration
        let showCountdown = countdown && !model.recording
        let value = showCountdown ? max(0, end - pos) : pos
        let status = model.recording ? "RECORDING" : model.paused ? "PAUSED" : model.playing ? "PLAYING" : "STOPPED"
        let statusColor: Color = model.recording ? .red : model.playing && !model.paused ? .green : .secondary

        HStack(spacing: 14) {
            Button { countdown.toggle() } label: {
                VStack(spacing: 0) {
                    Text((showCountdown ? "−" : " ") + Self.lcd(value))
                        .font(.system(size: 24, weight: .medium, design: .rounded).monospacedDigit())
                        .foregroundStyle(model.recording ? Color.red : Color.primary)
                        .contentTransition(.numericText())
                    HStack(spacing: 5) {
                        Circle().fill(statusColor).frame(width: 6, height: 6)
                        Text(status)
                        Text("·")
                        Text(showCountdown ? "REMAINING" : "POSITION")
                    }
                    .font(.system(size: 9, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .tracking(0.6)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .help(countdown ? "Showing time remaining. Click to show position." : "Showing position. Click to count down to the end.")

            Divider().frame(height: 30)

            Grid(alignment: .leading, horizontalSpacing: 6, verticalSpacing: 1) {
                GridRow {
                    Text("START").foregroundStyle(.secondary)
                    Text(Self.lcd(s.sel0))
                }
                GridRow {
                    Text("LENGTH").foregroundStyle(.secondary)
                    Text(Self.lcd(s.sel1 - s.sel0))
                }
            }
            .font(.system(size: 10, weight: .medium).monospacedDigit())
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 3)
        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(.quaternary.opacity(0.6)))
        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(Theme.separator.opacity(0.6)))
        .fixedSize()
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Time display")
    }
}

/// Horizontal peak meter, -60 dB .. 0 dB.
struct MeterBar: View {
    var symbol: String
    var l: Float
    var r: Float
    var holdL: Float
    var holdR: Float

    private func frac(_ v: Float) -> CGFloat {
        guard v > 0 else { return 0 }
        let db = 20 * log10(Double(v))
        return CGFloat(min(1, max(0, (db + 60) / 60)))
    }

    var body: some View {
        HStack(spacing: 4) {
            Image(systemName: symbol).font(.system(size: 9)).frame(width: 14)
            Canvas { ctx, size in
                let h = (size.height - 1) / 2
                for (i, (v, hold)) in [(l, holdL), (r, holdR)].enumerated() {
                    let y = CGFloat(i) * (h + 1)
                    ctx.fill(Path(CGRect(x: 0, y: y, width: size.width, height: h)), with: .color(.black.opacity(0.12)))
                    let w = size.width * frac(v)
                    let grad = Gradient(stops: [.init(color: .green, location: 0), .init(color: .yellow, location: 0.8), .init(color: .red, location: 1)])
                    var c = ctx
                    c.clip(to: Path(CGRect(x: 0, y: y, width: w, height: h)))
                    c.fill(Path(CGRect(x: 0, y: y, width: size.width, height: h)),
                           with: .linearGradient(grad, startPoint: .zero, endPoint: CGPoint(x: size.width, y: 0)))
                    let hx = size.width * frac(hold)
                    if hx > 1 {
                        ctx.fill(Path(CGRect(x: hx - 1, y: y, width: 2, height: h)), with: .color(hold >= 0.999 ? .red : .primary.opacity(0.6)))
                    }
                }
            }
            .frame(height: 11)
            .overlay(alignment: .bottomTrailing) { EmptyView() }
        }
    }
}

// MARK: - Bottom selection toolbar

struct SelectionBar: View {
    @Environment(AppModel.self) private var model
    @State private var showLength = false

    private let rates = [8000, 11025, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 176400, 192000]

    var body: some View {
        HStack(spacing: 12) {
            Picker("Rate", selection: Binding(get: { model.state.rate }, set: { model.run("set_rate", ["rate": $0]) })) {
                ForEach(rates, id: \.self) { Text("\($0) Hz").tag($0) }
            }
            .frame(width: 140)
            .help("Project Rate")
            Divider().frame(height: 18)
            Picker("Selection", selection: $showLength) {
                Text("Start – End").tag(false)
                Text("Start + Length").tag(true)
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .frame(width: 180)
            TimeField(value: model.state.sel0) { v in
                let len = model.state.sel1 - model.state.sel0
                model.run("set_selection", ["t0": v, "t1": showLength ? v + len : max(v, model.state.sel1)])
            }
            TimeField(value: showLength ? model.state.sel1 - model.state.sel0 : model.state.sel1) { v in
                model.run("set_selection", ["t0": model.state.sel0, "t1": showLength ? model.state.sel0 + v : v])
            }
            Spacer()
            Text(model.recording ? "Recording" : model.paused ? "Paused" : model.playing ? "Playing" : "Stopped")
                .foregroundStyle(.secondary)
        }
        .controlSize(.small)
        .font(.system(size: 11))
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(.bar)
    }
}

struct TimeField: View {
    var value: Double
    var commit: (Double) -> Void
    @State private var text = ""
    @State private var edited = false
    @FocusState private var focused: Bool

    var body: some View {
        // Shows the live value until the user types; then shows what they typed.
        TextField("", text: Binding(
            get: { edited ? text : Fmt.time(value) },
            set: { v in
                if v != Fmt.time(value) || edited { text = v; edited = true }
            }))
            .font(.system(size: 11).monospacedDigit())
            .frame(width: 140)
            .textFieldStyle(.roundedBorder)
            .focused($focused)
            .onChange(of: focused) { _, f in if !f { edited = false } }
            .onSubmit {
                if edited, let v = Fmt.parse(text) { commit(v) }
                edited = false
                focused = false
            }
    }
}

struct ExportOptions: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        HStack {
            Text("Encoding:")
            Picker("", selection: Binding(get: { model.exportBits }, set: { model.exportBits = $0 })) {
                Text("Signed 16-bit PCM").tag(16)
                Text("Signed 24-bit PCM").tag(24)
                Text("32-bit float").tag(32)
            }
            .labelsHidden()
            .frame(width: 200)
            Toggle("Mask (AI-detector fingerprint)", isOn: Binding(get: { model.exportMask }, set: { model.exportMask = $0 }))
        }
        .padding(8)
    }
}
