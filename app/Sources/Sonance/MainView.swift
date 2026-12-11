import SwiftUI
import UniformTypeIdentifiers

enum Theme {
    /// A colour that follows light and dark mode.
    static func adaptive(light: NSColor, dark: NSColor) -> Color {
        Color(nsColor: NSColor(name: nil) { $0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light })
    }
    static func gray(_ l: CGFloat, _ d: CGFloat) -> Color {
        adaptive(light: NSColor(white: l, alpha: 1), dark: NSColor(white: d, alpha: 1))
    }

    static let chrome = Color(nsColor: .windowBackgroundColor)
    static let laneEmpty = gray(0.955, 0.115)
    static let laneEmptySelected = gray(0.915, 0.155)
    static let tcp = Color(nsColor: .controlBackgroundColor)
    static let tcpSelected = Color.accentColor.opacity(0.14)
    static let cursor = Color.primary.opacity(0.85)
    static let playhead = Color.primary
    static let separator = Color(nsColor: .separatorColor)

    /// Region colours, one per track, like GarageBand and Logic.
    static let palette: [NSColor] = [.systemBlue, .systemPurple, .systemGreen, .systemOrange, .systemPink, .systemTeal, .systemIndigo, .systemRed]
    static func trackNSColor(_ index: Int) -> NSColor { palette[((index % palette.count) + palette.count) % palette.count] }
    static func track(_ index: Int) -> Color { Color(nsColor: trackNSColor(index)) }

    // Used by the spectrum plot.
    static let wave = Color.accentColor
    static let waveRms = Color.accentColor.opacity(0.6)

    static let labelLane = gray(0.94, 0.13)
    static let labelLaneSelected = gray(0.90, 0.17)
    static let labelLine = gray(0.35, 0.70)
    static let labelTag = adaptive(light: NSColor(calibratedRed: 1, green: 0.96, blue: 0.78, alpha: 1), dark: NSColor(calibratedRed: 0.36, green: 0.31, blue: 0.10, alpha: 1))
    static let labelTagSelected = Color(nsColor: .systemYellow)
}

struct MainView: View {
    /// Takes keyboard focus off any text field in the main window.
    static func releaseFocus() {
        DispatchQueue.main.async {
            guard let w = NSApp.keyWindow ?? NSApp.mainWindow, w.attachedSheet == nil else { return }
            w.makeFirstResponder(nil)
        }
    }

    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        VStack(spacing: 0) {
            GeometryReader { geo in
                let laneW = max(100, geo.size.width - AppModel.tcpWidth - AppModel.vrulerWidth)
                VStack(spacing: 0) {
                    HStack(spacing: 0) {
                        TimelineCorner()
                            .frame(width: AppModel.tcpWidth + AppModel.vrulerWidth, height: 28)
                        RulerView()
                            .frame(width: laneW, height: 28)
                    }
                    Divider()
                    TracksArea(laneWidth: laneW)
                    HScroller()
                        .frame(height: 14)
                        .padding(.leading, AppModel.tcpWidth + AppModel.vrulerWidth)
                }
                .onAppear { model.laneWidth = laneW }
                .onChange(of: laneW) { _, w in model.laneWidth = w }
            }
            Divider()
            SelectionBar()
        }
        .background(Theme.chrome)
        .toolbar { MainToolbar(model: model) }
        .onAppear { Self.releaseFocus() }
        // When a dialog closes, AppKit hands focus to the first text field (the
        // selection time). Release it so Space, Undo and other keys reach the project.
        .onChange(of: model.alert == nil) { _, closed in if closed { Self.releaseFocus() } }
        .onChange(of: model.sheet == nil) { _, closed in if closed { Self.releaseFocus() } }
        .navigationTitle(model.windowTitle)
        .dropDestination(for: URL.self) { urls, _ in
            model.open(urls: urls)
            return true
        }
        .alert(item: $model.alert) { a in
            Alert(title: Text(a.title), message: Text(a.message))
        }
        .sheet(item: $model.sheet) { kind in
            switch kind {
            case .effect(let spec, let values): EffectDialog(spec: spec, values: values)
            case .spectrum: SpectrumView()
            case .history: HistoryView()
            case .rename(let id, let name): RenameView(id: id, name: name)
            case .export(let range): ExportDialog(range: range)
            }
        }
    }
}

struct TimelineCorner: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        HStack {
            Text("Timeline")
                .font(.caption)
                .foregroundStyle(.secondary)
                .padding(.leading, 8)
            Spacer()
        }
        .background(Theme.tcp)
    }
}

struct StatusBar: View {
    @Environment(AppModel.self) private var model
    var body: some View {
        HStack {
            Text(model.recording ? "Recording." : model.paused ? "Paused." : model.playing ? "Playing." : "Stopped.")
            Spacer()
            Text("Actual Rate: \(model.state.rate)")
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .padding(.horizontal, 8)
        .padding(.vertical, 3)
        .background(Theme.tcp)
    }
}

/// Horizontal scroller for the timeline.
struct HScroller: View {
    @Environment(AppModel.self) private var model
    @State private var dragStart: Double?

    var body: some View {
        GeometryReader { geo in
            let total = max(model.state.duration * 1.1, model.hOffset + model.visibleSeconds, model.visibleSeconds)
            let w = geo.size.width
            let thumbW = max(24, w * CGFloat(model.visibleSeconds / total))
            let thumbX = (w - thumbW) * CGFloat(model.hOffset / max(0.0001, total - model.visibleSeconds))
            ZStack(alignment: .leading) {
                Rectangle().fill(Color.gray.opacity(0.12))
                Capsule()
                    .fill(Color.gray.opacity(0.55))
                    .frame(width: thumbW, height: 8)
                    .offset(x: min(max(0, thumbX), w - thumbW))
            }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { g in
                if dragStart == nil { dragStart = model.hOffset }
                let dt = Double(g.translation.width / max(1, w - thumbW)) * (total - model.visibleSeconds)
                model.hOffset = max(0, (dragStart ?? 0) + dt)
            }.onEnded { _ in dragStart = nil })
        }
    }
}
