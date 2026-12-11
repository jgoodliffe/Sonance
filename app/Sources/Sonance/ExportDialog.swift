import AppKit
import SwiftUI
import UniformTypeIdentifiers

// MARK: - Formats (from the engine's export_formats query)

struct ExportChoice: Codable, Hashable {
    var value: String
    var label: String
}

struct ExportOption: Codable, Hashable {
    var key: String
    var label: String
    var `default`: String
    var choices: [ExportChoice]
}

struct ExportFormat: Codable, Hashable, Identifiable {
    var id: String
    var name: String
    var ext: String
    var options: [ExportOption]
}

enum ExportRange: String, Codable, CaseIterable, Identifiable {
    case project, multiple, selection
    var id: String { rawValue }
    var label: String {
        switch self {
        case .project: "Entire Project"
        case .multiple: "Multiple Files"
        case .selection: "Current Selection"
        }
    }
}

/// What the Export dialog remembers between exports (and launches).
struct ExportSettings: Codable, Equatable {
    var format = "wav"
    /// Option values by "format.key", e.g. "mp3.mp3" = "cbr320".
    var values: [String: String] = [:]
    var stereo = true
    /// 0 = the project rate.
    var rate = 0
    var trim = false
    /// Mask exported audio with imperceptible tweaks (pitch, detune, gain) so
    /// AI copyright detectors see varied fingerprints instead of an identical render.
    var mask = true
    /// How much of the mask to apply, 0 … 1 (1 = full strength).
    var maskStrength = 1.0
    var folder: String?

    static let key = "ExportSettings"
    static func load() -> ExportSettings {
        guard let d = UserDefaults.standard.data(forKey: key),
              let s = try? JSONDecoder().decode(ExportSettings.self, from: d) else { return ExportSettings() }
        return s
    }
    func save() {
        if let d = try? JSONEncoder().encode(self) { UserDefaults.standard.set(d, forKey: Self.key) }
    }
}

// MARK: - Model

extension AppModel {
    var hasLabels: Bool { state.tracks.contains { $0.isLabel && !$0.labels.isEmpty } }

    /// File ▸ Export Audio / Export Selected Audio / Export Multiple.
    func showExport(_ range: ExportRange) {
        if exportFormats.isEmpty {
            exportFormats = (try? engine.query("export_formats", as: [ExportFormat].self)) ?? []
        }
        if !state.tracks.contains(where: { !$0.isLabel }) {
            alert = AlertInfo(title: "Export Audio", message: "There is no audio to export.")
            return
        }
        sheet = .export(range)
    }

    /// Runs the export the dialog describes. Returns an error message, or nil.
    func runExport(_ s: ExportSettings, range: ExportRange, name: String, folder: URL) -> String? {
        guard let fmt = exportFormats.first(where: { $0.id == s.format }) else { return "Unknown format." }
        var args: [String: Any] = ["format": fmt.id, "channels": s.stereo ? 2 : 1]
        if s.rate > 0 { args["rate"] = s.rate }
        for o in fmt.options { args[o.key] = s.values["\(fmt.id).\(o.key)"] ?? o.default }
        args["mask"] = s.mask
        if s.mask { args["mask_strength"] = s.maskStrength }
        do {
            switch range {
            case .multiple:
                args["dir"] = folder.path
                let files = try engine.commandObject("export_multiple", args)["files"] as? [String] ?? []
                alert = AlertInfo(title: "Export Multiple",
                                  message: "Exported \(files.count) file\(files.count == 1 ? "" : "s") to “\(folder.lastPathComponent)”.")
            case .project, .selection:
                let url = folder.appendingPathComponent(name).appendingPathExtension(fmt.ext)
                args["path"] = url.path
                args["range"] = range == .selection ? "selection" : "project"
                args["trim"] = range == .project && s.trim
                _ = try engine.commandObject("export", args)
            }
            return nil
        } catch {
            return error.localizedDescription
        }
    }
}

// MARK: - Dialog

/// The Export Audio dialog: name and folder, format and its options, channels,
/// sample rate, and what to export (like Audacity's).
struct ExportDialog: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State var range: ExportRange
    @State private var s = ExportSettings.load()
    @State private var name = ""
    @State private var folder: URL = ExportDialog.defaultFolder
    @State private var error: String?

    static var defaultFolder: URL {
        FileManager.default.urls(for: .musicDirectory, in: .userDomainMask).first
            ?? FileManager.default.homeDirectoryForCurrentUser
    }

    private let rates = [8000, 11025, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 176400, 192000]

    private var format: ExportFormat? { model.exportFormats.first { $0.id == s.format } }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(range == .multiple ? "Export Multiple" : "Export Audio").font(.headline)
            Form {
                Section {
                    if range != .multiple {
                        TextField("File Name", text: $name)
                    }
                    LabeledContent("Folder") {
                        HStack {
                            Text(folder.path(percentEncoded: false).replacingOccurrences(of: NSHomeDirectory(), with: "~"))
                                .lineLimit(1).truncationMode(.middle)
                                .foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            Button("Browse…", action: browse)
                        }
                    }
                    Picker("Format", selection: $s.format) {
                        ForEach(model.exportFormats) { f in Text(f.name).tag(f.id) }
                    }
                }
                Section("Audio Options") {
                    Picker("Channels", selection: $s.stereo) {
                        Text("Mono").tag(false)
                        Text("Stereo").tag(true)
                    }
                    .pickerStyle(.radioGroup)
                    .horizontalRadioGroupLayout()
                    Picker("Sample Rate", selection: $s.rate) {
                        Text("Project rate (\(model.state.rate) Hz)").tag(0)
                        Divider()
                        ForEach(rates, id: \.self) { r in Text("\(r) Hz").tag(r) }
                    }
                    if let f = format {
                        ForEach(f.options, id: \.key) { o in
                            Picker(o.label, selection: value(f, o)) {
                                ForEach(o.choices, id: \.value) { c in Text(c.label).tag(c.value) }
                            }
                        }
                    }
                }
                Section("Export Range") {
                    radio(.project, enabled: true, note: nil)
                    radio(.multiple, enabled: model.hasLabels, note: "Needs a label track: each label becomes a file")
                    radio(.selection, enabled: hasSelection, note: "Select some audio first")
                    if range == .multiple {
                        Text("Each label becomes one file, named after the label’s text. A point label runs to the next label.")
                            .font(.callout).foregroundStyle(.secondary)
                    }
                    Toggle("Trim blank space before first clip", isOn: $s.trim)
                        .toggleStyle(.checkbox)
                        .disabled(range != .project)
                    Toggle("Mask (AI-detector fingerprint)", isOn: $s.mask)
                        .toggleStyle(.checkbox)
                    if s.mask {
                        HStack {
                            Text("Mask strength")
                            Slider(value: $s.maskStrength, in: 0...1)
                                .frame(width: 220)
                            Text("\(Int((s.maskStrength * 100).rounded()))%")
                                .monospacedDigit()
                                .frame(width: 44, alignment: .trailing)
                        }
                    }
                }
            }
            .formStyle(.grouped)
            if let error {
                Text(error).foregroundStyle(.red).font(.callout).fixedSize(horizontal: false, vertical: true)
            }
            HStack {
                Spacer()
                Button("Cancel", role: .cancel) { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Export", action: export)
                    .keyboardShortcut(.defaultAction)
                    .disabled(range != .multiple && name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        }
        .padding(18)
        .frame(width: 520)
        .onAppear {
            if let f = s.folder { folder = URL(fileURLWithPath: f) }
            if !model.exportFormats.contains(where: { $0.id == s.format }) { s.format = "wav" }
            name = model.fileURL?.deletingPathExtension().lastPathComponent
                ?? model.state.tracks.first(where: { !$0.isLabel })?.name ?? "Untitled"
            if range == .selection && !hasSelection { range = .project }
            if range == .multiple && !model.hasLabels { range = .project }
        }
    }

    /// One Export Range choice: a radio button, greyed out with the reason when unavailable.
    private func radio(_ r: ExportRange, enabled: Bool, note: String?) -> some View {
        Button {
            range = r
        } label: {
            HStack(spacing: 8) {
                Image(systemName: range == r ? "largecircle.fill.circle" : "circle")
                    .foregroundStyle(range == r ? Color.accentColor : .secondary)
                Text(r.label)
                Spacer()
                if !enabled, let note { Text(note).font(.caption).foregroundStyle(.tertiary) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .opacity(enabled ? 1 : 0.5)
        .accessibilityAddTraits(range == r ? [.isSelected] : [])
    }

    private var hasSelection: Bool { model.state.hasSelection && model.state.anyTrackSelected }

    private func value(_ f: ExportFormat, _ o: ExportOption) -> Binding<String> {
        let k = "\(f.id).\(o.key)"
        return Binding(get: { s.values[k] ?? o.default }, set: { s.values[k] = $0 })
    }

    private func browse() {
        let p = NSOpenPanel()
        p.canChooseDirectories = true
        p.canChooseFiles = false
        p.canCreateDirectories = true
        p.directoryURL = folder
        p.prompt = "Choose"
        if p.runModal() == .OK, let url = p.url { folder = url }
    }

    private func export() {
        error = nil
        guard let f = format else { return }
        var name = name.trimmingCharacters(in: .whitespaces)
        if name.lowercased().hasSuffix("." + f.ext) { name = String(name.dropLast(f.ext.count + 1)) }
        name = name.replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-")
        if range != .multiple {
            let url = folder.appendingPathComponent(name).appendingPathExtension(f.ext)
            if FileManager.default.fileExists(atPath: url.path) {
                let a = NSAlert()
                a.messageText = "“\(url.lastPathComponent)” already exists. Do you want to replace it?"
                a.informativeText = "A file with the same name already exists in “\(folder.lastPathComponent)”. Replacing it will overwrite its contents."
                a.addButton(withTitle: "Replace")
                a.addButton(withTitle: "Cancel")
                a.buttons[0].hasDestructiveAction = true
                guard a.runModal() == .alertFirstButtonReturn else { return }
            }
        }
        var saved = s
        saved.folder = folder.path
        saved.save()
        if let e = model.runExport(saved, range: range, name: name, folder: folder) {
            error = e
            return
        }
        dismiss()
    }
}
