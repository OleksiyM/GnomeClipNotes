import AppKit
import CompanionCore
import Foundation
import SwiftUI

public enum EditorTab: String, CaseIterable, Identifiable {
    case editor
    case preview

    public var id: String { rawValue }

    public var displayName: String {
        switch self {
        case .editor: return "Editor"
        case .preview: return "Preview"
        }
    }
}

public enum UpdateCheckStatus: Equatable {
    case idle
    case checking
    case upToDate(current: String)
    case updateAvailable(latest: String, url: URL)
    case failed(String)
}

@MainActor
public final class AppModel: ObservableObject {
    // Configuration & connection
    @Published public var config: ClientConfig
    @Published public var isConnected: Bool = false
    @Published public var isConnecting: Bool = false
    @Published public var serverVersion: String = ""
    @Published public var maxContent: Int = 1_048_576
    @Published public var statusBanner: String?

    // Folders & metadata
    @Published public var folders: [Folder] = []
    @Published public var filtersMetadata: FiltersResult = FiltersResult()

    // Query & filter state
    @Published public var selectedFolderId: Int64? = nil
    @Published public var searchQuery: String = ""
    @Published public var filterKind: String = ""
    @Published public var filterDatePreset: DateFilterPreset = .anyTime
    @Published public var customDateFrom: Date = Date()
    @Published public var customDateTo: Date = Date()
    @Published public var filterSource: String = ""
    @Published public var filterPinned: Bool? = nil
    @Published public var filterCategoryId: Int64? = nil
    @Published public var filterSubcategoryId: Int64? = nil
    @Published public var filterComment: String = ""

    // Items list
    @Published public var items: [SearchItem] = []
    @Published public var isLoadingItems: Bool = false
    @Published public var hasMoreItems: Bool = false
    @Published public var isLoadingMore: Bool = false

    // Active editor state
    @Published public var activeItemId: Int64? = nil
    @Published public var isCreatingNewNote: Bool = false
    @Published public var activeRevision: String = ""
    @Published public var activeFolderId: Int64 = 1
    @Published public var activeTitle: String = ""
    @Published public var savedContent: String = ""
    @Published public var editorContent: String = ""
    @Published public var editorTab: EditorTab = .editor
    @Published public var isSaving: Bool = false

    // UI sheets, alerts & feedback
    @Published public var showConnectionSettings: Bool = false
    @Published public var showSaveNewSheet: Bool = false
    @Published public var showRenameSheet: Bool = false
    @Published public var showMoveSheet: Bool = false
    @Published public var showDirtyAlert: Bool = false
    @Published public var activeConflict: ConflictDetails? = nil
    @Published public var activeDetails: ItemDetails? = nil
    @Published public var errorAlertMessage: String? = nil
    @Published public var copyFeedback: Bool = false
    @Published public var searchFocusToken: Int = 0
    @Published public var updateStatus: UpdateCheckStatus = .idle

    private var bridge: BridgeClient?
    private var connectionGeneration: UInt64 = 0
    private var searchDebounceTask: Task<Void, Never>?
    private var changedDebounceTask: Task<Void, Never>?
    private var copyFeedbackTask: Task<Void, Never>?
    private var pendingDirtyAction: (() -> Void)?
    private var hasStarted = false
    private var nextOffset: Int64 = 0
    private var searchGeneration: UInt64 = 0
    private let pageSize: Int64 = 200

    public init(config: ClientConfig = ClientConfig.load()) {
        self.config = config
    }

    // MARK: - Computed properties

    public var isDirty: Bool {
        if isCreatingNewNote {
            return !editorContent.isEmpty
        }
        guard activeItemId != nil else { return false }
        return editorContent != savedContent
    }

    public var canSave: Bool {
        guard isConnected, !isSaving else { return false }
        if isCreatingNewNote {
            return !editorContent.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        }
        return activeItemId != nil && isDirty
    }

    public var hasOpenEditor: Bool {
        activeItemId != nil || isCreatingNewNote
    }

    public var counts: (chars: Int, words: Int) {
        contentCounts(editorContent)
    }

    public var trashFolder: Folder? {
        findTrashFolder(in: folders)
    }

    public var selectedFolderName: String {
        guard let selectedFolderId else { return "All Notes" }
        return folders.first(where: { $0.id == selectedFolderId })?.name ?? "Folder"
    }

    public var activeFolderName: String {
        if isCreatingNewNote {
            let targetId = defaultNewNoteFolderId
            return folders.first(where: { $0.id == targetId })?.name ?? "Notes"
        }
        return folders.first(where: { $0.id == activeFolderId })?.name ?? "Notes"
    }

    public var defaultNewNoteFolderId: Int64 {
        if let selectedFolderId,
           let folder = folders.first(where: { $0.id == selectedFolderId }),
           folder.name.lowercased() != "trash" {
            return folder.id
        }
        return 1
    }

    public var suggestedNewNoteTitle: String {
        let lines = editorContent
            .components(separatedBy: .newlines)
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
        guard let first = lines.first(where: { !$0.isEmpty }) else {
            return "Untitled Note"
        }
        let cleaned = first.hasPrefix("#")
            ? first.drop(while: { $0 == "#" || $0 == " " }).description
            : first
        if cleaned.isEmpty { return "Untitled Note" }
        if cleaned.count <= 60 { return cleaned }
        let idx = cleaned.index(cleaned.startIndex, offsetBy: 60)
        return String(cleaned[..<idx]).trimmingCharacters(in: .whitespaces)
    }

    public func makeSearchParams(offset: Int64 = 0) -> SearchParams {
        let range = computeDateRange(
            preset: filterDatePreset,
            customFrom: customDateFrom,
            customTo: customDateTo
        )
        return SearchParams(
            query: searchQuery.trimmingCharacters(in: .whitespacesAndNewlines),
            folderId: selectedFolderId,
            kind: filterKind,
            source: filterSource,
            since: range.since,
            until: range.until,
            pinned: filterPinned,
            categoryId: filtersMetadata.classificationEnabled ? filterCategoryId : nil,
            subcategoryId: filtersMetadata.classificationEnabled ? filterSubcategoryId : nil,
            comment: filtersMetadata.commentsEnabled
                ? filterComment.trimmingCharacters(in: .whitespacesAndNewlines)
                : "",
            limit: pageSize,
            offset: offset
        )
    }

    public var currentSearchParams: SearchParams {
        makeSearchParams(offset: 0)
    }

    public var sidebarCountText: String {
        if hasSearchOrFilters {
            let count = items.count
            let noun = count == 1 ? "note" : "notes"
            if hasMoreItems {
                return "\(count)+ matching \(noun)"
            }
            return "\(count) matching \(noun)"
        }

        if let selectedFolderId,
           let folder = folders.first(where: { $0.id == selectedFolderId }) {
            let total = folder.itemCount
            let noun = total == 1 ? "note" : "notes"
            return "\(total) \(noun)"
        }

        if selectedFolderId == nil && !folders.isEmpty {
            let total = folders
                .filter { $0.name.lowercased() != "trash" }
                .reduce(Int64(0)) { $0 + $1.itemCount }
            let noun = total == 1 ? "note" : "notes"
            return "\(total) \(noun)"
        }

        let count = items.count
        let noun = count == 1 ? "note" : "notes"
        return hasMoreItems ? "\(count)+ \(noun)" : "\(count) \(noun)"
    }

    public var activeFilterCount: Int {
        currentSearchParams.activeFilterCount
    }

    public var hasSearchOrFilters: Bool {
        !searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || activeFilterCount > 0
    }

    public var windowTitle: String {
        if isCreatingNewNote {
            return isDirty ? "• New Note" : "New Note"
        }
        if activeItemId != nil {
            let base = activeTitle.isEmpty ? "Untitled" : activeTitle
            return isDirty ? "• \(base)" : base
        }
        return companionAppName
    }

    public var windowSubtitle: String {
        if hasOpenEditor {
            return "\(activeFolderName) · \(config.connectionSummary)"
        }
        if isConnected {
            return config.connectionSummary
        }
        if isConnecting {
            return "Connecting… · \(config.connectionSummary)"
        }
        return "Offline · \(config.connectionSummary)"
    }

    public var connectionTooltip: String {
        if isConnected {
            let ver = serverVersion.isEmpty ? "" : " (v\(serverVersion))"
            return "Connected · \(config.connectionSummary)\(ver)"
        }
        if isConnecting {
            return "Connecting… · \(config.connectionSummary)"
        }
        return "Offline · \(config.connectionSummary)"
    }

    public var needsInitialSSHSetup: Bool {
        config.mode == .ssh
            && config.sshHost.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && !isConnected
            && !isConnecting
            && !hasOpenEditor
    }

    public var appVersion: String {
        (Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String) ?? "1.8.0"
    }

    // MARK: - Lifecycle & connection

    public func startIfNeeded() {
        guard !hasStarted else { return }
        hasStarted = true
        if config.mode == .ssh && config.sshHost.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            statusBanner = nil
            return
        }
        connect()
    }

    public func connect() {
        disconnect()
        if config.mode == .ssh && config.sshHost.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            statusBanner = "Configure an SSH host to connect."
            showConnectionSettings = true
            return
        }

        connectionGeneration += 1
        let gen = connectionGeneration
        isConnecting = true
        isConnected = false
        statusBanner = nil

        do {
            let client = try BridgeClient.connect(config: config) { [weak self] event in
                Task { @MainActor [weak self] in
                    self?.handleBridgeEvent(event, generation: gen)
                }
            }
            bridge = client
        } catch {
            isConnecting = false
            isConnected = false
            statusBanner = error.localizedDescription
        }
    }

    public func reconnect() {
        connect()
    }

    public func disconnect() {
        connectionGeneration += 1
        searchDebounceTask?.cancel()
        changedDebounceTask?.cancel()
        let existing = bridge
        bridge = nil
        existing?.close()
        isConnected = false
        isConnecting = false
    }

    public func updateConnectionConfig(_ newConfig: ClientConfig) {
        let connectionChanged =
            newConfig.mode != config.mode
            || newConfig.sshHost != config.sshHost
            || newConfig.remoteBridgePath != config.remoteBridgePath
            || newConfig.bridgePath != config.bridgePath
        config = newConfig
        do {
            try newConfig.save()
        } catch {
            errorAlertMessage = "Failed to save settings: \(error.localizedDescription)"
        }
        if connectionChanged || !isConnected {
            connect()
        }
    }

    public func setPreviewMode(_ mode: PreviewMode) {
        config.previewMode = mode
        do {
            try config.save()
        } catch {
            errorAlertMessage = "Failed to save settings: \(error.localizedDescription)"
        }
    }

    private func handleBridgeEvent(_ event: BridgeEvent, generation: UInt64) {
        guard generation == connectionGeneration else { return }
        switch event {
        case .connected(let ping):
            isConnecting = false
            isConnected = true
            serverVersion = ping.version
            maxContent = ping.maxContent
            statusBanner = nil
            refreshAll()
        case .changed:
            changedDebounceTask?.cancel()
            changedDebounceTask = Task { @MainActor [weak self] in
                try? await Task.sleep(nanoseconds: 200_000_000)
                guard !Task.isCancelled, let self, self.isConnected else { return }
                self.refreshAll()
                await self.refreshActiveItemIfClean()
            }
        case .disconnected(let reason):
            isConnecting = false
            isConnected = false
            statusBanner = reason
        }
    }

    // MARK: - Refreshing data

    public func refreshAll() {
        guard let bridge, isConnected else { return }
        Task { @MainActor in
            do {
                let response: FoldersResponse = try await bridge.call("list_folders", params: ["include_history": false])
                folders = response.folders
                if let selectedFolderId, !folders.contains(where: { $0.id == selectedFolderId }) {
                    self.selectedFolderId = nil
                }
            } catch {
                handleCallError(error)
            }
        }
        Task { @MainActor in
            do {
                let filters: FiltersResult = try await bridge.call("list_filters", params: [:])
                filtersMetadata = filters
                if !filters.sources.contains(filterSource) {
                    filterSource = ""
                }
                if !filters.classificationEnabled {
                    filterCategoryId = nil
                    filterSubcategoryId = nil
                } else if let catId = filterCategoryId,
                          !filters.categories.contains(where: { $0.id == catId }) {
                    filterCategoryId = nil
                    filterSubcategoryId = nil
                }
            } catch {
                handleCallError(error)
            }
        }
        refreshItems()
    }

    public func scheduleSearchRefresh() {
        searchDebounceTask?.cancel()
        searchDebounceTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 150_000_000)
            guard !Task.isCancelled, let self else { return }
            self.refreshItems()
        }
    }

    public func refreshItems() {
        searchGeneration += 1
        let gen = searchGeneration
        nextOffset = 0
        hasMoreItems = false
        isLoadingMore = false

        guard let bridge, isConnected else {
            items = []
            isLoadingItems = false
            return
        }
        isLoadingItems = true
        let params = makeSearchParams(offset: 0).toJSONObject()
        let folderScope = selectedFolderId
        let limitInt = Int(pageSize)
        Task { @MainActor in
            defer {
                if gen == searchGeneration {
                    isLoadingItems = false
                }
            }
            do {
                let response: SearchResponse = try await bridge.call("search_items", params: params)
                guard gen == searchGeneration else { return }
                nextOffset = Int64(response.items.count)
                hasMoreItems = response.items.count >= limitInt
                items = filterGlobalTrash(response.items, selectedFolderId: folderScope)
            } catch {
                guard gen == searchGeneration else { return }
                handleCallError(error)
            }
        }
    }

    public func loadMoreItems() {
        guard let bridge, isConnected, hasMoreItems, !isLoadingItems, !isLoadingMore else {
            return
        }
        let gen = searchGeneration
        let offset = nextOffset
        let folderScope = selectedFolderId
        let limitInt = Int(pageSize)
        let params = makeSearchParams(offset: offset).toJSONObject()
        isLoadingMore = true
        Task { @MainActor in
            defer {
                if gen == searchGeneration {
                    isLoadingMore = false
                }
            }
            do {
                let response: SearchResponse = try await bridge.call("search_items", params: params)
                guard gen == searchGeneration else { return }
                nextOffset += Int64(response.items.count)
                hasMoreItems = response.items.count >= limitInt
                let filtered = filterGlobalTrash(response.items, selectedFolderId: folderScope)
                let existingIds = Set(items.map(\.id))
                let unique = filtered.filter { !existingIds.contains($0.id) }
                items.append(contentsOf: unique)
            } catch {
                guard gen == searchGeneration else { return }
                handleCallError(error)
            }
        }
    }

    private func refreshActiveItemIfClean() async {
        guard let bridge,
              isConnected,
              let itemId = activeItemId,
              !isCreatingNewNote,
              !isDirty,
              !isSaving else {
            return
        }
        do {
            let detail: ItemDetail = try await bridge.call("read_item", params: ["id": itemId])
            guard activeItemId == itemId, !isDirty else { return }
            activeTitle = detail.title
            activeFolderId = detail.folderId
            activeRevision = detail.revision
            savedContent = detail.content
            editorContent = detail.content
        } catch {
            // Item may have been moved/deleted remotely; don't pop disruptive alerts on background refresh.
        }
    }

    public func clearFilters() {
        searchQuery = ""
        filterKind = ""
        filterDatePreset = .anyTime
        filterSource = ""
        filterPinned = nil
        filterCategoryId = nil
        filterSubcategoryId = nil
        filterComment = ""
        refreshItems()
    }

    // MARK: - Navigation & dirty guard

    public func selectFolder(_ folderId: Int64?) {
        selectedFolderId = folderId
        refreshItems()
    }

    public func selectItem(_ item: SearchItem) {
        if activeItemId == item.id && !isCreatingNewNote {
            return
        }
        guardDirty { [weak self] in
            self?.openItem(id: item.id, preferPreview: true)
        }
    }

    public func selectAdjacentItem(delta: Int) {
        guard !items.isEmpty else { return }
        if let activeId = activeItemId,
           !isCreatingNewNote,
           let idx = items.firstIndex(where: { $0.id == activeId }) {
            let nextIdx = max(0, min(items.count - 1, idx + delta))
            if nextIdx != idx {
                selectItem(items[nextIdx])
            }
        } else {
            let target = delta >= 0 ? items[0] : items[items.count - 1]
            selectItem(target)
        }
    }

    public func openItem(id: Int64, preferPreview: Bool = true) {
        guard let bridge, isConnected else {
            errorAlertMessage = "Connect to GnomeClipNotes before opening notes."
            return
        }
        Task { @MainActor in
            do {
                let detail: ItemDetail = try await bridge.call("read_item", params: ["id": id])
                isCreatingNewNote = false
                activeItemId = detail.id
                activeFolderId = detail.folderId
                activeTitle = detail.title
                activeRevision = detail.revision
                savedContent = detail.content
                editorContent = detail.content
                editorTab = preferPreview ? .preview : .editor
            } catch {
                handleCallError(error)
            }
        }
    }

    public func startNewNote() {
        guardDirty { [weak self] in
            guard let self else { return }
            self.activeItemId = nil
            self.isCreatingNewNote = true
            self.activeRevision = ""
            self.activeFolderId = self.defaultNewNoteFolderId
            self.activeTitle = ""
            self.savedContent = ""
            self.editorContent = ""
            self.editorTab = .editor
        }
    }

    public func requestSearchFocus() {
        searchFocusToken += 1
    }

    public func togglePreview() {
        guard hasOpenEditor else { return }
        editorTab = (editorTab == .editor) ? .preview : .editor
    }

    public func guardDirty(action: @escaping () -> Void) {
        if isDirty {
            pendingDirtyAction = action
            showDirtyAlert = true
        } else {
            action()
        }
    }

    public func dirtyAlertDiscard() {
        let action = pendingDirtyAction
        pendingDirtyAction = nil
        showDirtyAlert = false
        if isCreatingNewNote {
            editorContent = ""
        } else {
            editorContent = savedContent
        }
        action?()
    }

    public func dirtyAlertSaveAndContinue() {
        showDirtyAlert = false
        if isCreatingNewNote {
            showSaveNewSheet = true
            return
        }
        guard let bridge, let itemId = activeItemId else {
            pendingDirtyAction = nil
            return
        }
        let action = pendingDirtyAction
        pendingDirtyAction = nil
        let body = editorContent
        let rev = activeRevision
        isSaving = true
        Task { @MainActor in
            defer { isSaving = false }
            do {
                let res: SaveResult = try await bridge.call("save_item", params: [
                    "id": itemId,
                    "content": body,
                    "expected_revision": rev,
                ])
                activeRevision = res.revision
                savedContent = body
                refreshAll()
                action?()
            } catch let err as BridgeErrorInfo {
                if let conflict = err.conflictDetails {
                    activeConflict = conflict
                } else {
                    errorAlertMessage = err.localizedDescription
                }
            } catch {
                errorAlertMessage = error.localizedDescription
            }
        }
    }

    public func dirtyAlertCancel() {
        pendingDirtyAction = nil
        showDirtyAlert = false
    }

    // MARK: - Save & Conflict resolution

    public func save() {
        guard isConnected, !isSaving else { return }
        if isCreatingNewNote {
            guard !editorContent.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
            showSaveNewSheet = true
            return
        }
        guard let bridge, let itemId = activeItemId, isDirty else { return }
        let body = editorContent
        let rev = activeRevision
        isSaving = true
        Task { @MainActor in
            defer { isSaving = false }
            do {
                let res: SaveResult = try await bridge.call("save_item", params: [
                    "id": itemId,
                    "content": body,
                    "expected_revision": rev,
                ])
                activeRevision = res.revision
                savedContent = body
                refreshAll()
            } catch let err as BridgeErrorInfo {
                if let conflict = err.conflictDetails {
                    activeConflict = conflict
                } else {
                    handleCallError(err)
                }
            } catch {
                handleCallError(error)
            }
        }
    }

    public func confirmCreateNewNote(title: String, folderId: Int64) {
        guard let bridge, isConnected else {
            errorAlertMessage = "Connect to GnomeClipNotes before saving."
            return
        }
        let body = editorContent
        let trimmedTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let finalTitle = trimmedTitle.isEmpty ? suggestedNewNoteTitle : trimmedTitle
        isSaving = true
        let pendingAction = pendingDirtyAction
        pendingDirtyAction = nil
        Task { @MainActor in
            defer { isSaving = false }
            do {
                let created: ItemDetail = try await bridge.call("create_item", params: [
                    "title": finalTitle,
                    "content": body,
                    "folder_id": folderId,
                ])
                showSaveNewSheet = false
                isCreatingNewNote = false
                activeItemId = created.id
                activeFolderId = created.folderId
                activeTitle = created.title
                activeRevision = created.revision
                savedContent = created.content
                editorContent = created.content
                refreshAll()
                pendingAction?()
            } catch {
                handleCallError(error)
            }
        }
    }

    public func resolveConflictReload() {
        guard let conflict = activeConflict else { return }
        activeConflict = nil
        activeRevision = conflict.currentRevision
        activeTitle = conflict.title
        savedContent = conflict.content
        editorContent = conflict.content
        refreshAll()
    }

    public func resolveConflictOverwrite() {
        guard let bridge, let itemId = activeItemId, let conflict = activeConflict else { return }
        activeConflict = nil
        let body = editorContent
        isSaving = true
        Task { @MainActor in
            defer { isSaving = false }
            do {
                let res: SaveResult = try await bridge.call("save_item", params: [
                    "id": itemId,
                    "content": body,
                    "expected_revision": conflict.currentRevision,
                ])
                activeRevision = res.revision
                savedContent = body
                refreshAll()
            } catch let err as BridgeErrorInfo {
                if let nextConflict = err.conflictDetails {
                    activeConflict = nextConflict
                } else {
                    handleCallError(err)
                }
            } catch {
                handleCallError(error)
            }
        }
    }

    // MARK: - Note actions

    public func renameCurrentNote(to newTitle: String) {
        guard let bridge, let itemId = activeItemId, isConnected else { return }
        let trimmed = newTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        let rev = activeRevision
        Task { @MainActor in
            do {
                let res: RenameResult = try await bridge.call("rename_item", params: [
                    "id": itemId,
                    "title": trimmed,
                    "expected_revision": rev,
                ])
                showRenameSheet = false
                activeTitle = res.title
                activeRevision = res.revision
                refreshAll()
            } catch let err as BridgeErrorInfo {
                if let conflict = err.conflictDetails {
                    showRenameSheet = false
                    activeConflict = conflict
                } else {
                    handleCallError(err)
                }
            } catch {
                handleCallError(error)
            }
        }
    }

    public func moveCurrentNote(to folderId: Int64) {
        guard let bridge, let itemId = activeItemId, isConnected else { return }
        let rev = activeRevision
        let movingToTrash = folders.first(where: { $0.id == folderId })?.name.lowercased() == "trash"
        Task { @MainActor in
            do {
                let res: MoveResult = try await bridge.call("move_item", params: [
                    "id": itemId,
                    "folder_id": folderId,
                    "expected_revision": rev,
                ])
                showMoveSheet = false
                if movingToTrash && selectedFolderId == nil {
                    activeItemId = nil
                    activeRevision = ""
                    activeTitle = ""
                    savedContent = ""
                    editorContent = ""
                } else {
                    activeFolderId = res.folderId
                    activeRevision = res.revision
                }
                refreshAll()
            } catch let err as BridgeErrorInfo {
                if let conflict = err.conflictDetails {
                    showMoveSheet = false
                    activeConflict = conflict
                } else {
                    handleCallError(err)
                }
            } catch {
                handleCallError(error)
            }
        }
    }

    public func moveCurrentNoteToTrash() {
        guard activeItemId != nil else { return }
        guard let trash = trashFolder else {
            errorAlertMessage = "No 'Trash' folder was found. Create a folder named Trash in GnomeClipNotes first."
            return
        }
        guardDirty { [weak self] in
            self?.moveCurrentNote(to: trash.id)
        }
    }

    public func loadCurrentItemDetails() {
        guard let bridge, let itemId = activeItemId, isConnected else { return }
        Task { @MainActor in
            do {
                let details: ItemDetails = try await bridge.call("read_item_details", params: ["id": itemId])
                activeDetails = details
            } catch {
                handleCallError(error)
            }
        }
    }

    public func copyCurrentContent() {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(editorContent, forType: .string)
        copyFeedback = true
        copyFeedbackTask?.cancel()
        copyFeedbackTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            guard !Task.isCancelled else { return }
            self?.copyFeedback = false
        }
    }

    // MARK: - Manual update check (opt-in from About)

    public func checkForUpdates() {
        updateStatus = .checking
        let currentVersion = appVersion
        Task { @MainActor in
            guard let url = URL(string: "https://api.github.com/repos/\(companionRepo)/releases/latest") else {
                updateStatus = .failed("Invalid release endpoint.")
                return
            }
            var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 15)
            request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
            request.setValue("GnomeClipNotesCompanion/\(currentVersion)", forHTTPHeaderField: "User-Agent")

            do {
                let (data, response) = try await URLSession.shared.data(for: request)
                guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
                    let code = (response as? HTTPURLResponse)?.statusCode ?? 0
                    updateStatus = .failed("GitHub returned HTTP \(code).")
                    return
                }
                guard let json = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                      let tagName = json["tag_name"] as? String else {
                    updateStatus = .failed("Unexpected response from GitHub.")
                    return
                }
                let latest = tagName.hasPrefix("v") ? String(tagName.dropFirst()) : tagName
                guard let latestParts = parseSemVer(latest), let currentParts = parseSemVer(currentVersion) else {
                    updateStatus = .failed("Unrecognized release version: \(tagName)")
                    return
                }
                if isNewerVersion(latestParts, than: currentParts),
                   let releaseURL = URL(string: "https://github.com/\(companionRepo)/releases/tag/\(tagName)") {
                    updateStatus = .updateAvailable(latest: latest, url: releaseURL)
                } else {
                    updateStatus = .upToDate(current: currentVersion)
                }
            } catch {
                updateStatus = .failed(error.localizedDescription)
            }
        }
    }

    private func parseSemVer(_ raw: String) -> (Int, Int, Int)? {
        let parts = raw.split(separator: ".")
        guard parts.count == 3,
              let major = Int(parts[0]),
              let minor = Int(parts[1]),
              let patch = Int(parts[2]),
              major >= 0, minor >= 0, patch >= 0 else {
            return nil
        }
        return (major, minor, patch)
    }

    private func isNewerVersion(_ candidate: (Int, Int, Int), than current: (Int, Int, Int)) -> Bool {
        if candidate.0 != current.0 { return candidate.0 > current.0 }
        if candidate.1 != current.1 { return candidate.1 > current.1 }
        return candidate.2 > current.2
    }

    private func handleCallError(_ error: Error) {
        if let bridgeErr = error as? BridgeErrorInfo {
            if bridgeErr.code == "DISCONNECTED" {
                isConnected = false
                isConnecting = false
                statusBanner = bridgeErr.localizedDescription
                return
            }
            errorAlertMessage = bridgeErr.localizedDescription
        } else {
            errorAlertMessage = error.localizedDescription
        }
    }
}
