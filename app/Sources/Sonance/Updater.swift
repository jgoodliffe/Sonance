import Foundation
import Observation
import Sparkle

/// Software updates through Sparkle.
///
/// The feed (`SUFeedURL` in Info.plist) is the `appcast.xml` attached to the
/// latest GitHub release; the release workflow signs each DMG with the
/// project's EdDSA key and writes that file. Updates stay off in builds whose
/// Info.plist has no `SUPublicEDKey`, so Sparkle never runs without a way to
/// verify what it downloads.
@MainActor @Observable
final class Updater {
    static let shared = Updater()

    /// True when this build can check for updates at all.
    let isConfigured: Bool
    /// False while a check or update is already running.
    private(set) var canCheck = false

    @ObservationIgnored private var controller: SPUStandardUpdaterController?
    @ObservationIgnored private var observation: NSKeyValueObservation?

    private init() {
        let info = Bundle.main.infoDictionary ?? [:]
        let key = (info["SUPublicEDKey"] as? String)?.trimmingCharacters(in: .whitespaces) ?? ""
        let feed = (info["SUFeedURL"] as? String) ?? ""
        isConfigured = !key.isEmpty && !feed.isEmpty && Bundle.main.bundleURL.pathExtension == "app"
        guard isConfigured else { return }
        let c = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
        controller = c
        canCheck = c.updater.canCheckForUpdates
        observation = c.updater.observe(\.canCheckForUpdates, options: [.new]) { [weak self] u, _ in
            let value = u.canCheckForUpdates
            Task { @MainActor in self?.canCheck = value }
        }
    }

    /// Sonance ▸ Check for Updates…
    func checkForUpdates() {
        controller?.checkForUpdates(nil)
    }

    /// Whether Sparkle checks once a day by itself. Sparkle asks the user on
    /// the second launch; this is the same setting.
    var automaticallyChecks: Bool {
        get { controller?.updater.automaticallyChecksForUpdates ?? false }
        set { controller?.updater.automaticallyChecksForUpdates = newValue }
    }
}
