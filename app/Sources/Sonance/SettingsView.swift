import SwiftUI

/// Audio preferences, kept in UserDefaults and sent to the engine at launch
/// and whenever they change.
enum AudioPrefKey {
    static let output = "audio.output"            // device name, "" = system default
    static let input = "audio.input"
    static let buffer = "audio.buffer"            // frames, 0 = automatic
    static let recordChannels = "audio.recordChannels" // 0 = device, 1 = mono, 2 = stereo
    static let latencyMs = "audio.latencyMs"
    static let overdub = "audio.overdub"
    static let defaultRate = "audio.defaultRate"
}

struct AudioDevices: Decodable {
    var outputs: [String] = []
    var inputs: [String] = []
    var defaultOutput: String?
    var defaultInput: String?
}

extension AppModel {
    /// Sends the saved audio preferences to the engine.
    func applyAudioSettings() {
        let d = UserDefaults.standard
        d.register(defaults: [AudioPrefKey.overdub: true, AudioPrefKey.defaultRate: 44100])
        _ = try? engine.command("audio_settings", [
            "output": d.string(forKey: AudioPrefKey.output) ?? "",
            "input": d.string(forKey: AudioPrefKey.input) ?? "",
            "buffer": d.integer(forKey: AudioPrefKey.buffer),
            "record_channels": d.integer(forKey: AudioPrefKey.recordChannels),
            "latency_ms": d.double(forKey: AudioPrefKey.latencyMs),
            "overdub": d.bool(forKey: AudioPrefKey.overdub),
            "default_rate": d.integer(forKey: AudioPrefKey.defaultRate),
        ])
        refresh()
    }
}

/// Sonance ▸ Settings… (⌘,)
struct SettingsView: View {
    var body: some View {
        TabView {
            GeneralSettings()
                .frame(height: 300)
                .tabItem { Label("General", systemImage: "gearshape") }
            AudioSettings()
                .frame(height: 640)
                .tabItem { Label("Audio", systemImage: "speaker.wave.2") }
        }
        .frame(width: 540)
        .scenePadding(.bottom)
    }
}

private struct GeneralSettings: View {
    @AppStorage("timeDisplayCountdown") private var countdown = false
    @State private var autoUpdate = Updater.shared.automaticallyChecks
    private let updater = Updater.shared

    var body: some View {
        Form {
            Section("Time Display") {
                Picker("The large time shows", selection: $countdown) {
                    Text("Position").tag(false)
                    Text("Time remaining").tag(true)
                }
                .pickerStyle(.radioGroup)
                Text("You can also click the time in the toolbar to switch.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            Section("Software Update") {
                if updater.isConfigured {
                    Toggle("Check for updates automatically", isOn: $autoUpdate)
                        .onChange(of: autoUpdate) { _, v in updater.automaticallyChecks = v }
                    HStack {
                        Text("Sonance \(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "")")
                            .foregroundStyle(.secondary)
                        Spacer()
                        Button("Check Now") { updater.checkForUpdates() }.disabled(!updater.canCheck)
                    }
                } else {
                    Text("This build doesn't update itself.").foregroundStyle(.secondary)
                }
            }
        }
        .formStyle(.grouped)
    }
}

private struct AudioSettings: View {
    @Environment(AppModel.self) private var model
    @AppStorage(AudioPrefKey.output) private var output = ""
    @AppStorage(AudioPrefKey.input) private var input = ""
    @AppStorage(AudioPrefKey.buffer) private var buffer = 0
    @AppStorage(AudioPrefKey.recordChannels) private var recordChannels = 0
    @AppStorage(AudioPrefKey.latencyMs) private var latencyMs = 0.0
    @AppStorage(AudioPrefKey.overdub) private var overdub = true
    @AppStorage(AudioPrefKey.defaultRate) private var defaultRate = 44100
    @State private var devices = AudioDevices()

    private let rates = [8000, 11025, 16000, 22050, 32000, 44100, 48000, 88200, 96000, 176400, 192000]
    private let buffers = [64, 128, 256, 512, 1024, 2048, 4096]

    var body: some View {
        Form {
            Section("Playback") {
                devicePicker("Output device", selection: $output, names: devices.outputs, system: devices.defaultOutput)
            }
            Section("Recording") {
                devicePicker("Input device", selection: $input, names: devices.inputs, system: devices.defaultInput)
                Picker("Channels", selection: $recordChannels) {
                    Text("As the device records").tag(0)
                    Text("Mono").tag(1)
                    Text("Stereo").tag(2)
                }
                Toggle("Play other tracks while recording (overdub)", isOn: $overdub)
                LabeledContent("Latency compensation") {
                    HStack(spacing: 6) {
                        TextField("", value: $latencyMs, format: .number.precision(.fractionLength(0...1)))
                            .frame(width: 64).multilineTextAlignment(.trailing)
                        Stepper("", value: $latencyMs, in: -1000...1000, step: 1).labelsHidden()
                        Text("ms").foregroundStyle(.secondary)
                    }
                }
                Text("If overdubs land late, enter how many milliseconds to move new recordings earlier.")
                    .font(.callout).foregroundStyle(.secondary)
            }
            Section("Quality") {
                Picker("Sample rate for new projects", selection: $defaultRate) {
                    ForEach(rates, id: \.self) { Text("\($0.formatted()) Hz").tag($0) }
                }
                Picker("Buffer size", selection: $buffer) {
                    Text("Automatic").tag(0)
                    ForEach(buffers, id: \.self) { b in
                        Text("\(b) samples (\(String(format: "%.1f", Double(b) / 48.0)) ms)").tag(b)
                    }
                }
                Text("Smaller buffers respond faster; raise it if playback or recording crackles.")
                    .font(.callout).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
        .onAppear(perform: reloadDevices)
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in reloadDevices() }
        .onChange(of: output) { model.applyAudioSettings() }
        .onChange(of: input) { model.applyAudioSettings() }
        .onChange(of: buffer) { model.applyAudioSettings() }
        .onChange(of: recordChannels) { model.applyAudioSettings() }
        .onChange(of: latencyMs) { model.applyAudioSettings() }
        .onChange(of: overdub) { model.applyAudioSettings() }
        .onChange(of: defaultRate) { model.applyAudioSettings() }
    }

    private func reloadDevices() {
        devices = (try? model.engine.query("audio_devices", as: AudioDevices.self)) ?? AudioDevices()
    }

    /// "System Default (name)" plus every device; a saved device that is not
    /// connected stays listed, marked as such, and the default is used meanwhile.
    @ViewBuilder
    private func devicePicker(_ title: String, selection: Binding<String>, names: [String], system: String?) -> some View {
        Picker(title, selection: selection) {
            Text(system.map { "System Default (\($0))" } ?? "System Default").tag("")
            Divider()
            ForEach(names, id: \.self) { Text($0).tag($0) }
            if !selection.wrappedValue.isEmpty && !names.contains(selection.wrappedValue) {
                Text("\(selection.wrappedValue) (not connected)").tag(selection.wrappedValue)
            }
        }
    }
}
