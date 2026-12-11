import AppKit
import SwiftUI

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        _ = MainActor.assumeIsolated { Updater.shared }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        MainActor.assumeIsolated { AppModel.shared.confirmDiscard() ? .terminateNow : .terminateCancel }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { true }

    func application(_ application: NSApplication, open urls: [URL]) {
        MainActor.assumeIsolated { AppModel.shared.open(urls: urls) }
    }
}

@main
struct SonanceApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @State private var model = AppModel.shared

    var body: some Scene {
        Window("Sonance", id: "main") {
            MainView()
                .environment(model)
                .frame(minWidth: 900, minHeight: 520)
        }
        .defaultSize(width: 1280, height: 780)
        .windowToolbarStyle(.unified(showsTitle: true))
        .commands { AppCommands(model: model) }

        Settings {
            SettingsView()
                .environment(model)
        }

        Window("Sonance Manual", id: "help") {
            HelpView()
        }
        .defaultSize(width: 920, height: 700)
        .windowResizability(.contentMinSize)
    }
}

struct AppCommands: Commands {
    let model: AppModel
    @Environment(\.openWindow) private var openWindow

    private func effects(_ category: String) -> [(String, [EffectSpec])] {
        var groups: [(String, [EffectSpec])] = []
        for e in model.catalog where e.category == category {
            if let i = groups.firstIndex(where: { $0.0 == e.group }) {
                groups[i].1.append(e)
            } else {
                groups.append((e.group, [e]))
            }
        }
        return groups
    }

    var body: some Commands {
        Group {
        // File
        CommandGroup(replacing: .newItem) {
            Button("New") { model.newProject() }.keyboardShortcut("n")
            Button("Open…") { model.openDialog() }.keyboardShortcut("o")
            Divider()
            Button("Save Project") { model.save() }.keyboardShortcut("s")
            Button("Save Project As…") { model.saveAs() }.keyboardShortcut("s", modifiers: [.command, .shift])
            Group {
            Divider()
            Button("Export Audio…") { model.showExport(.project) }.keyboardShortcut("e", modifiers: [.command, .shift])
            Button("Export Selected Audio…") { model.showExport(.selection) }
            Button("Export Multiple…") { model.showExport(.multiple) }.keyboardShortcut("l", modifiers: [.command, .shift])
            Button("Export Labels…") { model.exportLabelsDialog() }
            Button("Export Chord Sheet…") { model.exportChordSheetDialog() }
            Button("Copy Chord Sheet") { model.copyChordSheet() }
            Divider()
            Button("Import Audio…") { model.importDialog() }.keyboardShortcut("i", modifiers: [.command, .shift])
            Button("Import from HLS Stream…") { model.importHlsDialog() }
            Button("Import Labels…") { model.importLabelsDialog() }
            }
        }
        CommandGroup(replacing: .saveItem) {}

        CommandGroup(replacing: .appInfo) {
            Button("About Sonance") { AboutPanel.show() }
            if Updater.shared.isConfigured {
                Button("Check for Updates…") { Updater.shared.checkForUpdates() }
                    .disabled(!Updater.shared.canCheck)
            }
        }
        CommandGroup(replacing: .help) {
            Button("Sonance Manual") { openWindow(id: "help") }.keyboardShortcut("?", modifiers: .command)
            Button("Keyboard Shortcuts") { HelpModel.shared.jump(to: "keyboard-shortcuts"); openWindow(id: "help") }
            Button("Getting Started") { HelpModel.shared.jump(to: "getting-started"); openWindow(id: "help") }
            Divider()
            Button("Sonance on GitHub") { NSWorkspace.shared.open(Links.repo) }
            Button("Report a Problem…") { NSWorkspace.shared.open(Links.issues) }
        }

        }
        // Edit
        CommandGroup(replacing: .undoRedo) {
            Button(model.state.canUndo ? "Undo \(model.state.undoDesc)" : "Undo") { model.undo() }
                .keyboardShortcut("z").disabled(!model.state.canUndo)
            Button(model.state.canRedo ? "Redo \(model.state.redoDesc)" : "Redo") { model.redo() }
                .keyboardShortcut("z", modifiers: [.command, .shift]).disabled(!model.state.canRedo)
        }
        CommandGroup(replacing: .pasteboard) {
            Button("Cut") { model.edit("cut", textSelector: #selector(NSText.cut(_:))) }.keyboardShortcut("x")
            Button("Delete") { model.edit("delete") }.keyboardShortcut("k")
            Button("Copy") { model.edit("copy", textSelector: #selector(NSText.copy(_:))) }.keyboardShortcut("c")
            Button("Paste") { model.edit("paste", textSelector: #selector(NSText.paste(_:))) }.keyboardShortcut("v")
            Button("Duplicate") { model.edit("duplicate") }.keyboardShortcut("d")
            Menu("Remove Special") {
                Button("Split Cut") { model.edit("split_cut") }.keyboardShortcut("x", modifiers: [.command, .option])
                Button("Split Delete") { model.edit("split_delete") }.keyboardShortcut("k", modifiers: [.command, .option])
                Divider()
                Button("Silence Audio") { model.edit("silence") }.keyboardShortcut("l")
                Button("Trim Audio") { model.edit("trim") }.keyboardShortcut("t")
            }
            Menu("Audio Clips") {
                Button("Split") { model.edit("split") }.keyboardShortcut("i")
                Button("Split New") { model.edit("split_new") }.keyboardShortcut("i", modifiers: [.command, .option])
                Button("Join") { model.edit("join") }.keyboardShortcut("j")
            }
            Menu("Labels") {
                Button("Add Label at Selection") { model.addLabelAtSelection() }.keyboardShortcut("b")
                Button("Add Label at Playback Position") { model.addLabelAtPlayhead() }.keyboardShortcut(".")
                Button("Delete Label") { if let l = model.activeLabel { model.deleteLabel(l) } }
                    .disabled(model.activeLabel == nil)
                Divider()
                Button("Previous Label") { model.jumpToLabel(forward: false) }.keyboardShortcut(.leftArrow, modifiers: .option)
                Button("Next Label") { model.jumpToLabel(forward: true) }.keyboardShortcut(.rightArrow, modifiers: .option)
            }
            Group {
            Divider()
            Button("Select All") { model.edit("select_all", textSelector: #selector(NSText.selectAll(_:))) }.keyboardShortcut("a")
            Button("Select None") { model.edit("select_none") }.keyboardShortcut("a", modifiers: [.command, .shift])
            Divider()
            Button("Undo History…") { model.sheet = .history }.keyboardShortcut("h", modifiers: [.command, .shift])
            }
        }

        // View
        CommandGroup(after: .toolbar) {
            Button("Zoom In") { model.zoomIn() }.keyboardShortcut("1")
            Button("Zoom Normal") { model.zoomNormal() }.keyboardShortcut("2")
            Button("Zoom Out") { model.zoomOut() }.keyboardShortcut("3")
            Button("Zoom to Selection") { model.zoomSelection() }.keyboardShortcut("e")
            Button("Fit to Width") { model.zoomFit() }.keyboardShortcut("f")
            Divider()
            Button("Collapse All Tracks") { model.collapsed = Set(model.state.tracks.map(\.id)) }
                .keyboardShortcut("c", modifiers: [.command, .shift])
            Button("Expand Collapsed Tracks") { model.collapsed = [] }
                .keyboardShortcut("x", modifiers: [.command, .shift])
            Divider()
        }

        CommandMenu("Transport") {
            Button(model.playing ? "Stop          Space" : "Play          Space") { model.togglePlay() }
            Button("Pause          P") { model.pause() }
            Button(model.recording ? "Stop Recording          R" : "Record          R") { model.record() }
            Divider()
            Button("Skip to Start          Home") { model.skipToStart() }
            Button("Skip to End          End") { model.skipToEnd() }
            Divider()
            Toggle("Loop Play          L", isOn: Binding(get: { model.loop }, set: { model.loop = $0 }))
        }

        CommandMenu("Tracks") {
            Menu("Add New") {
                Button("Mono Track") { model.run("add_track", ["channels": 1]) }.keyboardShortcut("n", modifiers: [.command, .shift])
                Button("Stereo Track") { model.run("add_track", ["channels": 2]) }
                Button("Label Track") { model.run("add_track", ["kind": "label"]) }
            }
            Divider()
            Button("Mix and Render to New Track") { model.run("mix_and_render") }
            Button("Stereo to Mono") { model.run("stereo_to_mono") }
            Button("Mono to Stereo") { model.run("make_stereo") }
            Divider()
            Button("Remove Tracks") { model.run("remove_tracks") }
            Divider()
            Button("Mute All Tracks") {
                model.state.tracks.forEach { model.setTrack($0.id, ["mute": true]) }
            }.keyboardShortcut("u")
            Button("Unmute All Tracks") {
                model.state.tracks.forEach { model.setTrack($0.id, ["mute": false]) }
            }.keyboardShortcut("u", modifiers: [.command, .shift])
        }

        CommandMenu("Generate") {
            ForEach(effects("generate"), id: \.0) { group in
                ForEach(group.1) { e in Button(e.name) { model.invoke(e) } }
            }
        }

        CommandMenu("Effect") {
            Button(model.lastEffect.map { "Repeat \($0.0.name.replacingOccurrences(of: "…", with: ""))" } ?? "Repeat Last Effect") {
                model.repeatLastEffect()
            }
            .keyboardShortcut("r")
            .disabled(model.lastEffect == nil)
            Divider()
            ForEach(effects("effect"), id: \.0) { group in
                Menu(group.0) {
                    ForEach(group.1) { e in Button(e.name) { model.invoke(e) } }
                }
            }
        }

        CommandMenu("Analyze") {
            ForEach(effects("analyze"), id: \.0) { group in
                Section {
                    ForEach(group.1) { e in Button(e.name) { model.invoke(e) } }
                }
            }
        }
    }
}
