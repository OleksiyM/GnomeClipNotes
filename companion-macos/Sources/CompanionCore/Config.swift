import Foundation
#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#endif

public let defaultBridgeBinary = "gnome-clip-notes"
public let companionAppID = "io.github.OleksiyM.GnomeClipNotes.Companion"
public let companionAppName = "GnomeClipNotes Companion"
public let companionRepo = "OleksiyM/GnomeClipNotes"

public enum ConnectionMode: String, Codable, Sendable, CaseIterable, Identifiable {
    case ssh
    case local

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .ssh:
            return "SSH"
        case .local:
            return "Local"
        }
    }
}

public enum PreviewMode: String, Codable, Sendable, CaseIterable, Identifiable {
    case richHTML = "rich_html"
    case plainText = "plain_text"

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .richHTML:
            return "Rich (WebKit HTML)"
        case .plainText:
            return "Plain Text"
        }
    }
}

public struct ClientConfig: Codable, Equatable, Sendable {
    public var mode: ConnectionMode
    public var sshHost: String
    public var remoteBridgePath: String
    public var bridgePath: String
    public var previewMode: PreviewMode
    public var showInMenuBar: Bool

    enum CodingKeys: String, CodingKey {
        case mode
        case sshHost = "ssh_host"
        case remoteBridgePath = "remote_bridge_path"
        case bridgePath = "bridge_path"
        case previewMode = "preview_mode"
        case showInMenuBar = "show_in_menu_bar"
    }

    public init(
        mode: ConnectionMode = .ssh,
        sshHost: String = "",
        remoteBridgePath: String = defaultBridgeBinary,
        bridgePath: String = defaultBridgeBinary,
        previewMode: PreviewMode = .richHTML,
        showInMenuBar: Bool = true
    ) {
        self.mode = mode
        self.sshHost = sshHost
        self.remoteBridgePath = remoteBridgePath
        self.bridgePath = bridgePath
        self.previewMode = previewMode
        self.showInMenuBar = showInMenuBar
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.mode = try container.decodeIfPresent(ConnectionMode.self, forKey: .mode) ?? .ssh
        self.sshHost = try container.decodeIfPresent(String.self, forKey: .sshHost) ?? ""
        self.remoteBridgePath = try container.decodeIfPresent(String.self, forKey: .remoteBridgePath) ?? defaultBridgeBinary
        self.bridgePath = try container.decodeIfPresent(String.self, forKey: .bridgePath) ?? defaultBridgeBinary
        self.previewMode = try container.decodeIfPresent(PreviewMode.self, forKey: .previewMode) ?? .richHTML
        self.showInMenuBar = try container.decodeIfPresent(Bool.self, forKey: .showInMenuBar) ?? true
    }

    public static let launchAgentLabel = companionAppID

    public static func defaultLaunchAgentURL(
        homeDirectory: URL = FileManager.default.homeDirectoryForCurrentUser
    ) -> URL {
        homeDirectory
            .appendingPathComponent("Library/LaunchAgents", isDirectory: true)
            .appendingPathComponent("\(launchAgentLabel).plist")
    }

    public static func launchAgentPlistData(appBundlePath: String) throws -> Data {
        let plist: [String: Any] = [
            "Label": launchAgentLabel,
            "ProgramArguments": ["/usr/bin/open", "-a", appBundlePath],
            "RunAtLoad": true,
        ]
        return try PropertyListSerialization.data(
            fromPropertyList: plist,
            format: .xml,
            options: 0
        )
    }

    public var connectionSummary: String {
        switch mode {
        case .local:
            return "Local"
        case .ssh:
            let host = sshHost.trimmingCharacters(in: .whitespacesAndNewlines)
            return host.isEmpty ? "SSH" : "SSH: \(host)"
        }
    }

    public static func defaultConfigURL(
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) -> URL {
        if let override = environment["GCN_MACOS_CONFIG_DIR"], !override.isEmpty {
            return URL(fileURLWithPath: override, isDirectory: true)
                .appendingPathComponent("companion.json")
        }
        let appSupport = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support", isDirectory: true)
        return appSupport
            .appendingPathComponent("GnomeClipNotesCompanion", isDirectory: true)
            .appendingPathComponent("companion.json")
    }

    public static func load() -> ClientConfig {
        load(from: defaultConfigURL())
    }

    public static func load(from url: URL) -> ClientConfig {
        guard let data = try? Data(contentsOf: url) else {
            return ClientConfig()
        }
        return (try? JSONDecoder().decode(ClientConfig.self, from: data)) ?? ClientConfig()
    }

    public func save() throws {
        try save(to: Self.defaultConfigURL())
    }

    public func save(to url: URL) throws {
        let fm = FileManager.default
        let parent = url.deletingLastPathComponent()
        try fm.createDirectory(
            at: parent,
            withIntermediateDirectories: true,
            attributes: [.posixPermissions: 0o700]
        )
        try? fm.setAttributes([.posixPermissions: 0o700], ofItemAtPath: parent.path)

        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        let data = try encoder.encode(self)

        let tempURL = parent.appendingPathComponent("\(url.lastPathComponent).tmp.\(UUID().uuidString)")
        let created = fm.createFile(
            atPath: tempURL.path,
            contents: data,
            attributes: [.posixPermissions: 0o600]
        )
        guard created else {
            throw NSError(
                domain: "GnomeClipNotesCompanion.Config",
                code: 1,
                userInfo: [NSLocalizedDescriptionKey: "Cannot create temporary configuration file."]
            )
        }
        try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: tempURL.path)

        let result = tempURL.path.withCString { src in
            url.path.withCString { dst in
                rename(src, dst)
            }
        }
        guard result == 0 else {
            let errCode = errno
            try? fm.removeItem(at: tempURL)
            throw NSError(
                domain: NSPOSIXErrorDomain,
                code: Int(errCode),
                userInfo: [NSLocalizedDescriptionKey: "Cannot replace configuration file: \(String(cString: strerror(errCode)))"]
            )
        }
        try? fm.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
    }
}
