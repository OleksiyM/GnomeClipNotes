import Foundation
import Testing
@testable import CompanionCore

@Suite
struct ConfigTests {
    @Test
    func defaultsAreSSHAndRichHTML() {
        let cfg = ClientConfig()
        #expect(cfg.mode == .ssh)
        #expect(cfg.sshHost == "")
        #expect(cfg.remoteBridgePath == "gnome-clip-notes")
        #expect(cfg.bridgePath == "gnome-clip-notes")
        #expect(cfg.previewMode == .richHTML)
        #expect(cfg.showInMenuBar == true)
        #expect(cfg.connectionSummary == "SSH")
    }

    @Test
    func roundtripsConfigWithPrivatePermissions() throws {
        let base = FileManager.default.temporaryDirectory
            .appendingPathComponent("gcn-macos-config-test-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: base) }

        let url = base.appendingPathComponent("GnomeClipNotesCompanion/companion.json")
        let cfg = ClientConfig(
            mode: .ssh,
            sshHost: "user@dell",
            remoteBridgePath: "~/Applications/GnomeClipNotes/gnome-clip-notes",
            bridgePath: "/opt/bin/gcn",
            previewMode: .plainText,
            showInMenuBar: false
        )
        try cfg.save(to: url)

        let dirAttrs = try FileManager.default.attributesOfItem(atPath: url.deletingLastPathComponent().path)
        let fileAttrs = try FileManager.default.attributesOfItem(atPath: url.path)
        #expect((dirAttrs[.posixPermissions] as? NSNumber)?.intValue == 0o700)
        #expect((fileAttrs[.posixPermissions] as? NSNumber)?.intValue == 0o600)

        let loaded = ClientConfig.load(from: url)
        #expect(loaded == cfg)
        #expect(loaded.connectionSummary == "SSH: user@dell")
    }

    @Test
    func buildsValidLaunchAgentPlist() throws {
        let bundlePath = "/Applications/GnomeClipNotes Companion.app"
        let data = try ClientConfig.launchAgentPlistData(appBundlePath: bundlePath)
        let raw = try PropertyListSerialization.propertyList(from: data, options: [], format: nil)
        let dict = try #require(raw as? [String: Any])
        #expect(dict["Label"] as? String == companionAppID)
        #expect(dict["ProgramArguments"] as? [String] == ["/usr/bin/open", "-a", bundlePath])
        #expect(dict["RunAtLoad"] as? Bool == true)
    }
}
