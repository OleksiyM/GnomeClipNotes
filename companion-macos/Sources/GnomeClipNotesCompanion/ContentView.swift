import CompanionCore
import SwiftUI

@MainActor
private final class ContentViewState: ObservableObject {
    @Published var showFiltersPopover = false
    @Published var setupHost = ""
    @Published var setupRemotePath = defaultBridgeBinary
}

struct ContentView: View {
    @ObservedObject var model: AppModel
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.openWindow) private var openWindow
    @FocusState private var isSearchFocused: Bool
    @FocusState private var isListFocused: Bool
    @StateObject private var viewState = ContentViewState()

    var body: some View {
        NavigationSplitView {
            sidebarView
                .navigationSplitViewColumnWidth(min: 270, ideal: 320, max: 440)
        } detail: {
            detailView
        }
        .navigationTitle(model.windowTitle)
        .navigationSubtitle(model.windowSubtitle)
        .toolbar {
            toolbarContent
        }
        .sheet(isPresented: $model.showConnectionSettings) {
            ConnectionSettingsView(model: model, isSettingsWindow: false)
        }
        .sheet(isPresented: $model.showSaveNewSheet) {
            SaveNewNoteSheet(model: model)
        }
        .sheet(isPresented: $model.showRenameSheet) {
            RenameNoteSheet(model: model)
        }
        .sheet(isPresented: $model.showMoveSheet) {
            MoveNoteSheet(model: model)
        }
        .sheet(item: $model.activeConflict) { conflict in
            ConflictSheet(model: model, conflict: conflict)
        }
        .sheet(item: $model.activeDetails) { details in
            ItemDetailsSheet(details: details)
        }
        .alert("Unsaved Changes", isPresented: $model.showDirtyAlert) {
            Button("Save") {
                model.dirtyAlertSaveAndContinue()
            }
            Button("Discard", role: .destructive) {
                model.dirtyAlertDiscard()
            }
            Button("Cancel", role: .cancel) {
                model.dirtyAlertCancel()
            }
        } message: {
            Text("Save changes before switching notes?")
        }
        .alert(
            "Error",
            isPresented: Binding(
                get: { model.errorAlertMessage != nil },
                set: { if !$0 { model.errorAlertMessage = nil } }
            )
        ) {
            Button("OK", role: .cancel) {
                model.errorAlertMessage = nil
            }
        } message: {
            Text(model.errorAlertMessage ?? "")
        }
        .onChange(of: model.searchFocusToken) { _, _ in
            isSearchFocused = true
        }
        .onAppear {
            viewState.setupHost = model.config.sshHost
            viewState.setupRemotePath = model.config.remoteBridgePath
            model.startIfNeeded()
        }
    }

    // MARK: - Sidebar

    private var connectionDotColor: Color {
        if model.isConnected {
            return .green
        }
        if model.isConnecting {
            return .orange
        }
        return Color.red.opacity(0.85)
    }

    private var sidebarView: some View {
        VStack(spacing: 0) {
            // Folder header (Apple Notes style)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 8) {
                    Menu {
                    Button {
                        model.selectFolder(nil)
                    } label: {
                        if model.selectedFolderId == nil {
                            Label("All Notes", systemImage: "checkmark")
                        } else {
                            Text("All Notes")
                        }
                    }

                    let regularFolders = model.folders.filter { $0.name.lowercased() != "trash" }
                    if !regularFolders.isEmpty {
                        Divider()
                        ForEach(regularFolders) { folder in
                            Button {
                                model.selectFolder(folder.id)
                            } label: {
                                let label = "\(folder.name) (\(folder.itemCount))"
                                if model.selectedFolderId == folder.id {
                                    Label(label, systemImage: "checkmark")
                                } else {
                                    Text(label)
                                }
                            }
                        }
                    }

                    if let trash = model.trashFolder {
                        Divider()
                        Button {
                            model.selectFolder(trash.id)
                        } label: {
                            let label = "\(trash.name) (\(trash.itemCount))"
                            if model.selectedFolderId == trash.id {
                                Label(label, systemImage: "checkmark")
                            } else {
                                Label(label, systemImage: "trash")
                            }
                        }
                    }
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: model.selectedFolderId == model.trashFolder?.id && model.trashFolder != nil ? "trash" : "folder")
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(.secondary)
                        Text(model.selectedFolderName)
                            .font(.system(size: 14, weight: .semibold))
                            .foregroundStyle(Color.primary.opacity(0.92))
                            .lineLimit(1)
                        Image(systemName: "chevron.up.chevron.down")
                            .font(.system(size: 9, weight: .semibold))
                            .foregroundStyle(.tertiary)
                        Spacer(minLength: 0)
                    }
                    .padding(.vertical, 2)
                    .contentShape(Rectangle())
                }
                .menuStyle(.borderlessButton)

                    Button {
                        if model.isConnected {
                            model.showConnectionSettings = true
                        } else {
                            model.reconnect()
                        }
                    } label: {
                        Circle()
                            .fill(connectionDotColor)
                            .frame(width: 8, height: 8)
                            .padding(4)
                    }
                    .buttonStyle(.plain)
                    .help(model.connectionTooltip)
                    .accessibilityLabel(model.connectionTooltip)
                }

                HStack {
                    Text(model.sidebarCountText)
                        .font(.system(size: 11.5))
                        .foregroundStyle(.secondary)
                        .monospacedDigit()
                    Spacer()
                    if model.hasSearchOrFilters {
                        Button("Clear") {
                            model.clearFilters()
                        }
                        .buttonStyle(.link)
                        .font(.system(size: 11.5))
                    }
                }
            }
            .padding(.horizontal, 14)
            .padding(.top, 8)
            .padding(.bottom, 10)

            // Search + Filters
            HStack(spacing: 6) {
                HStack(spacing: 6) {
                    Image(systemName: "magnifyingglass")
                        .font(.system(size: 12))
                        .foregroundStyle(.secondary)
                    TextField("Search notes…", text: $model.searchQuery)
                        .textFieldStyle(.plain)
                        .font(.system(size: 13))
                        .focused($isSearchFocused)
                        .onChange(of: model.searchQuery) { _, _ in
                            model.scheduleSearchRefresh()
                        }
                        .onSubmit {
                            if !model.items.isEmpty {
                                isListFocused = true
                            }
                        }
                    if !model.searchQuery.isEmpty {
                        Button {
                            model.searchQuery = ""
                            model.refreshItems()
                        } label: {
                            Image(systemName: "xmark.circle.fill")
                                .font(.system(size: 12))
                                .foregroundStyle(.secondary)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Clear search")
                    }
                }
                .padding(.horizontal, 9)
                .padding(.vertical, 6)
                .background(
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .fill(Color.primary.opacity(0.07))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 9, style: .continuous)
                        .stroke(isSearchFocused ? Color.accentColor.opacity(0.8) : Color.clear, lineWidth: 2)
                )
                .animation(.easeInOut(duration: 0.12), value: isSearchFocused)

                Button {
                    viewState.showFiltersPopover.toggle()
                } label: {
                    let count = model.activeFilterCount
                    HStack(spacing: 4) {
                        Image(systemName: "line.3.horizontal.decrease")
                            .font(.system(size: 11, weight: .semibold))
                        Text(count > 0 ? "Filters (\(count))" : "Filters")
                            .font(.system(size: 12.5, weight: .medium))
                            .lineLimit(1)
                    }
                    .foregroundStyle(count > 0 ? Color.accentColor : Color.primary.opacity(0.84))
                    .padding(.horizontal, 9)
                    .padding(.vertical, 6)
                    .background(
                        RoundedRectangle(cornerRadius: 9, style: .continuous)
                            .fill(count > 0 ? Color.accentColor.opacity(0.18) : Color.primary.opacity(0.07))
                    )
                    .contentShape(RoundedRectangle(cornerRadius: 9, style: .continuous))
                }
                .buttonStyle(.plain)
                .popover(isPresented: $viewState.showFiltersPopover, arrowEdge: .bottom) {
                    FiltersPopoverView(model: model)
                }
            }
            .padding(.horizontal, 12)
            .padding(.bottom, 10)

            Rectangle()
                .fill(Color.primary.opacity(0.08))
                .frame(height: 1)

            // Notes list
            if model.isLoadingItems && model.items.isEmpty {
                Spacer()
                ProgressView()
                Spacer()
            } else if model.items.isEmpty {
                Spacer()
                VStack(spacing: 6) {
                    Text(model.isConnected ? (model.hasSearchOrFilters ? "No matching notes" : "No notes yet") : "Not connected")
                        .font(.callout.weight(.medium))
                        .foregroundStyle(.secondary)
                    if model.isConnected && model.hasSearchOrFilters {
                        Button("Clear filters") {
                            model.clearFilters()
                        }
                        .buttonStyle(.link)
                        .font(.callout)
                    }
                }
                .padding()
                Spacer()
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        LazyVStack(spacing: 0) {
                            ForEach(Array(model.items.enumerated()), id: \.element.id) { index, item in
                                let isSelected = model.activeItemId == item.id && !model.isCreatingNewNote
                                let nextSelected: Bool = {
                                    guard index + 1 < model.items.count else { return true }
                                    let nextId = model.items[index + 1].id
                                    return model.activeItemId == nextId && !model.isCreatingNewNote
                                }()
                                VStack(spacing: 0) {
                                    noteRow(item, isSelected: isSelected)
                                        .id(item.id)
                                    if !isSelected && !nextSelected {
                                        Rectangle()
                                            .fill(Color.primary.opacity(0.08))
                                            .frame(height: 1)
                                            .padding(.leading, 12)
                                            .padding(.trailing, 8)
                                    }
                                }
                            }
                            if model.hasMoreItems {
                                HStack {
                                    Spacer()
                                    if model.isLoadingMore {
                                        ProgressView()
                                            .controlSize(.small)
                                    } else {
                                        Button("Load more notes…") {
                                            model.loadMoreItems()
                                        }
                                        .buttonStyle(.link)
                                        .font(.system(size: 12))
                                    }
                                    Spacer()
                                }
                                .padding(.vertical, 10)
                                .onAppear {
                                    model.loadMoreItems()
                                }
                            }
                        }
                        .padding(.horizontal, 8)
                        .padding(.vertical, 6)
                    }
                    .focusable()
                    .focusEffectDisabled()
                    .focused($isListFocused)
                    .onKeyPress(.upArrow) {
                        model.selectAdjacentItem(delta: -1)
                        return .handled
                    }
                    .onKeyPress(.downArrow) {
                        model.selectAdjacentItem(delta: 1)
                        return .handled
                    }
                    .onChange(of: model.activeItemId) { _, newId in
                        if let newId {
                            proxy.scrollTo(newId)
                        }
                    }
                }
            }
        }
    }

    private func noteRow(_ item: SearchItem, isSelected: Bool) -> some View {
        Button {
            isListFocused = true
            model.selectItem(item)
        } label: {
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 4) {
                    if item.pinnedAt > 0 {
                        Image(systemName: "pin.fill")
                            .font(.system(size: 10))
                            .foregroundStyle(Color.accentColor)
                    }
                    Text(item.title.isEmpty ? "Untitled" : item.title)
                        .font(.system(size: 13.5, weight: .semibold))
                        .lineLimit(1)
                        .foregroundStyle(Color.primary.opacity(isSelected ? 0.96 : 0.88))
                    Spacer()
                }
                if !item.snippet.isEmpty {
                    Text(item.snippet)
                        .font(.system(size: 12.5))
                        .lineSpacing(1.5)
                        .lineLimit(2)
                        .foregroundStyle(Color.secondary)
                }
                HStack(spacing: 6) {
                    if model.selectedFolderId == nil && !item.folderName.isEmpty {
                        HStack(spacing: 3) {
                            Image(systemName: item.folderName.lowercased() == "trash" ? "trash" : "folder")
                                .font(.system(size: 9.5))
                            Text(item.folderName)
                        }
                    }
                    if item.updatedAt > 0 {
                        Text(formatDate(item.updatedAt))
                    }
                    Spacer()
                }
                .font(.system(size: 11))
                .foregroundStyle(Color.secondary.opacity(0.8))
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(isSelected ? Color.primary.opacity(0.11) : Color.clear)
            )
            .contentShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
        }
        .buttonStyle(.plain)
    }

    // MARK: - Detail pane

    private var detailView: some View {
        VStack(spacing: 0) {
            if let banner = model.statusBanner {
                offlineBanner(banner)
            }

            if model.needsInitialSSHSetup {
                firstRunSetupView
            } else if !model.hasOpenEditor {
                emptyEditorView
            } else {
                editorWorkspaceView
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Color(nsColor: .textBackgroundColor))
    }

    private func offlineBanner(_ message: String) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "wifi.slash")
                .foregroundStyle(.orange)
            Text(message)
                .font(.callout)
                .lineLimit(2)
            Spacer()
            Button("Reconnect") {
                model.reconnect()
            }
            .controlSize(.small)
            Button("Settings…") {
                model.showConnectionSettings = true
            }
            .controlSize(.small)
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(Color.orange.opacity(0.12))
    }

    private var firstRunSetupView: some View {
        VStack(spacing: 16) {
            CompanionIconView(size: 72)

            Text("Connect to GnomeClipNotes")
                .font(.title2.weight(.semibold))

            Text("Enter the SSH host running gnome-clip-notes (for example, user@host). Your notes stay on the hub machine.")
                .font(.callout)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .frame(maxWidth: 380)

            VStack(alignment: .leading, spacing: 10) {
                TextField("SSH host (user@host)", text: $viewState.setupHost)
                    .textFieldStyle(.roundedBorder)
                TextField("Remote bridge path", text: $viewState.setupRemotePath)
                    .textFieldStyle(.roundedBorder)
            }
            .frame(maxWidth: 320)

            HStack(spacing: 12) {
                Button("Connect") {
                    var next = model.config
                    next.mode = .ssh
                    next.sshHost = viewState.setupHost.trimmingCharacters(in: .whitespacesAndNewlines)
                    let trimmedPath = viewState.setupRemotePath.trimmingCharacters(in: .whitespacesAndNewlines)
                    next.remoteBridgePath = trimmedPath.isEmpty ? defaultBridgeBinary : trimmedPath
                    model.updateConnectionConfig(next)
                }
                .buttonStyle(.borderedProminent)
                .disabled(viewState.setupHost.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)

                Button("Use Local Bridge") {
                    var next = model.config
                    next.mode = .local
                    model.updateConnectionConfig(next)
                }
            }
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var emptyEditorView: some View {
        VStack(spacing: 12) {
            CompanionIconView(size: 56)
            Text("Select a note or create a new one")
                .font(.headline)
                .foregroundStyle(.secondary)
            if model.isConnected {
                Button {
                    model.startNewNote()
                } label: {
                    Label("New Note", systemImage: "plus")
                }
                .buttonStyle(.borderedProminent)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var editorWorkspaceView: some View {
        VStack(spacing: 0) {
            Group {
                if model.editorTab == .editor {
                    HStack(spacing: 0) {
                        Spacer(minLength: 0)
                        TextEditor(text: $model.editorContent)
                            .font(.system(size: 14.5))
                            .lineSpacing(5)
                            .foregroundStyle(Color.primary.opacity(0.86))
                            .scrollContentBackground(.hidden)
                            .padding(.horizontal, 16)
                            .padding(.vertical, 14)
                            .frame(maxWidth: 820, maxHeight: .infinity)
                        Spacer(minLength: 0)
                    }
                    .background(Color(nsColor: .textBackgroundColor))
                } else if model.config.previewMode == .richHTML {
                    let html = MarkdownRenderer.render(
                        model.editorContent,
                        dark: colorScheme == .dark
                    )
                    MarkdownWebView(html: html)
                } else {
                    ScrollView {
                        HStack(spacing: 0) {
                            Spacer(minLength: 0)
                            Text(model.editorContent.isEmpty ? "Nothing to preview." : model.editorContent)
                                .font(.system(size: 14.5))
                                .lineSpacing(5)
                                .foregroundStyle(Color.primary.opacity(0.86))
                                .textSelection(.enabled)
                                .frame(maxWidth: 820, alignment: .leading)
                                .padding(20)
                            Spacer(minLength: 0)
                        }
                    }
                    .background(Color(nsColor: .textBackgroundColor))
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)

            Rectangle()
                .fill(Color.primary.opacity(0.08))
                .frame(height: 1)

            // Bottom status bar
            HStack {
                if model.isCreatingNewNote {
                    Text("Draft (not yet saved)")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else if model.isDirty {
                    Text("Unsaved changes")
                        .font(.caption)
                        .foregroundStyle(.orange)
                }
                Spacer()
                let counts = model.counts
                let charWord = counts.chars == 1 ? "character" : "characters"
                let wordWord = counts.words == 1 ? "word" : "words"
                Text("\(counts.chars) \(charWord) · \(counts.words) \(wordWord)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .monospacedDigit()
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 6)
        }
    }

    // MARK: - Toolbar

    @ToolbarContentBuilder
    private var toolbarContent: some ToolbarContent {
        ToolbarItem(placement: .primaryAction) {
            Button {
                model.startNewNote()
            } label: {
                Label("New Note", systemImage: "square.and.pencil")
            }
            .help("New Note (Cmd+N)")
            .disabled(!model.isConnected)
        }

        ToolbarItem(placement: .principal) {
            Picker("Mode", selection: $model.editorTab) {
                ForEach(EditorTab.allCases) { tab in
                    Text(tab.displayName).tag(tab)
                }
            }
            .pickerStyle(.segmented)
            .frame(width: 170)
            .disabled(!model.hasOpenEditor)
        }

        ToolbarItem(placement: .primaryAction) {
            Button {
                model.copyCurrentContent()
            } label: {
                Label(
                    model.copyFeedback ? "Copied" : "Copy",
                    systemImage: model.copyFeedback ? "checkmark" : "doc.on.doc"
                )
            }
            .help("Copy note content")
            .disabled(!model.hasOpenEditor)
        }

        ToolbarItem(placement: .primaryAction) {
            if model.canSave {
                Button {
                    model.save()
                } label: {
                    Label("Save", systemImage: "square.and.arrow.down")
                }
                .buttonStyle(.borderedProminent)
                .help("Save (Cmd+S)")
            } else {
                Button {
                    model.save()
                } label: {
                    Label("Save", systemImage: "square.and.arrow.down")
                }
                .buttonStyle(.bordered)
                .disabled(true)
                .help("No unsaved changes")
            }
        }

        ToolbarItem(placement: .primaryAction) {
            Menu {
                Menu("Preview Mode") {
                    ForEach(PreviewMode.allCases) { mode in
                        Button {
                            model.setPreviewMode(mode)
                        } label: {
                            if model.config.previewMode == mode {
                                Label(mode.displayName, systemImage: "checkmark")
                            } else {
                                Text(mode.displayName)
                            }
                        }
                    }
                }

                Divider()

                Button("Rename…") {
                    model.showRenameSheet = true
                }
                .disabled(model.activeItemId == nil || !model.isConnected)

                Button("Move to Folder…") {
                    model.showMoveSheet = true
                }
                .disabled(model.activeItemId == nil || !model.isConnected)

                Button("Move to Trash", role: .destructive) {
                    model.moveCurrentNoteToTrash()
                }
                .disabled(model.activeItemId == nil || !model.isConnected || model.trashFolder == nil)

                Button("Note Details…") {
                    model.loadCurrentItemDetails()
                }
                .disabled(model.activeItemId == nil || !model.isConnected)

                Divider()

                Button("Settings…") {
                    model.showConnectionSettings = true
                }

                Button("Reconnect") {
                    model.reconnect()
                }

                Divider()

                Button("About \(companionAppName)") {
                    openWindow(id: "about")
                }
            } label: {
                Label("More", systemImage: "ellipsis")
            }
            .menuIndicator(.hidden)
            .help("More actions")
        }
    }
}
