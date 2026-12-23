import AppKit
import CompanionCore
import SwiftUI

/// Vector rendering of the GnomeClipNotes Companion icon (teal-to-blue sheet with yellow pencil).
struct CompanionIconView: View {
    var size: CGFloat = 64

    var body: some View {
        Canvas { context, canvasSize in
            let scale = min(canvasSize.width, canvasSize.height) / 128.0
            context.scaleBy(x: scale, y: scale)

            // Rounded paper sheet
            let paperRect = CGRect(x: 20, y: 16, width: 88, height: 100)
            let paperPath = Path(roundedRect: paperRect, cornerRadius: 14)
            let gradient = Gradient(colors: [
                Color(red: 92.0 / 255.0, green: 225.0 / 255.0, blue: 214.0 / 255.0),
                Color(red: 28.0 / 255.0, green: 113.0 / 255.0, blue: 216.0 / 255.0),
            ])
            context.fill(
                paperPath,
                with: .linearGradient(
                    gradient,
                    startPoint: CGPoint(x: 20, y: 16),
                    endPoint: CGPoint(x: 108, y: 116)
                )
            )

            // Horizontal white lines
            var lines = Path()
            lines.move(to: CGPoint(x: 42, y: 43))
            lines.addLine(to: CGPoint(x: 86, y: 43))
            lines.move(to: CGPoint(x: 42, y: 62))
            lines.addLine(to: CGPoint(x: 86, y: 62))
            lines.move(to: CGPoint(x: 42, y: 81))
            lines.addLine(to: CGPoint(x: 70, y: 81))
            context.stroke(
                lines,
                with: .color(Color.white.opacity(0.92)),
                style: StrokeStyle(lineWidth: 8, lineCap: .round)
            )

            // Yellow pencil
            var pencil = Path()
            pencil.move(to: CGPoint(x: 86, y: 91))
            pencil.addLine(to: CGPoint(x: 105, y: 72))
            pencil.addLine(to: CGPoint(x: 116, y: 83))
            pencil.addLine(to: CGPoint(x: 97, y: 102))
            pencil.addLine(to: CGPoint(x: 82, y: 106))
            pencil.closeSubpath()
            context.fill(
                pencil,
                with: .color(Color(red: 249.0 / 255.0, green: 240.0 / 255.0, blue: 107.0 / 255.0))
            )
            context.stroke(
                pencil,
                with: .color(Color(red: 229.0 / 255.0, green: 165.0 / 255.0, blue: 10.0 / 255.0)),
                style: StrokeStyle(lineWidth: 3, lineJoin: .round)
            )
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

@MainActor
private final class ConnectionFormState: ObservableObject {
    @Published var mode: ConnectionMode = .ssh
    @Published var sshHost: String = ""
    @Published var remoteBridgePath: String = defaultBridgeBinary
    @Published var localBridgePath: String = defaultBridgeBinary
    @Published var previewMode: PreviewMode = .richHTML
    @Published var showInMenuBar: Bool = true
    @Published var launchAtLogin: Bool = false
    @Published var launchAtLoginNote: String? = nil
    @Published var launchAtLoginError: String? = nil
}

struct ConnectionSettingsView: View {
    @ObservedObject var model: AppModel
    var isSettingsWindow: Bool = false
    @Environment(\.dismiss) private var dismiss
    @StateObject private var form = ConnectionFormState()

    private func closeView() {
        dismiss()
        if isSettingsWindow,
           let win = NSApp.keyWindow,
           win.title.localizedCaseInsensitiveContains("settings") {
            win.close()
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            if !isSettingsWindow {
                Text("Settings")
                    .font(.title3.weight(.semibold))
            }

            Form {
                Picker("Mode", selection: $form.mode) {
                    ForEach(ConnectionMode.allCases) { item in
                        Text(item.displayName).tag(item)
                    }
                }
                .pickerStyle(.segmented)

                if form.mode == .ssh {
                    TextField("SSH Host", text: $form.sshHost, prompt: Text("user@host"))
                        .textFieldStyle(.roundedBorder)
                    TextField("Remote bridge path", text: $form.remoteBridgePath, prompt: Text("gnome-clip-notes"))
                        .textFieldStyle(.roundedBorder)
                    Text("Uses /usr/bin/ssh with BatchMode=yes. Make sure SSH key authentication works without a password prompt.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else {
                    TextField("Local bridge path", text: $form.localBridgePath, prompt: Text("gnome-clip-notes"))
                        .textFieldStyle(.roundedBorder)
                    Text("Searches PATH, ~/Applications/GnomeClipNotes/, ~/.local/bin/, and Homebrew paths automatically when left as default.")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }

                Picker("Preview Mode", selection: $form.previewMode) {
                    ForEach(PreviewMode.allCases) { item in
                        Text(item.displayName).tag(item)
                    }
                }

                Section("Application") {
                    Toggle("Show icon in menu bar", isOn: $form.showInMenuBar)
                    Text("Closing the window keeps Companion running in the menu bar for instant access.")
                        .font(.caption)
                        .foregroundStyle(.secondary)

                    Toggle("Launch at login", isOn: $form.launchAtLogin)
                        .disabled(!LaunchAtLogin.isSupportedBundle)
                    if let error = form.launchAtLoginError {
                        Text(error)
                            .font(.caption)
                            .foregroundStyle(.orange)
                    } else if let note = form.launchAtLoginNote {
                        Text(note)
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
            .formStyle(.grouped)

            HStack {
                Spacer()
                Button("Cancel") {
                    closeView()
                }
                .keyboardShortcut(.cancelAction)
                Button("Save & Connect") {
                    let next = ClientConfig(
                        mode: form.mode,
                        sshHost: form.sshHost.trimmingCharacters(in: .whitespacesAndNewlines),
                        remoteBridgePath: form.remoteBridgePath.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            ? defaultBridgeBinary
                            : form.remoteBridgePath.trimmingCharacters(in: .whitespacesAndNewlines),
                        bridgePath: form.localBridgePath.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                            ? defaultBridgeBinary
                            : form.localBridgePath.trimmingCharacters(in: .whitespacesAndNewlines),
                        previewMode: form.previewMode,
                        showInMenuBar: form.showInMenuBar
                    )
                    form.launchAtLoginError = nil
                    if LaunchAtLogin.isSupportedBundle && form.launchAtLogin != LaunchAtLogin.isEnabled {
                        do {
                            try LaunchAtLogin.setEnabled(form.launchAtLogin)
                            form.launchAtLoginNote = LaunchAtLogin.statusNote
                        } catch {
                            form.launchAtLoginError = "Could not update Launch at Login: \(error.localizedDescription)"
                            model.updateConnectionConfig(next)
                            return
                        }
                    }
                    model.updateConnectionConfig(next)
                    closeView()
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(20)
        .frame(width: 460)
        .onAppear {
            form.mode = model.config.mode
            form.sshHost = model.config.sshHost
            form.remoteBridgePath = model.config.remoteBridgePath
            form.localBridgePath = model.config.bridgePath
            form.previewMode = model.config.previewMode
            form.showInMenuBar = model.config.showInMenuBar
            form.launchAtLogin = LaunchAtLogin.isEnabled
            form.launchAtLoginNote = LaunchAtLogin.statusNote
            form.launchAtLoginError = nil
        }
    }
}

@MainActor
private final class SaveNewNoteFormState: ObservableObject {
    @Published var title: String = ""
    @Published var selectedFolderId: Int64 = 1
}

struct SaveNewNoteSheet: View {
    @ObservedObject var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @StateObject private var form = SaveNewNoteFormState()

    private var availableFolders: [Folder] {
        let nonTrash = model.folders.filter { $0.name.lowercased() != "trash" }
        if nonTrash.isEmpty {
            return [Folder(id: 1, name: "Notes", itemCount: 0, position: 1)]
        }
        return nonTrash
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Save New Note")
                .font(.title3.weight(.semibold))

            Form {
                TextField("Title", text: $form.title, prompt: Text("Note title"))
                    .textFieldStyle(.roundedBorder)
                Picker("Folder", selection: $form.selectedFolderId) {
                    ForEach(availableFolders) { folder in
                        Text(folder.name).tag(folder.id)
                    }
                }
            }
            .formStyle(.grouped)

            HStack {
                Spacer()
                Button("Cancel") {
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)
                Button("Save Note") {
                    model.confirmCreateNewNote(title: form.title, folderId: form.selectedFolderId)
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(model.isSaving)
            }
        }
        .padding(20)
        .frame(width: 400)
        .onAppear {
            form.title = model.suggestedNewNoteTitle
            let defaultId = model.defaultNewNoteFolderId
            form.selectedFolderId = availableFolders.contains(where: { $0.id == defaultId }) ? defaultId : availableFolders[0].id
        }
    }
}

@MainActor
private final class RenameNoteFormState: ObservableObject {
    @Published var title: String = ""
}

struct RenameNoteSheet: View {
    @ObservedObject var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @StateObject private var form = RenameNoteFormState()

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Rename Note")
                .font(.title3.weight(.semibold))

            TextField("Title", text: $form.title)
                .textFieldStyle(.roundedBorder)

            HStack {
                Spacer()
                Button("Cancel") {
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)
                Button("Rename") {
                    model.renameCurrentNote(to: form.title)
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(form.title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
        .padding(20)
        .frame(width: 380)
        .onAppear {
            form.title = model.activeTitle
        }
    }
}

@MainActor
private final class MoveNoteFormState: ObservableObject {
    @Published var targetFolderId: Int64 = 1
}

struct MoveNoteSheet: View {
    @ObservedObject var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @StateObject private var form = MoveNoteFormState()

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Move Note to Folder")
                .font(.title3.weight(.semibold))

            Picker("Destination folder", selection: $form.targetFolderId) {
                ForEach(model.folders) { folder in
                    Text(folder.name).tag(folder.id)
                }
            }

            HStack {
                Spacer()
                Button("Cancel") {
                    dismiss()
                }
                .keyboardShortcut(.cancelAction)
                Button("Move") {
                    model.moveCurrentNote(to: form.targetFolderId)
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
                .disabled(model.folders.isEmpty)
            }
        }
        .padding(20)
        .frame(width: 380)
        .onAppear {
            form.targetFolderId = model.activeFolderId
        }
    }
}

struct ConflictSheet: View {
    @ObservedObject var model: AppModel
    let conflict: ConflictDetails

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label("Edit Conflict Detected", systemImage: "exclamationmark.triangle.fill")
                .font(.title3.weight(.semibold))
                .foregroundStyle(.orange)

            Text("This note was updated on the server since you opened it (revision \(conflict.currentRevision.prefix(8))). Choose how to resolve the conflict.")
                .foregroundStyle(.secondary)

            VStack(alignment: .leading, spacing: 6) {
                Text("Server version (\(formatDate(conflict.updatedAt)))")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                ScrollView {
                    Text(conflict.content.isEmpty ? "(Empty)" : conflict.content)
                        .font(.system(.body, design: .monospaced))
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(10)
                }
                .frame(height: 160)
                .background(Color(nsColor: .textBackgroundColor))
                .clipShape(RoundedRectangle(cornerRadius: 8))
                .overlay(
                    RoundedRectangle(cornerRadius: 8)
                        .stroke(Color.secondary.opacity(0.25), lineWidth: 1)
                )
            }

            HStack {
                Button("Cancel") {
                    model.activeConflict = nil
                }
                .keyboardShortcut(.cancelAction)
                Spacer()
                Button("Reload Server Version") {
                    model.resolveConflictReload()
                }
                Button("Overwrite Server") {
                    model.resolveConflictOverwrite()
                }
                .buttonStyle(.borderedProminent)
            }
        }
        .padding(20)
        .frame(width: 500)
    }
}

struct ItemDetailsSheet: View {
    let details: ItemDetails
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Note Details")
                .font(.title3.weight(.semibold))

            Form {
                LabeledContent("Title", value: details.title.isEmpty ? "Untitled" : details.title)
                LabeledContent("Folder", value: details.folderName)
                LabeledContent("Kind", value: details.kind.capitalized)
                if !details.origin.isEmpty {
                    LabeledContent("Origin", value: details.origin)
                }
                if !details.source.isEmpty {
                    LabeledContent("Source", value: details.source)
                }
                if details.pinnedAt > 0 {
                    LabeledContent("Pinned", value: formatDate(details.pinnedAt))
                }
                LabeledContent("Length", value: "\(details.charCount) characters · \(details.wordCount) words")
                if details.createdAt > 0 {
                    LabeledContent("Created", value: formatDate(details.createdAt))
                }
                if details.updatedAt > 0 {
                    LabeledContent("Updated", value: formatDate(details.updatedAt))
                }
                if details.copiedAt > 0 {
                    LabeledContent("Copied", value: formatDate(details.copiedAt))
                }
                if let category = details.categoryName, !category.isEmpty {
                    if let sub = details.subcategoryName, !sub.isEmpty {
                        LabeledContent("Category", value: "\(category) / \(sub)")
                    } else {
                        LabeledContent("Category", value: category)
                    }
                }
                if let comment = details.comment, !comment.isEmpty {
                    LabeledContent("Comment", value: comment)
                }
            }
            .formStyle(.grouped)

            HStack {
                Spacer()
                Button("Done") {
                    dismiss()
                }
                .buttonStyle(.borderedProminent)
                .keyboardShortcut(.defaultAction)
            }
        }
        .padding(20)
        .frame(width: 440)
    }
}

struct AboutView: View {
    @ObservedObject var model: AppModel

    var body: some View {
        VStack(spacing: 14) {
            CompanionIconView(size: 76)

            Text(companionAppName)
                .font(.title2.weight(.bold))

            Text("Version \(model.appVersion)")
                .font(.callout)
                .foregroundStyle(.secondary)

            Text("Native macOS companion for browsing, searching, and editing GnomeClipNotes over SSH or locally via gnome-clip-notes --bridge.")
                .font(.callout)
                .multilineTextAlignment(.center)
                .foregroundStyle(.secondary)
                .frame(maxWidth: 320)

            Divider()

            HStack(spacing: 16) {
                if let repoURL = URL(string: "https://github.com/\(companionRepo)") {
                    Link("GitHub Repository", destination: repoURL)
                }
                if let licenseURL = URL(string: "https://github.com/\(companionRepo)/blob/main/LICENSE") {
                    Link("MIT License", destination: licenseURL)
                }
            }
            .font(.callout)

            VStack(spacing: 8) {
                Button("Check for Updates") {
                    model.checkForUpdates()
                }
                .disabled(model.updateStatus == .checking)

                switch model.updateStatus {
                case .idle:
                    EmptyView()
                case .checking:
                    HStack(spacing: 6) {
                        ProgressView()
                            .controlSize(.small)
                        Text("Checking GitHub releases…")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                case .upToDate(let current):
                    Text("You are up to date (v\(current)).")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                case .updateAvailable(let latest, let url):
                    HStack(spacing: 6) {
                        Text("Version \(latest) is available.")
                            .font(.caption)
                        Link("Download", destination: url)
                            .font(.caption.weight(.semibold))
                    }
                case .failed(let message):
                    Text("Update check failed: \(message)")
                        .font(.caption)
                        .foregroundStyle(.orange)
                        .multilineTextAlignment(.center)
                }
            }
            .padding(.top, 4)
        }
        .padding(24)
        .frame(width: 390)
    }
}
