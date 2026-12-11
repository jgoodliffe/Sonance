import SwiftUI
import UniformTypeIdentifiers

enum Theme {
    static let chrome = Color(nsColor: .windowBackgroundColor)
    static let laneEmpty = Color(red: 0.74, green: 0.74, blue: 0.77)
    static let laneEmptySelected = Color(red: 0.82, green: 0.82, blue: 0.86)
    static let clipBg = Color(red: 0.90, green: 0.90, blue: 0.94)
    static let clipBgSelected = Color.white
    static let clipHeader = Color(red: 0.62, green: 0.66, blue: 0.86)
    static let clipHeaderSelected = Color(red: 0.42, green: 0.48, blue: 0.82)
    static let wave = Color(red: 0.20, green: 0.22, blue: 0.80)
    static let waveRms = Color(red: 0.42, green: 0.46, blue: 0.95)
    static let tcp = Color(nsColor: .controlBackgroundColor)
    static let tcpSelected = Color(nsColor: .selectedContentBackgroundColor).opacity(0.18)
    static let playhead = Color(red: 0.10, green: 0.62, blue: 0.24)
    static let cursor = Color.black
    static let labelLane = Color(red: 0.80, green: 0.80, blue: 0.83)
    static let labelLaneSelected = Color(red: 0.86, green: 0.86, blue: 0.90)
    static let labelLine = Color(red: 0.25, green: 0.25, blue: 0.30)
    static let labelTag = Color(red: 1.0, green: 1.0, blue: 0.86)
    static let labelTagSelected = Color(red: 1.0, green: 0.92, blue: 0.55)
}

struct MainView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        VStack(spacing: 0) {
            TopToolbar()
            Divider()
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
            StatusBar()
        }
        .background(Theme.chrome)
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
