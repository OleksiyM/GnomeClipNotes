import AppKit
import CompanionCore
import SwiftUI

private struct WindowAccessor: NSViewRepresentable {
    let onResolve: (NSWindow) -> Void

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        DispatchQueue.main.async {
            if let window = view.window {
                onResolve(window)
            }
        }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        DispatchQueue.main.async {
            if let window = nsView.window {
                onResolve(window)
            }
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate {
    weak var model: AppModel?
    weak var mainWindow: NSWindow?
    var openAboutAction: (() -> Void)?
    var openSettingsAction: (() -> Void)?
    private var statusItem: NSStatusItem?
    private var windowCloseObserver: NSObjectProtocol?

    func applicationDidFinishLaunching(_ notification: Notification) {
        // Ensure `swift run` launches with a normal Dock icon and menu bar.
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        windowCloseObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.willCloseNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.updateActivationPolicyForVisibleWindows()
            }
        }
    }

    private func ensureRegularActivationPolicy() {
        if NSApp.activationPolicy() != .regular {
            NSApp.setActivationPolicy(.regular)
        }
    }

    private func updateActivationPolicyForVisibleWindows() {
        guard model?.config.showInMenuBar == true else {
            ensureRegularActivationPolicy()
            return
        }
        let hasVisibleWindow = NSApp.windows.contains { window in
            window.isVisible && window.styleMask.contains(.titled)
        }
        let desired: NSApplication.ActivationPolicy = hasVisibleWindow ? .regular : .accessory
        if NSApp.activationPolicy() != desired {
            NSApp.setActivationPolicy(desired)
        }
    }

    func registerMainWindow(_ window: NSWindow) {
        guard mainWindow !== window else { return }
        mainWindow = window
        window.delegate = self
    }

    func setMenuBarVisible(_ visible: Bool) {
        if visible {
            guard statusItem == nil else { return }
            let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
            if let button = item.button {
                let image = NSImage(systemSymbolName: "note.text", accessibilityDescription: companionAppName)
                image?.isTemplate = true
                button.image = image
                button.toolTip = companionAppName
            }
            let menu = NSMenu()
            let openItem = NSMenuItem(title: "Open", action: #selector(menuOpen), keyEquivalent: "")
            openItem.target = self
            menu.addItem(openItem)

            let createItem = NSMenuItem(title: "Create Note", action: #selector(menuCreateNote), keyEquivalent: "")
            createItem.target = self
            menu.addItem(createItem)

            menu.addItem(.separator())

            let settingsItem = NSMenuItem(title: "Settings…", action: #selector(menuSettings), keyEquivalent: "")
            settingsItem.target = self
            menu.addItem(settingsItem)

            let aboutItem = NSMenuItem(title: "About \(companionAppName)", action: #selector(menuAbout), keyEquivalent: "")
            aboutItem.target = self
            menu.addItem(aboutItem)

            menu.addItem(.separator())

            let quitItem = NSMenuItem(title: "Quit", action: #selector(menuQuit), keyEquivalent: "q")
            quitItem.target = self
            menu.addItem(quitItem)

            item.menu = menu
            statusItem = item
        } else {
            if let item = statusItem {
                NSStatusBar.system.removeStatusItem(item)
                statusItem = nil
            }
            ensureRegularActivationPolicy()
            if mainWindow?.isVisible != true {
                showMainWindow()
            }
        }
    }

    func showMainWindow() {
        ensureRegularActivationPolicy()
        NSApp.activate(ignoringOtherApps: true)
        if let window = mainWindow {
            if window.isMiniaturized {
                window.deminiaturize(nil)
            }
            window.makeKeyAndOrderFront(nil)
        } else if let first = NSApp.windows.first(where: { $0.canBecomeMain }) {
            mainWindow = first
            first.delegate = self
            first.makeKeyAndOrderFront(nil)
        }
    }

    @objc private func menuOpen() {
        showMainWindow()
    }

    @objc private func menuCreateNote() {
        showMainWindow()
        model?.startNewNote()
    }

    @objc private func menuSettings() {
        ensureRegularActivationPolicy()
        NSApp.activate(ignoringOtherApps: true)
        if let openSettingsAction {
            openSettingsAction()
        } else {
            showMainWindow()
            model?.showConnectionSettings = true
        }
    }

    @objc private func menuAbout() {
        ensureRegularActivationPolicy()
        NSApp.activate(ignoringOtherApps: true)
        openAboutAction?()
    }

    @objc private func menuQuit() {
        NSApp.terminate(nil)
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        guard sender === mainWindow else {
            return true
        }
        if model?.config.showInMenuBar == true {
            sender.orderOut(nil)
            updateActivationPolicyForVisibleWindows()
            return false
        }
        guard let model, model.isDirty else {
            return true
        }
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = "Unsaved Changes"
        alert.informativeText = "You have unsaved edits. Close without saving?"
        alert.addButton(withTitle: "Cancel")
        alert.addButton(withTitle: "Close Without Saving")
        return alert.runModal() == .alertSecondButtonReturn
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if !flag {
            showMainWindow()
            return false
        }
        return true
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let model, model.isDirty else {
            return .terminateNow
        }
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = "Unsaved Changes"
        alert.informativeText = "You have unsaved edits. Quit without saving?"
        alert.addButton(withTitle: "Cancel")
        alert.addButton(withTitle: "Quit Without Saving")
        let response = alert.runModal()
        return response == .alertSecondButtonReturn ? .terminateNow : .terminateCancel
    }

    func applicationWillTerminate(_ notification: Notification) {
        if let observer = windowCloseObserver {
            NotificationCenter.default.removeObserver(observer)
            windowCloseObserver = nil
        }
        if let item = statusItem {
            NSStatusBar.system.removeStatusItem(item)
            statusItem = nil
        }
        model?.disconnect()
    }
}

@main
struct GnomeClipNotesCompanionApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate
    @StateObject private var model = AppModel()
    @Environment(\.openWindow) private var openWindow
    @Environment(\.openSettings) private var openSettings

    var body: some Scene {
        WindowGroup {
            ContentView(model: model)
                .frame(minWidth: 520, minHeight: 420)
                .background(WindowAccessor { window in
                    appDelegate.registerMainWindow(window)
                })
                .onAppear {
                    appDelegate.model = model
                    appDelegate.openAboutAction = { openWindow(id: "about") }
                    appDelegate.openSettingsAction = { openSettings() }
                    appDelegate.setMenuBarVisible(model.config.showInMenuBar)
                }
                .onChange(of: model.config.showInMenuBar) { _, visible in
                    appDelegate.setMenuBarVisible(visible)
                }
        }
        .defaultSize(width: 980, height: 680)
        .commands {
            CommandGroup(replacing: .appInfo) {
                Button("About \(companionAppName)") {
                    openWindow(id: "about")
                }
                Button("Check for Updates…") {
                    openWindow(id: "about")
                    model.checkForUpdates()
                }
            }
            CommandGroup(replacing: .newItem) {
                Button("New Note") {
                    model.startNewNote()
                }
                .keyboardShortcut("n", modifiers: .command)
                .disabled(!model.isConnected)

                Button("Save") {
                    model.save()
                }
                .keyboardShortcut("s", modifiers: .command)
                .disabled(!model.canSave)
            }
            CommandGroup(after: .textEditing) {
                Button("Find in Notes") {
                    model.requestSearchFocus()
                }
                .keyboardShortcut("f", modifiers: .command)
            }
            CommandMenu("View") {
                Button("Toggle Preview") {
                    model.togglePreview()
                }
                .keyboardShortcut("p", modifiers: [.command, .shift])
                .disabled(!model.hasOpenEditor)

                Divider()

                Button("Reconnect") {
                    model.reconnect()
                }
                .keyboardShortcut("r", modifiers: .command)
            }
        }

        Window("About \(companionAppName)", id: "about") {
            AboutView(model: model)
        }
        .windowResizability(.contentSize)

        Settings {
            ConnectionSettingsView(model: model, isSettingsWindow: true)
        }
    }
}
