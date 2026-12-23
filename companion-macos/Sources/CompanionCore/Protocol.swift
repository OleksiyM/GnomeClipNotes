import Foundation

public struct PingResult: Codable, Equatable, Sendable {
    public let version: String
    public let maxContent: Int

    enum CodingKeys: String, CodingKey {
        case version
        case maxContent = "max_content"
    }

    public init(version: String, maxContent: Int) {
        self.version = version
        self.maxContent = maxContent
    }
}

public struct Folder: Codable, Equatable, Sendable, Identifiable {
    public let id: Int64
    public let name: String
    public let itemCount: Int64
    public let position: Int64

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case itemCount = "item_count"
        case position
    }

    public init(id: Int64, name: String, itemCount: Int64, position: Int64) {
        self.id = id
        self.name = name
        self.itemCount = itemCount
        self.position = position
    }
}

public struct SearchItem: Codable, Equatable, Sendable, Identifiable {
    public let id: Int64
    public let folderId: Int64
    public let folderName: String
    public let title: String
    public let snippet: String
    public let kind: String
    public let origin: String
    public let source: String
    public let createdAt: Int64
    public let updatedAt: Int64
    public let copiedAt: Int64
    public let pinnedAt: Int64

    enum CodingKeys: String, CodingKey {
        case id
        case folderId = "folder_id"
        case folderName = "folder_name"
        case title
        case snippet
        case kind
        case origin
        case source
        case createdAt = "created_at"
        case updatedAt = "updated_at"
        case copiedAt = "copied_at"
        case pinnedAt = "pinned_at"
    }

    public init(
        id: Int64,
        folderId: Int64,
        folderName: String,
        title: String,
        snippet: String,
        kind: String,
        origin: String,
        source: String,
        createdAt: Int64,
        updatedAt: Int64,
        copiedAt: Int64,
        pinnedAt: Int64 = 0
    ) {
        self.id = id
        self.folderId = folderId
        self.folderName = folderName
        self.title = title
        self.snippet = snippet
        self.kind = kind
        self.origin = origin
        self.source = source
        self.createdAt = createdAt
        self.updatedAt = updatedAt
        self.copiedAt = copiedAt
        self.pinnedAt = pinnedAt
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decode(Int64.self, forKey: .id)
        self.folderId = try c.decode(Int64.self, forKey: .folderId)
        self.folderName = try c.decodeIfPresent(String.self, forKey: .folderName) ?? ""
        self.title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        self.snippet = try c.decodeIfPresent(String.self, forKey: .snippet) ?? ""
        self.kind = try c.decodeIfPresent(String.self, forKey: .kind) ?? "text"
        self.origin = try c.decodeIfPresent(String.self, forKey: .origin) ?? ""
        self.source = try c.decodeIfPresent(String.self, forKey: .source) ?? ""
        self.createdAt = try c.decodeIfPresent(Int64.self, forKey: .createdAt) ?? 0
        self.updatedAt = try c.decodeIfPresent(Int64.self, forKey: .updatedAt) ?? 0
        self.copiedAt = try c.decodeIfPresent(Int64.self, forKey: .copiedAt) ?? 0
        self.pinnedAt = try c.decodeIfPresent(Int64.self, forKey: .pinnedAt) ?? 0
    }
}

public struct ItemDetail: Codable, Equatable, Sendable, Identifiable {
    public let id: Int64
    public let folderId: Int64
    public let title: String
    public let content: String
    public let updatedAt: Int64
    public let createdAt: Int64
    public let pinnedAt: Int64
    public let revision: String

    enum CodingKeys: String, CodingKey {
        case id
        case folderId = "folder_id"
        case title
        case content
        case updatedAt = "updated_at"
        case createdAt = "created_at"
        case pinnedAt = "pinned_at"
        case revision
    }

    public init(
        id: Int64,
        folderId: Int64,
        title: String,
        content: String,
        updatedAt: Int64,
        createdAt: Int64,
        pinnedAt: Int64 = 0,
        revision: String
    ) {
        self.id = id
        self.folderId = folderId
        self.title = title
        self.content = content
        self.updatedAt = updatedAt
        self.createdAt = createdAt
        self.pinnedAt = pinnedAt
        self.revision = revision
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decode(Int64.self, forKey: .id)
        self.folderId = try c.decode(Int64.self, forKey: .folderId)
        self.title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        self.content = try c.decodeIfPresent(String.self, forKey: .content) ?? ""
        self.updatedAt = try c.decodeIfPresent(Int64.self, forKey: .updatedAt) ?? 0
        self.createdAt = try c.decodeIfPresent(Int64.self, forKey: .createdAt) ?? 0
        self.pinnedAt = try c.decodeIfPresent(Int64.self, forKey: .pinnedAt) ?? 0
        self.revision = try c.decode(String.self, forKey: .revision)
    }
}

public struct ItemDetails: Codable, Equatable, Sendable, Identifiable {
    public let id: Int64
    public let folderId: Int64
    public let folderName: String
    public let title: String
    public let kind: String
    public let origin: String
    public let source: String
    public let sourceId: String
    public let createdAt: Int64
    public let updatedAt: Int64
    public let copiedAt: Int64
    public let pinnedAt: Int64
    public let charCount: Int
    public let wordCount: Int
    public let categoryName: String?
    public let subcategoryName: String?
    public let comment: String?

    enum CodingKeys: String, CodingKey {
        case id
        case folderId = "folder_id"
        case folderName = "folder_name"
        case title
        case kind
        case origin
        case source
        case sourceId = "source_id"
        case createdAt = "created_at"
        case updatedAt = "updated_at"
        case copiedAt = "copied_at"
        case pinnedAt = "pinned_at"
        case charCount = "char_count"
        case wordCount = "word_count"
        case categoryName = "category_name"
        case subcategoryName = "subcategory_name"
        case comment
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decode(Int64.self, forKey: .id)
        self.folderId = try c.decode(Int64.self, forKey: .folderId)
        self.folderName = try c.decodeIfPresent(String.self, forKey: .folderName) ?? ""
        self.title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        self.kind = try c.decodeIfPresent(String.self, forKey: .kind) ?? "text"
        self.origin = try c.decodeIfPresent(String.self, forKey: .origin) ?? ""
        self.source = try c.decodeIfPresent(String.self, forKey: .source) ?? ""
        self.sourceId = try c.decodeIfPresent(String.self, forKey: .sourceId) ?? ""
        self.createdAt = try c.decodeIfPresent(Int64.self, forKey: .createdAt) ?? 0
        self.updatedAt = try c.decodeIfPresent(Int64.self, forKey: .updatedAt) ?? 0
        self.copiedAt = try c.decodeIfPresent(Int64.self, forKey: .copiedAt) ?? 0
        self.pinnedAt = try c.decodeIfPresent(Int64.self, forKey: .pinnedAt) ?? 0
        self.charCount = try c.decodeIfPresent(Int.self, forKey: .charCount) ?? 0
        self.wordCount = try c.decodeIfPresent(Int.self, forKey: .wordCount) ?? 0
        self.categoryName = try c.decodeIfPresent(String.self, forKey: .categoryName)
        self.subcategoryName = try c.decodeIfPresent(String.self, forKey: .subcategoryName)
        self.comment = try c.decodeIfPresent(String.self, forKey: .comment)
    }
}

public struct Subcategory: Codable, Equatable, Sendable, Identifiable {
    public let id: Int64
    public let name: String

    public init(id: Int64, name: String) {
        self.id = id
        self.name = name
    }
}

public struct Category: Codable, Equatable, Sendable, Identifiable {
    public let id: Int64
    public let name: String
    public let children: [Subcategory]

    enum CodingKeys: String, CodingKey {
        case id
        case name
        case children
    }

    public init(id: Int64, name: String, children: [Subcategory] = []) {
        self.id = id
        self.name = name
        self.children = children
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decode(Int64.self, forKey: .id)
        self.name = try c.decode(String.self, forKey: .name)
        self.children = try c.decodeIfPresent([Subcategory].self, forKey: .children) ?? []
    }
}

public struct FiltersResult: Codable, Equatable, Sendable {
    public let sources: [String]
    public let classificationEnabled: Bool
    public let commentsEnabled: Bool
    public let categories: [Category]

    enum CodingKeys: String, CodingKey {
        case sources
        case classificationEnabled = "classification_enabled"
        case commentsEnabled = "comments_enabled"
        case categories
    }

    public init(
        sources: [String] = [],
        classificationEnabled: Bool = false,
        commentsEnabled: Bool = false,
        categories: [Category] = []
    ) {
        self.sources = sources
        self.classificationEnabled = classificationEnabled
        self.commentsEnabled = commentsEnabled
        self.categories = categories
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.sources = try c.decodeIfPresent([String].self, forKey: .sources) ?? []
        self.classificationEnabled = try c.decodeIfPresent(Bool.self, forKey: .classificationEnabled) ?? false
        self.commentsEnabled = try c.decodeIfPresent(Bool.self, forKey: .commentsEnabled) ?? false
        self.categories = try c.decodeIfPresent([Category].self, forKey: .categories) ?? []
    }
}

public struct SaveResult: Codable, Equatable, Sendable {
    public let id: Int64
    public let revision: String
    public let updatedAt: Int64

    enum CodingKeys: String, CodingKey {
        case id
        case revision
        case updatedAt = "updated_at"
    }
}

public struct RenameResult: Codable, Equatable, Sendable {
    public let id: Int64
    public let folderId: Int64
    public let title: String
    public let revision: String
    public let updatedAt: Int64

    enum CodingKeys: String, CodingKey {
        case id
        case folderId = "folder_id"
        case title
        case revision
        case updatedAt = "updated_at"
    }
}

public struct MoveResult: Codable, Equatable, Sendable {
    public let id: Int64
    public let folderId: Int64
    public let pinnedAt: Int64
    public let revision: String
    public let updatedAt: Int64

    enum CodingKeys: String, CodingKey {
        case id
        case folderId = "folder_id"
        case pinnedAt = "pinned_at"
        case revision
        case updatedAt = "updated_at"
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.id = try c.decode(Int64.self, forKey: .id)
        self.folderId = try c.decode(Int64.self, forKey: .folderId)
        self.pinnedAt = try c.decodeIfPresent(Int64.self, forKey: .pinnedAt) ?? 0
        self.revision = try c.decode(String.self, forKey: .revision)
        self.updatedAt = try c.decodeIfPresent(Int64.self, forKey: .updatedAt) ?? 0
    }
}

public struct FoldersResponse: Codable, Equatable, Sendable {
    public let folders: [Folder]
}

public struct SearchResponse: Codable, Equatable, Sendable {
    public let items: [SearchItem]
}

public struct ConflictDetails: Codable, Equatable, Sendable, Identifiable {
    public let currentRevision: String
    public let title: String
    public let content: String
    public let updatedAt: Int64

    public var id: String { currentRevision }

    enum CodingKeys: String, CodingKey {
        case currentRevision = "current_revision"
        case title
        case content
        case updatedAt = "updated_at"
    }

    public init(currentRevision: String, title: String, content: String, updatedAt: Int64) {
        self.currentRevision = currentRevision
        self.title = title
        self.content = content
        self.updatedAt = updatedAt
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.currentRevision = try c.decode(String.self, forKey: .currentRevision)
        self.title = try c.decodeIfPresent(String.self, forKey: .title) ?? ""
        self.content = try c.decodeIfPresent(String.self, forKey: .content) ?? ""
        self.updatedAt = try c.decodeIfPresent(Int64.self, forKey: .updatedAt) ?? 0
    }
}

public struct BridgeErrorInfo: Error, LocalizedError, Equatable, Sendable, Decodable {
    public let code: String
    public let message: String
    public let conflictDetails: ConflictDetails?

    enum CodingKeys: String, CodingKey {
        case code
        case message
        case details
    }

    public init(code: String, message: String, conflictDetails: ConflictDetails? = nil) {
        self.code = code
        self.message = message
        self.conflictDetails = conflictDetails
    }

    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        let code = try c.decode(String.self, forKey: .code)
        let message = try c.decodeIfPresent(String.self, forKey: .message) ?? code
        self.code = code
        self.message = message
        if code == "CONFLICT" {
            self.conflictDetails = try? c.decodeIfPresent(ConflictDetails.self, forKey: .details)
        } else {
            self.conflictDetails = nil
        }
    }

    public var errorDescription: String? {
        message.isEmpty ? code : message
    }

    public static func disconnected(_ message: String) -> BridgeErrorInfo {
        BridgeErrorInfo(code: "DISCONNECTED", message: message)
    }

    public static func protocolError(_ message: String) -> BridgeErrorInfo {
        BridgeErrorInfo(code: "PROTOCOL_ERROR", message: message)
    }
}

public enum DateFilterPreset: String, CaseIterable, Sendable, Identifiable {
    case anyTime
    case today
    case yesterday
    case thisWeek
    case last30Days
    case custom

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .anyTime:
            return "Any time"
        case .today:
            return "Today"
        case .yesterday:
            return "Yesterday"
        case .thisWeek:
            return "This week"
        case .last30Days:
            return "Last 30 days"
        case .custom:
            return "Custom range"
        }
    }
}

public func computeDateRange(
    preset: DateFilterPreset,
    customFrom: Date? = nil,
    customTo: Date? = nil,
    now: Date = Date(),
    calendar: Calendar = .current
) -> (since: Int64, until: Int64) {
    let startOfToday = calendar.startOfDay(for: now)
    switch preset {
    case .anyTime:
        return (0, 0)
    case .today:
        return (Int64(startOfToday.timeIntervalSince1970), 0)
    case .yesterday:
        let startOfYesterday = calendar.date(byAdding: .day, value: -1, to: startOfToday) ?? startOfToday
        let endOfYesterday = Int64(startOfToday.timeIntervalSince1970) - 1
        return (Int64(startOfYesterday.timeIntervalSince1970), max(0, endOfYesterday))
    case .thisWeek:
        // ISO Monday start matching src/date_picker.rs (day_of_week 1=Mon..7=Sun).
        let weekday = calendar.component(.weekday, from: startOfToday)
        let daysSinceMonday = (weekday + 5) % 7
        let startOfWeek = calendar.date(byAdding: .day, value: -daysSinceMonday, to: startOfToday) ?? startOfToday
        return (Int64(startOfWeek.timeIntervalSince1970), 0)
    case .last30Days:
        let since = Int64(now.timeIntervalSince1970) - 30 * 86_400
        return (max(0, since), 0)
    case .custom:
        let since: Int64
        if let from = customFrom {
            since = max(0, Int64(calendar.startOfDay(for: from).timeIntervalSince1970))
        } else {
            since = 0
        }
        let until: Int64
        if let to = customTo {
            let startOfTo = calendar.startOfDay(for: to)
            until = max(0, Int64(startOfTo.timeIntervalSince1970) + 86_399)
        } else {
            until = 0
        }
        if since > 0 && until > 0 && until < since {
            return (0, 0)
        }
        return (since, until)
    }
}

public struct SearchParams: Equatable, Sendable {
    public var query: String
    public var folderId: Int64?
    public var kind: String
    public var source: String
    public var since: Int64
    public var until: Int64
    public var pinned: Bool?
    public var categoryId: Int64?
    public var subcategoryId: Int64?
    public var comment: String
    public var limit: Int64
    public var offset: Int64

    public init(
        query: String = "",
        folderId: Int64? = nil,
        kind: String = "",
        source: String = "",
        since: Int64 = 0,
        until: Int64 = 0,
        pinned: Bool? = nil,
        categoryId: Int64? = nil,
        subcategoryId: Int64? = nil,
        comment: String = "",
        limit: Int64 = 100,
        offset: Int64 = 0
    ) {
        self.query = query
        self.folderId = folderId
        self.kind = kind
        self.source = source
        self.since = since
        self.until = until
        self.pinned = pinned
        self.categoryId = categoryId
        self.subcategoryId = subcategoryId
        self.comment = comment
        self.limit = limit
        self.offset = offset
    }

    public func toJSONObject() -> [String: Any] {
        var dict: [String: Any] = ["include_history": false]
        if !query.isEmpty {
            dict["query"] = query
        }
        if let folderId {
            dict["folder_id"] = folderId
        }
        if !kind.isEmpty {
            dict["kind"] = kind
        }
        if !source.isEmpty {
            dict["source"] = source
        }
        if since > 0 {
            dict["since"] = since
        }
        if until > 0 {
            dict["until"] = until
        }
        if let pinned {
            dict["pinned"] = pinned
        }
        if let categoryId {
            dict["category_id"] = categoryId
        }
        if let subcategoryId {
            dict["subcategory_id"] = subcategoryId
        }
        if !comment.isEmpty {
            dict["comment"] = comment
        }
        dict["limit"] = limit <= 0 ? Int64(100) : limit
        dict["offset"] = max(Int64(0), offset)
        return dict
    }

    public var activeFilterCount: Int {
        (kind.isEmpty ? 0 : 1)
            + (source.isEmpty ? 0 : 1)
            + ((since > 0 || until > 0) ? 1 : 0)
            + (pinned != nil ? 1 : 0)
            + ((categoryId != nil || subcategoryId != nil) ? 1 : 0)
            + (comment.isEmpty ? 0 : 1)
    }

    public var hasActiveFilters: Bool {
        activeFilterCount > 0
    }
}

public func expandLeadingTilde(_ input: String, home: String = NSHomeDirectory()) -> String {
    if input == "~" {
        return home
    }
    if input.hasPrefix("~/") {
        let rest = String(input.dropFirst(2))
        return (home as NSString).appendingPathComponent(rest)
    }
    return input
}

public func resolveLocalBridgePath(
    _ raw: String,
    home: String = NSHomeDirectory(),
    pathEnv: String = ProcessInfo.processInfo.environment["PATH"] ?? "",
    isExecutable: (String) -> Bool = { FileManager.default.isExecutableFile(atPath: $0) }
) -> String {
    let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
    if !trimmed.isEmpty && trimmed != defaultBridgeBinary {
        return expandLeadingTilde(trimmed, home: home)
    }
    for dir in pathEnv.split(separator: ":") where !dir.isEmpty {
        let candidate = (String(dir) as NSString).appendingPathComponent(defaultBridgeBinary)
        if isExecutable(candidate) {
            return candidate
        }
    }
    let fallbacks = [
        (home as NSString).appendingPathComponent("Applications/GnomeClipNotes/\(defaultBridgeBinary)"),
        (home as NSString).appendingPathComponent(".local/bin/\(defaultBridgeBinary)"),
        "/opt/homebrew/bin/\(defaultBridgeBinary)",
        "/usr/local/bin/\(defaultBridgeBinary)",
    ]
    for candidate in fallbacks where isExecutable(candidate) {
        return candidate
    }
    return defaultBridgeBinary
}

public func validateSSHHost(_ host: String) throws -> String {
    let trimmed = host.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.isEmpty {
        throw BridgeErrorInfo.disconnected("SSH host is empty. Configure an SSH host such as user@host.")
    }
    if trimmed.hasPrefix("-") {
        throw BridgeErrorInfo.disconnected("Invalid SSH host: cannot start with '-'.")
    }
    for scalar in trimmed.unicodeScalars {
        if CharacterSet.whitespacesAndNewlines.contains(scalar) || CharacterSet.controlCharacters.contains(scalar) {
            throw BridgeErrorInfo.disconnected("Invalid SSH host: cannot contain whitespace or control characters.")
        }
    }
    return trimmed
}

public func quotePosixShellArg(_ value: String) -> String {
    "'" + value.replacingOccurrences(of: "'", with: "'\\''") + "'"
}

public func buildRemoteBridgeCommand(_ remotePath: String) throws -> String {
    let raw = remotePath.trimmingCharacters(in: .whitespacesAndNewlines)
    for ch in raw {
        if ch == "\0" || ch == "\r" || ch == "\n" {
            throw BridgeErrorInfo.disconnected("Invalid remote bridge path: control characters are not allowed.")
        }
    }

    let dbusSetup = "if [ -z \"$DBUS_SESSION_BUS_ADDRESS\" ] && [ -S \"/run/user/$(id -u)/bus\" ]; then "
        + "export DBUS_SESSION_BUS_ADDRESS=\"unix:path=/run/user/$(id -u)/bus\"; "
        + "fi"

    if raw.isEmpty || raw == defaultBridgeBinary {
        return "\(dbusSetup); "
            + "if command -v gnome-clip-notes >/dev/null 2>&1; then exec gnome-clip-notes --bridge; "
            + "elif [ -x \"$HOME/Applications/GnomeClipNotes/gnome-clip-notes\" ]; then exec \"$HOME/Applications/GnomeClipNotes/gnome-clip-notes\" --bridge; "
            + "elif [ -x \"$HOME/.local/bin/gnome-clip-notes\" ]; then exec \"$HOME/.local/bin/gnome-clip-notes\" --bridge; "
            + "else echo \"gnome-clip-notes not found on remote host\" >&2; exit 127; fi"
    }

    if raw == "~" {
        throw BridgeErrorInfo.disconnected("Invalid remote bridge path: path must point to an executable file.")
    }

    let remoteExec: String
    if raw.hasPrefix("~/") {
        remoteExec = "\"$HOME\"/\(quotePosixShellArg(String(raw.dropFirst(2))))"
    } else {
        remoteExec = quotePosixShellArg(raw)
    }
    return "\(dbusSetup); exec \(remoteExec) --bridge"
}

public func findTrashFolder(in folders: [Folder]) -> Folder? {
    folders.first { $0.id >= 2 && $0.name.lowercased() == "trash" }
}

public func filterGlobalTrash(_ items: [SearchItem], selectedFolderId: Int64?) -> [SearchItem] {
    if selectedFolderId != nil {
        return items
    }
    return items.filter { $0.folderName.lowercased() != "trash" }
}

public func contentCounts(_ text: String) -> (chars: Int, words: Int) {
    let chars = text.count
    var words = 0
    var inWord = false
    for ch in text {
        if ch.isWhitespace {
            inWord = false
        } else if !inWord {
            inWord = true
            words += 1
        }
    }
    return (chars, words)
}

public func formatDate(_ unixSeconds: Int64, timeZone: TimeZone = .current) -> String {
    guard unixSeconds > 0 else {
        return ""
    }
    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: "en_US_POSIX")
    formatter.timeZone = timeZone
    formatter.dateFormat = "yyyy-MM-dd HH:mm"
    return formatter.string(from: Date(timeIntervalSince1970: TimeInterval(unixSeconds)))
}
