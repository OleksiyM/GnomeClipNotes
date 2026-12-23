import CompanionCore
import Foundation

/// Manages a standard per-user LaunchAgent plist in `~/Library/LaunchAgents/`.
/// Unlike `SMAppService.mainApp`, this works reliably for ad-hoc signed `.app` bundles
/// and surfaces cleanly in System Settings → General → Login Items.
@MainActor
enum LaunchAtLogin {
    static var plistURL: URL {
        ClientConfig.defaultLaunchAgentURL()
    }

    static var isSupportedBundle: Bool {
        Bundle.main.bundleURL.pathExtension == "app"
    }

    static var isEnabled: Bool {
        FileManager.default.fileExists(atPath: plistURL.path)
    }

    static var statusNote: String? {
        if !isSupportedBundle {
            return "Available when running the packaged .app bundle."
        }
        if isEnabled {
            return "Enabled via ~/Library/LaunchAgents (managed in System Settings → Login Items)."
        }
        return nil
    }

    static func setEnabled(_ enabled: Bool) throws {
        let fm = FileManager.default
        if enabled {
            let parent = plistURL.deletingLastPathComponent()
            try fm.createDirectory(at: parent, withIntermediateDirectories: true)
            let data = try ClientConfig.launchAgentPlistData(appBundlePath: Bundle.main.bundleURL.path)
            try data.write(to: plistURL, options: .atomic)
        } else if fm.fileExists(atPath: plistURL.path) {
            try fm.removeItem(at: plistURL)
        }
    }
}
