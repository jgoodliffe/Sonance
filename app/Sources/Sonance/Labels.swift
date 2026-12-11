import AppKit
import SwiftUI
import UniformTypeIdentifiers

// Label tracks, clip moving, and the label-related file commands.

extension AppModel {
    // MARK: Labels

    /// Add a label at the selection (or the cursor) and start editing its text.
    func addLabelAtSelection() {
        commitLabelEdit()
        guard let d = try? engine.commandObject("add_label", ["text": ""]) else { return }
        refresh()
        if let t = (d["track"] as? NSNumber)?.uint64Value, let i = (d["index"] as? NSNumber)?.intValue {
            editingLabel = LabelRef(track: t, index: i)
        }
    }

    /// Add a point label where playback currently is (or at the cursor).
    func addLabelAtPlayhead() {
        let t = (playing || recording) ? playhead : state.sel0
        run("set_selection", ["t0": t, "t1": t])
        addLabelAtSelection()
    }

    func label(_ ref: LabelRef) -> LabelState? {
        guard let tr = state.tracks.first(where: { $0.id == ref.track }), ref.index < tr.labels.count else { return nil }
        return tr.labels[ref.index]
    }

    func setLabelText(_ ref: LabelRef, _ text: String) {
        run("set_label", ["track": ref.track, "index": ref.index, "text": text])
    }

    func commitLabelEdit() {
        editingLabel = nil
    }

    func deleteLabel(_ ref: LabelRef) {
        if editingLabel == ref { editingLabel = nil }
        activeLabel = nil
        run("remove_label", ["track": ref.track, "index": ref.index])
    }

    /// Select a label's time range and its track.
    func selectLabel(_ ref: LabelRef, extend: Bool = false) {
        guard let l = label(ref) else { return }
        run("set_selection", ["t0": l.t0, "t1": l.t1])
        if !extend { run("select_tracks", ["ids": state.tracks.map(\.id), "exclusive": true]) }
    }

    /// Move the selection to the next/previous label (Audacity's Alt+→/←).
    func jumpToLabel(forward: Bool) {
        let all = state.tracks.filter(\.isLabel).flatMap { tr in tr.labels.indices.map { (tr.id, $0, tr.labels[$0]) } }
            .sorted { $0.2.t0 < $1.2.t0 }
        guard !all.isEmpty else { return }
        let cur = state.sel0
        let pick = forward ? all.first(where: { $0.2.t0 > cur + 1e-9 }) ?? all.first! : all.last(where: { $0.2.t0 < cur - 1e-9 }) ?? all.last!
        selectLabel(LabelRef(track: pick.0, index: pick.1))
    }

    func importLabelsDialog() {
        let p = NSOpenPanel()
        p.allowedContentTypes = [.plainText, .text]
        p.message = "Choose a label file (one “start⇥end⇥text” line per label)"
        guard p.runModal() == .OK, let url = p.url else { return }
        run("import_labels", ["path": url.path])
    }

    func exportLabelsDialog() {
        guard state.tracks.contains(where: { $0.isLabel && !$0.labels.isEmpty }) else {
            alert = AlertInfo(title: "Export Labels", message: "There are no labels to export.")
            return
        }
        let p = NSSavePanel()
        p.allowedContentTypes = [.plainText]
        p.nameFieldStringValue = "labels.txt"
        guard p.runModal() == .OK, let url = p.url else { return }
        run("export_labels", ["path": url.path])
    }

    /// Builds the chord sheet text from the chords label track, or shows why it can't.
    private func chordSheet(path: String? = nil, title: String) -> String? {
        var args: [String: Any] = [:]
        if let path { args["path"] = path }
        do {
            return try engine.commandObject("chord_sheet", args)["text"] as? String
        } catch {
            alert = AlertInfo(title: title, message: error.localizedDescription)
            return nil
        }
    }

    /// File ▸ Export Chord Sheet: a plain-text chord chart in bars.
    func exportChordSheetDialog() {
        guard chordSheet(title: "Export Chord Sheet") != nil else { return }
        let p = NSSavePanel()
        p.allowedContentTypes = [.plainText]
        let base = fileURL?.deletingPathExtension().lastPathComponent
            ?? state.tracks.first(where: { !$0.isLabel })?.name ?? "Chords"
        p.nameFieldStringValue = "\(base) chords.txt"
        guard p.runModal() == .OK, let url = p.url else { return }
        _ = chordSheet(path: url.path, title: "Export Chord Sheet")
    }

    /// File ▸ Copy Chord Sheet: the same chart, on the clipboard.
    func copyChordSheet() {
        guard let text = chordSheet(title: "Copy Chord Sheet") else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }

    /// File ▸ Export Multiple: one WAV per label into a folder.
    func exportMultiple() {
        guard state.tracks.contains(where: { $0.isLabel && !$0.labels.isEmpty }) else {
            alert = AlertInfo(title: "Export Multiple",
                              message: "Export Multiple writes one file per label. Add labels first (Edit ▸ Labels ▸ Add Label at Selection, ⌘B).")
            return
        }
        let p = NSOpenPanel()
        p.canChooseDirectories = true
        p.canChooseFiles = false
        p.canCreateDirectories = true
        p.prompt = "Export"
        p.message = "Choose a folder. Each label becomes a WAV file named after the label’s text."
        let host = NSHostingView(rootView: ExportOptions().environment(self))
        host.frame = NSRect(x: 0, y: 0, width: 360, height: 44)
        p.accessoryView = host
        p.isAccessoryViewDisclosed = true
        guard p.runModal() == .OK, let url = p.url else { return }
        do {
            let files = try engine.commandObject("export_multiple", ["dir": url.path, "bits": exportBits])["files"] as? [String] ?? []
            alert = AlertInfo(title: "Export Multiple", message: "Exported \(files.count) file\(files.count == 1 ? "" : "s") to “\(url.lastPathComponent)”.")
        } catch {
            alert = AlertInfo(title: "Export Multiple", message: error.localizedDescription)
        }
    }

    // MARK: Clips

    /// Live clip move while dragging (no undo entry); `commit` on mouse-up.
    @discardableResult
    func moveClip(track: UInt64, index: Int, start: Double, toTrack: UInt64? = nil, commit: Bool) -> (UInt64, Int) {
        var args: [String: Any] = ["track": track, "index": index, "start": start, "commit": commit]
        if let to = toTrack { args["to_track"] = to }
        defer { refresh() }
        guard let r = try? engine.commandObject("move_clip", args),
              let t = (r["track"] as? NSNumber)?.uint64Value, let i = (r["index"] as? NSNumber)?.intValue
        else { return (track, index) }
        return (t, i)
    }
}

// MARK: - Label lane

/// Draws a label track: region labels as brackets, point labels as flags,
/// with the text in a rounded tag. Interaction lives in `LanesView`.
struct LabelLane: View {
    @Environment(AppModel.self) private var model
    var track: TrackState
    var width: CGFloat

    static let tagTop: CGFloat = 18
    static let tagHeight: CGFloat = 20

    /// Width of a label's tag for its text.
    static func tagWidth(_ text: String) -> CGFloat {
        let w = (text as NSString).size(withAttributes: [.font: NSFont.systemFont(ofSize: 11)]).width
        return max(28, ceil(w) + 14)
    }

    /// Hit-test a point in lane coordinates; returns the label index and
    /// which part was hit.
    enum Part { case tag, leftEdge, rightEdge, body }
    static func hit(_ tr: TrackState, x: CGFloat, y: CGFloat, model: AppModel) -> (Int, Part)? {
        for (i, l) in tr.labels.enumerated().reversed() {
            let x0 = model.x(for: l.t0), x1 = model.x(for: l.t1)
            let tag = CGRect(x: x0, y: tagTop, width: tagWidth(l.text), height: tagHeight)
            if tag.insetBy(dx: -2, dy: -2).contains(CGPoint(x: x, y: y)) {
                return (i, abs(x - x0) < 5 ? .leftEdge : .tag)
            }
            if abs(x - x0) < 4 { return (i, .leftEdge) }
            if x1 > x0 + 1, abs(x - x1) < 4 { return (i, .rightEdge) }
        }
        return nil
    }

    var body: some View {
        let s = model.state
        let editing = model.editingLabel
        Canvas { ctx, size in
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(track.selected ? Theme.labelLaneSelected : Theme.labelLane))
            if track.selected && s.hasSelection {
                let x0 = model.x(for: s.sel0), x1 = model.x(for: s.sel1)
                ctx.fill(Path(CGRect(x: x0, y: 0, width: x1 - x0, height: size.height)), with: .color(.white.opacity(0.45)))
            }
            for (i, l) in track.labels.enumerated() {
                let x0 = model.x(for: l.t0), x1 = model.x(for: l.t1)
                let tw = Self.tagWidth(l.text)
                if x1 < -2 && x0 + tw < 0 || x0 > size.width { continue }
                let isEditing = editing == LabelRef(track: track.id, index: i)
                let selected = model.activeLabel == LabelRef(track: track.id, index: i)
                // Region bracket
                if x1 > x0 + 1 {
                    let band = CGRect(x: x0, y: Self.tagTop + Self.tagHeight / 2 - 1, width: x1 - x0, height: 2)
                    ctx.fill(Path(band), with: .color(Theme.labelLine))
                    ctx.fill(Path(CGRect(x: x1 - 1, y: 4, width: 2, height: size.height - 8)), with: .color(Theme.labelLine))
                    ctx.fill(Path(ellipseIn: CGRect(x: x1 - 4, y: 2, width: 8, height: 8)), with: .color(Theme.labelLine))
                }
                ctx.fill(Path(CGRect(x: x0 - 1, y: 4, width: 2, height: size.height - 8)), with: .color(Theme.labelLine))
                ctx.fill(Path(ellipseIn: CGRect(x: x0 - 4, y: 2, width: 8, height: 8)), with: .color(Theme.labelLine))
                // Tag
                if !isEditing {
                    let tag = CGRect(x: x0, y: Self.tagTop, width: tw, height: Self.tagHeight)
                    ctx.fill(Path(roundedRect: tag, cornerRadius: 4), with: .color(selected ? Theme.labelTagSelected : Theme.labelTag))
                    ctx.stroke(Path(roundedRect: tag, cornerRadius: 4), with: .color(Theme.labelLine), lineWidth: 1)
                    ctx.draw(Text(l.text.isEmpty ? " " : l.text).font(.system(size: 11)).foregroundColor(.black),
                             at: CGPoint(x: x0 + 7, y: Self.tagTop + Self.tagHeight / 2), anchor: .leading)
                }
            }
        }
        .overlay(alignment: .topLeading) {
            if let e = editing, e.track == track.id, let l = model.label(e) {
                LabelEditor(ref: e, initial: l.text)
                    .frame(width: max(120, Self.tagWidth(l.text) + 40), height: Self.tagHeight)
                    .offset(x: model.x(for: l.t0), y: Self.tagTop)
            }
        }
    }
}

/// Inline text field for a label. Return or clicking away commits; Esc
/// cancels; an empty new label is kept (as in other editors) so it can be
/// named later.
struct LabelEditor: View {
    @Environment(AppModel.self) private var model
    var ref: LabelRef
    var initial: String
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        TextField("Label", text: $text)
            .textFieldStyle(.plain)
            .font(.system(size: 11))
            .padding(.horizontal, 6)
            .background(RoundedRectangle(cornerRadius: 4).fill(Color.white))
            .overlay(RoundedRectangle(cornerRadius: 4).stroke(Color.accentColor, lineWidth: 2))
            .focused($focused)
            .onAppear {
                text = initial
                DispatchQueue.main.async { focused = true }
            }
            .onSubmit { commit() }
            .onExitCommand { model.editingLabel = nil }
            .onChange(of: focused) { _, f in if !f { commit() } }
            .accessibilityLabel("Label text")
    }

    private func commit() {
        guard model.editingLabel == ref else { return }
        model.editingLabel = nil
        if text != initial { model.setLabelText(ref, text) }
    }
}
