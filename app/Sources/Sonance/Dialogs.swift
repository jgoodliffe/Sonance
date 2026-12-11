import SwiftUI

/// Generic parameter dialog, built entirely from the core's effect catalog.
struct EffectDialog: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    var spec: EffectSpec
    @State var values: [String: Double]

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(spec.name.replacingOccurrences(of: "…", with: "")).font(.headline)
            Form {
                ForEach(spec.params, id: \.key) { p in row(p) }
            }
            .formStyle(.grouped)
            .frame(minHeight: CGFloat(spec.params.count) * 44 + 20)
            HStack {
                if spec.category == "effect" {
                    Button("Preview") { model.previewEffect(spec, values) }
                }
                Button("Defaults") { for p in spec.params { values[p.key] = p.default } }
                Spacer()
                Button("Cancel", role: .cancel) {
                    model.stop()
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)
                Button("Apply") {
                    if model.playing { model.stop() }
                    model.applyEffect(spec, values)
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(18)
        .frame(width: 460)
    }

    private func binding(_ key: String) -> Binding<Double> {
        Binding(get: { values[key] ?? 0 }, set: { values[key] = $0 })
    }

    @ViewBuilder
    private func row(_ p: ParamSpec) -> some View {
        switch p.kind {
        case "choice":
            Picker(p.label, selection: Binding(get: { Int(values[p.key] ?? 0) }, set: { values[p.key] = Double($0) })) {
                ForEach(Array(p.choices.enumerated()), id: \.offset) { i, c in Text(c).tag(i) }
            }
        case "bool":
            Toggle(p.label, isOn: Binding(get: { (values[p.key] ?? 0) != 0 }, set: { values[p.key] = $0 ? 1 : 0 }))
        case "int":
            Stepper(value: binding(p.key), in: p.min...p.max, step: 1) {
                HStack {
                    Text(p.label)
                    Spacer()
                    TextField("", value: binding(p.key), format: .number.precision(.fractionLength(0)))
                        .frame(width: 70).multilineTextAlignment(.trailing)
                }
            }
        default:
            if p.key == "duration" {
                LabeledContent(p.label) {
                    TimeField(value: values[p.key] ?? 0) { values[p.key] = min(p.max, max(p.min, $0)) }
                }
            } else {
                LabeledContent(p.label) {
                    HStack(spacing: 6) {
                        Slider(value: binding(p.key), in: p.min...p.max)
                            .frame(minWidth: 120)
                        TextField("", value: binding(p.key), format: .number.precision(.fractionLength(0...3)))
                            .frame(width: 70).multilineTextAlignment(.trailing)
                        Text(p.unit).foregroundStyle(.secondary).frame(width: 24, alignment: .leading)
                    }
                }
            }
        }
    }
}

/// Frequency analysis window ("Plot Spectrum").
struct SpectrumView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var data: SpectrumData?
    @State private var error: String?
    @State private var size = 4096
    @State private var hover: CGPoint?

    private func load() {
        do {
            data = try model.engine.query("spectrum", ["size": size], as: SpectrumData.self)
            error = nil
        } catch {
            self.error = error.localizedDescription
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Frequency Analysis").font(.headline)
            Group {
                if let data {
                    plot(data)
                } else {
                    Text(error ?? "Analyzing…").foregroundStyle(.secondary).frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .frame(height: 320)
            HStack {
                Picker("Size", selection: $size) {
                    ForEach([256, 512, 1024, 2048, 4096, 8192, 16384, 32768, 65536], id: \.self) { Text("\($0)").tag($0) }
                }
                .frame(width: 160)
                .onChange(of: size) { _, _ in load() }
                Text("Hann window, log frequency").foregroundStyle(.secondary).font(.caption)
                Spacer()
                Button("Close") { dismiss() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(18)
        .frame(width: 720)
        .onAppear(perform: load)
    }

    private func plot(_ d: SpectrumData) -> some View {
        let nyq = Double(d.rate) / 2
        let fMin = 20.0, fMax = nyq
        let dbMin: Float = -100, dbMax: Float = 0
        return Canvas { ctx, size in
            let left: CGFloat = 40, bottom: CGFloat = 20
            let w = size.width - left - 6, h = size.height - bottom - 6
            ctx.fill(Path(CGRect(x: left, y: 6, width: w, height: h)), with: .color(.white))
            func xf(_ f: Double) -> CGFloat { left + w * CGFloat(log10(f / fMin) / log10(fMax / fMin)) }
            func yd(_ db: Float) -> CGFloat { 6 + h * CGFloat((dbMax - db) / (dbMax - dbMin)) }
            for db in stride(from: dbMin, through: dbMax, by: 10) {
                ctx.fill(Path(CGRect(x: left, y: yd(db), width: w, height: 0.5)), with: .color(.gray.opacity(0.3)))
                ctx.draw(Text("\(Int(db)) dB").font(.system(size: 9)), at: CGPoint(x: left - 4, y: yd(db)), anchor: .trailing)
            }
            for f in [20.0, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000] where f <= fMax {
                ctx.fill(Path(CGRect(x: xf(f), y: 6, width: 0.5, height: h)), with: .color(.gray.opacity(0.3)))
                ctx.draw(Text(f >= 1000 ? "\(Int(f / 1000))k" : "\(Int(f))").font(.system(size: 9)), at: CGPoint(x: xf(f), y: size.height - 10))
            }
            var path = Path()
            var started = false
            for (k, v) in d.db.enumerated() where k > 0 {
                let f = Double(k) * Double(d.rate) / Double(d.size)
                guard f >= fMin else { continue }
                let p = CGPoint(x: xf(f), y: yd(max(dbMin, min(dbMax, v))))
                if started { path.addLine(to: p) } else { path.move(to: p); started = true }
            }
            var fill = path
            fill.addLine(to: CGPoint(x: left + w, y: 6 + h))
            fill.addLine(to: CGPoint(x: left, y: 6 + h))
            ctx.fill(fill, with: .color(Color.accentColor.opacity(0.2)))
            ctx.stroke(path, with: .color(Theme.wave), lineWidth: 1)
            if let hp = hover, hp.x > left {
                let f = fMin * pow(fMax / fMin, Double((hp.x - left) / w))
                let k = min(d.db.count - 1, max(0, Int((f / Double(d.rate) * Double(d.size)).rounded())))
                ctx.fill(Path(CGRect(x: hp.x, y: 6, width: 1, height: h)), with: .color(.red.opacity(0.6)))
                ctx.draw(Text(String(format: "%.0f Hz   %.1f dB", f, d.db[k])).font(.system(size: 11, weight: .medium)),
                         at: CGPoint(x: left + 8, y: 12), anchor: .topLeading)
            }
        }
        .onContinuousHover { phase in
            if case .active(let p) = phase { hover = p } else { hover = nil }
        }
    }
}

struct HistoryView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var history: HistoryData?

    private func load() { history = try? model.engine.query("history", as: HistoryData.self) }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Undo History").font(.headline)
            List {
                if let h = history {
                    ForEach(Array(h.entries.enumerated()), id: \.offset) { i, e in
                        HStack {
                            Image(systemName: i == h.index ? "arrowtriangle.right.fill" : "circle.fill")
                                .font(.system(size: i == h.index ? 10 : 4))
                                .foregroundStyle(i <= h.index ? Color.accentColor : Color.secondary)
                                .frame(width: 14)
                            Text(e).foregroundStyle(i <= h.index ? .primary : .secondary)
                            Spacer()
                        }
                        .contentShape(Rectangle())
                        .onTapGesture {
                            model.run("goto_history", ["index": i])
                            load()
                        }
                    }
                }
            }
            .frame(height: 300)
            HStack {
                Spacer()
                Button("OK") { dismiss() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(18)
        .frame(width: 420)
        .onAppear(perform: load)
    }
}

struct RenameView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    var id: UInt64
    @State var name: String

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Set Track Name").font(.headline)
            TextField("Name", text: $name).frame(width: 280)
            HStack {
                Spacer()
                Button("Cancel", role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                Button("OK") {
                    model.setTrack(id, ["name": name])
                    dismiss()
                }
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(18)
    }
}
