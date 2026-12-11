import SwiftUI

struct TopToolbar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        HStack(spacing: 14) {
            ToolbarGroup {
                TransportButton(symbol: "pause.fill", help: "Pause (P)", active: model.paused) { model.pause() }
                TransportButton(symbol: "play.fill", help: "Play (Space) / Loop Play (Shift+Space)", active: model.playing && !model.recording, tint: .green) { model.togglePlay() }
                TransportButton(symbol: "stop.fill", help: "Stop") { model.stop() }
                TransportButton(symbol: "backward.end.fill", help: "Skip to Start (Home)") { model.skipToStart() }
                TransportButton(symbol: "forward.end.fill", help: "Skip to End (End)") { model.skipToEnd() }
                TransportButton(symbol: "circle.fill", help: "Record (R)", active: model.recording, tint: .red) { model.record() }
                TransportButton(symbol: "repeat", help: "Enable Looping (L)", active: model.loop, tint: .blue) { model.loop.toggle() }
            }
            ToolbarGroup {
                SmallButton(symbol: "scissors", help: "Cut") { model.edit("cut") }
                SmallButton(symbol: "doc.on.doc", help: "Copy") { model.edit("copy") }
                SmallButton(symbol: "doc.on.clipboard", help: "Paste") { model.edit("paste") }
                SmallButton(symbol: "arrow.left.and.right.square", help: "Trim audio outside selection") { model.edit("trim") }
                SmallButton(symbol: "speaker.slash", help: "Silence audio selection") { model.edit("silence") }
            }
            ToolbarGroup {
                SmallButton(symbol: "arrow.uturn.backward", help: "Undo", enabled: model.state.canUndo) { model.undo() }
                SmallButton(symbol: "arrow.uturn.forward", help: "Redo", enabled: model.state.canRedo) { model.redo() }
            }
            ToolbarGroup {
                SmallButton(symbol: "plus.magnifyingglass", help: "Zoom In (⌘1)") { model.zoomIn() }
                SmallButton(symbol: "minus.magnifyingglass", help: "Zoom Out (⌘3)") { model.zoomOut() }
                SmallButton(symbol: "arrow.up.left.and.down.right.magnifyingglass", help: "Fit selection to width (⌘E)") { model.zoomSelection() }
                SmallButton(symbol: "arrow.left.and.right", help: "Fit project to width (⌘F)") { model.zoomFit() }
            }
            Spacer(minLength: 8)
            VStack(alignment: .leading, spacing: 3) {
                MeterBar(symbol: "mic.fill", l: model.meters[2], r: model.meters[3], holdL: model.meterHold[2], holdR: model.meterHold[3])
                MeterBar(symbol: "speaker.wave.2.fill", l: model.meters[0], r: model.meters[1], holdL: model.meterHold[0], holdR: model.meterHold[1])
            }
            .frame(width: 300)
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
    }
}

struct ToolbarGroup<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        HStack(spacing: 3) { content }
            .padding(3)
            .background(RoundedRectangle(cornerRadius: 7).fill(Color.primary.opacity(0.05)))
    }
}

struct TransportButton: View {
    var symbol: String
    var help: String
    var active = false
    var tint: Color = .primary
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 15, weight: .semibold))
                .foregroundStyle(symbol == "circle.fill" ? Color.red : (active ? tint : Color.primary.opacity(0.85)))
                .frame(width: 34, height: 30)
                .background(RoundedRectangle(cornerRadius: 6).fill(active ? tint.opacity(0.18) : Color.primary.opacity(0.06)))
        }
        .buttonStyle(.plain)
        .help(help)
        .accessibilityLabel(help.components(separatedBy: " (").first ?? help)
    }
}

struct SmallButton: View {
    var symbol: String
    var help: String
    var enabled = true
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 12))
                .frame(width: 26, height: 26)
                .contentShape(Rectangle())
        }
        .buttonStyle(.borderless)
        .disabled(!enabled)
        .help(help)
        .accessibilityLabel(help.components(separatedBy: " (").first ?? help)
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
        HStack(spacing: 16) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Project Rate (Hz)").font(.caption2).foregroundStyle(.secondary)
                Picker("", selection: Binding(get: { model.state.rate }, set: { model.run("set_rate", ["rate": $0]) })) {
                    ForEach(rates, id: \.self) { Text("\($0)").tag($0) }
                }
                .labelsHidden()
                .frame(width: 100)
            }
            Divider().frame(height: 30)
            VStack(alignment: .leading, spacing: 2) {
                Picker("", selection: $showLength) {
                    Text("Start and End of Selection").tag(false)
                    Text("Start and Length of Selection").tag(true)
                }
                .labelsHidden()
                .controlSize(.mini)
                .frame(width: 210)
                HStack(spacing: 6) {
                    TimeField(value: model.state.sel0) { v in
                        let len = model.state.sel1 - model.state.sel0
                        model.run("set_selection", ["t0": v, "t1": showLength ? v + len : max(v, model.state.sel1)])
                    }
                    TimeField(value: showLength ? model.state.sel1 - model.state.sel0 : model.state.sel1) { v in
                        model.run("set_selection", ["t0": model.state.sel0, "t1": showLength ? model.state.sel0 + v : v])
                    }
                }
            }
            Divider().frame(height: 30)
            VStack(alignment: .leading, spacing: 2) {
                Text("Audio Position").font(.caption2).foregroundStyle(.secondary)
                Text(Fmt.time(model.playing || model.recording ? model.playhead : model.state.sel0))
                    .font(.system(.body, design: .monospaced))
                    .padding(.horizontal, 6).padding(.vertical, 2)
                    .background(RoundedRectangle(cornerRadius: 4).fill(Color.black.opacity(0.75)))
                    .foregroundStyle(Color.green)
            }
            Spacer()
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 5)
    }
}

struct TimeField: View {
    var value: Double
    var commit: (Double) -> Void
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        TextField("", text: $text)
            .font(.system(.body, design: .monospaced))
            .frame(width: 160)
            .textFieldStyle(.roundedBorder)
            .focused($focused)
            .onAppear { text = Fmt.time(value) }
            .onChange(of: value) { _, v in if !focused { text = Fmt.time(v) } }
            .onSubmit {
                if let v = Fmt.parse(text) { commit(v) }
                text = Fmt.time(value)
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
        }
        .padding(8)
    }
}
