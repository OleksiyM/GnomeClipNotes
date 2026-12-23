import Foundation
#if canImport(Darwin)
import Darwin
#elseif canImport(Glibc)
import Glibc
#endif

public enum BridgeEvent: Sendable {
    case connected(PingResult)
    case changed
    case disconnected(String)
}

public final class BridgeClient: @unchecked Sendable {
    private let process: Process
    private let stdinHandle: FileHandle
    private let stdoutHandle: FileHandle
    private let stderrHandle: FileHandle
    private let onEvent: @Sendable (BridgeEvent) -> Void

    private let writerQueue = DispatchQueue(label: "io.github.OleksiyM.GnomeClipNotes.Companion.bridge.writer")
    private let stdoutQueue = DispatchQueue(label: "io.github.OleksiyM.GnomeClipNotes.Companion.bridge.stdout")
    private let stderrQueue = DispatchQueue(label: "io.github.OleksiyM.GnomeClipNotes.Companion.bridge.stderr")

    private let lock = NSLock()
    private var nextId: UInt64 = 1
    private var pending: [UInt64: (Result<Data, BridgeErrorInfo>) -> Void] = [:]
    private var stderrTail: [String] = []
    private var isClosed = false

    public static func connect(
        config: ClientConfig,
        onEvent: @escaping @Sendable (BridgeEvent) -> Void
    ) throws -> BridgeClient {
        switch config.mode {
        case .local:
            let executable = resolveLocalBridgePath(config.bridgePath)
            let url = URL(fileURLWithPath: executable)
            return try BridgeClient(
                executableURL: url,
                arguments: ["--bridge"],
                onEvent: onEvent
            )
        case .ssh:
            let host = try validateSSHHost(config.sshHost)
            let remoteCommand = try buildRemoteBridgeCommand(config.remoteBridgePath)
            let args = [
                "-T",
                "-o", "BatchMode=yes",
                "-o", "ServerAliveInterval=10",
                "-o", "ServerAliveCountMax=2",
                "-o", "ConnectTimeout=10",
                "--",
                host,
                remoteCommand,
            ]
            return try BridgeClient(
                executableURL: URL(fileURLWithPath: "/usr/bin/ssh"),
                arguments: args,
                onEvent: onEvent
            )
        }
    }

    public init(
        executableURL: URL,
        arguments: [String],
        environment: [String: String]? = nil,
        onEvent: @escaping @Sendable (BridgeEvent) -> Void
    ) throws {
        let process = Process()
        process.executableURL = executableURL
        process.arguments = arguments
        if let environment {
            process.environment = environment
        }

        let stdinPipe = Pipe()
        let stdoutPipe = Pipe()
        let stderrPipe = Pipe()
        process.standardInput = stdinPipe
        process.standardOutput = stdoutPipe
        process.standardError = stderrPipe

        do {
            try process.run()
        } catch {
            throw BridgeErrorInfo.disconnected("Failed to launch bridge process: \(error.localizedDescription)")
        }

        self.process = process
        self.stdinHandle = stdinPipe.fileHandleForWriting
        self.stdoutHandle = stdoutPipe.fileHandleForReading
        self.stderrHandle = stderrPipe.fileHandleForReading
        self.onEvent = onEvent

        startStderrReader()
        startStdoutReader()
        sendStartupPing()
    }

    deinit {
        close()
    }

    public func call<T: Decodable & Sendable>(
        _ method: String,
        params: [String: Any] = [:]
    ) async throws -> T {
        let data: Data = try await withCheckedThrowingContinuation { continuation in
            enqueueCall(method: method, params: params) { result in
                continuation.resume(with: result)
            }
        }
        do {
            return try JSONDecoder().decode(T.self, from: data)
        } catch {
            throw BridgeErrorInfo.protocolError("Invalid response for \(method): \(error.localizedDescription)")
        }
    }

    public func close() {
        let callbacks: [(Result<Data, BridgeErrorInfo>) -> Void]
        lock.lock()
        if isClosed {
            lock.unlock()
            return
        }
        isClosed = true
        callbacks = Array(pending.values)
        pending.removeAll()
        lock.unlock()

        writerQueue.async { [stdinHandle] in
            try? stdinHandle.close()
        }
        if process.isRunning {
            process.terminate()
            let deadline = Date().addingTimeInterval(0.3)
            while process.isRunning && Date() < deadline {
                Thread.sleep(forTimeInterval: 0.01)
            }
            if process.isRunning {
                kill(process.processIdentifier, SIGKILL)
            }
        }
        let err = BridgeErrorInfo.disconnected("Connection closed")
        for cb in callbacks {
            cb(.failure(err))
        }
    }

    private func enqueueCall(
        method: String,
        params: [String: Any],
        completion: @escaping (Result<Data, BridgeErrorInfo>) -> Void
    ) {
        lock.lock()
        if isClosed {
            lock.unlock()
            completion(.failure(.disconnected("Connection closed")))
            return
        }
        let id = nextId
        nextId += 1
        pending[id] = completion
        lock.unlock()

        let payload: [String: Any] = [
            "request_id": id,
            "method": method,
            "params": params,
        ]
        guard let jsonData = try? JSONSerialization.data(withJSONObject: payload, options: []) else {
            takeCallback(for: id)?(.failure(.protocolError("Cannot encode request for \(method)")))
            return
        }
        var lineData = jsonData
        lineData.append(0x0A)

        writerQueue.async { [weak self] in
            guard let self else { return }
            do {
                try self.stdinHandle.write(contentsOf: lineData)
            } catch {
                self.takeCallback(for: id)?(.failure(.disconnected("Bridge stdin closed: \(error.localizedDescription)")))
            }
        }
    }

    private func sendStartupPing() {
        enqueueCall(method: "ping", params: [:]) { [weak self] result in
            guard let self else { return }
            switch result {
            case .success(let data):
                if let ping = try? JSONDecoder().decode(PingResult.self, from: data) {
                    self.onEvent(.connected(ping))
                } else {
                    self.onEvent(.disconnected("Invalid ping response from bridge."))
                }
            case .failure(let error):
                self.onEvent(.disconnected(error.localizedDescription))
            }
        }
    }

    private func takeCallback(for id: UInt64) -> ((Result<Data, BridgeErrorInfo>) -> Void)? {
        lock.lock()
        defer { lock.unlock() }
        return pending.removeValue(forKey: id)
    }

    private func pushStderr(_ line: String) {
        lock.lock()
        if stderrTail.count >= 8 {
            stderrTail.removeFirst()
        }
        stderrTail.append(line)
        lock.unlock()
    }

    private func stderrSummary() -> String {
        lock.lock()
        defer { lock.unlock() }
        return stderrTail.joined(separator: " | ")
    }

    private func startStderrReader() {
        stderrQueue.async { [weak self] in
            guard let self else { return }
            var buffer = Data()
            while true {
                let chunk = self.stderrHandle.availableData
                if chunk.isEmpty {
                    break
                }
                buffer.append(chunk)
                while let newlineIndex = buffer.firstIndex(of: 0x0A) {
                    let lineData = buffer.subdata(in: 0..<newlineIndex)
                    buffer.removeSubrange(0...newlineIndex)
                    if let line = String(data: lineData, encoding: .utf8)?
                        .trimmingCharacters(in: .whitespacesAndNewlines),
                       !line.isEmpty {
                        self.pushStderr(line)
                    }
                }
            }
            if !buffer.isEmpty,
               let tail = String(data: buffer, encoding: .utf8)?
                .trimmingCharacters(in: .whitespacesAndNewlines),
               !tail.isEmpty {
                self.pushStderr(tail)
            }
        }
    }

    private func startStdoutReader() {
        stdoutQueue.async { [weak self] in
            guard let self else { return }
            var buffer = Data()
            while true {
                let chunk = self.stdoutHandle.availableData
                if chunk.isEmpty {
                    break
                }
                buffer.append(chunk)
                while let newlineIndex = buffer.firstIndex(of: 0x0A) {
                    let lineData = buffer.subdata(in: 0..<newlineIndex)
                    buffer.removeSubrange(0...newlineIndex)
                    self.handleInboundLine(lineData)
                }
            }
            if !buffer.isEmpty {
                self.handleInboundLine(buffer)
            }
            self.handleEOF()
        }
    }

    private func handleInboundLine(_ data: Data) {
        guard let trimmed = String(data: data, encoding: .utf8)?
            .trimmingCharacters(in: .whitespacesAndNewlines),
              !trimmed.isEmpty,
              let cleanData = trimmed.data(using: .utf8),
              let jsonObject = try? JSONSerialization.jsonObject(with: cleanData, options: []),
              let dict = jsonObject as? [String: Any],
              let type = dict["type"] as? String
        else {
            return
        }

        switch type {
        case "event":
            if (dict["event"] as? String) == "changed" {
                onEvent(.changed)
            }
        case "response":
            guard let id = extractRequestId(dict["request_id"]) else { return }
            let ok = (dict["ok"] as? Bool) ?? false
            let result: Result<Data, BridgeErrorInfo>
            if ok {
                let value = dict["result"] ?? NSNull()
                if let encoded = try? JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed]) {
                    result = .success(encoded)
                } else {
                    result = .failure(.protocolError("Unable to serialize bridge response payload."))
                }
            } else {
                if let errorObj = dict["error"],
                   let errorData = try? JSONSerialization.data(withJSONObject: errorObj, options: []),
                   let decoded = try? JSONDecoder().decode(BridgeErrorInfo.self, from: errorData) {
                    result = .failure(decoded)
                } else {
                    result = .failure(.protocolError("Unknown bridge error"))
                }
            }
            takeCallback(for: id)?(result)
        default:
            break
        }
    }

    private func extractRequestId(_ raw: Any?) -> UInt64? {
        if let number = raw as? NSNumber {
            return number.uint64Value
        }
        if let string = raw as? String {
            return UInt64(string)
        }
        return nil
    }

    private func handleEOF() {
        let callbacks: [(Result<Data, BridgeErrorInfo>) -> Void]
        let alreadyClosed: Bool
        lock.lock()
        alreadyClosed = isClosed
        isClosed = true
        callbacks = Array(pending.values)
        pending.removeAll()
        lock.unlock()

        if alreadyClosed {
            return
        }

        // Wait briefly so stderr reader finishes capturing the final error lines.
        let waitDeadline = Date().addingTimeInterval(0.15)
        while process.isRunning && Date() < waitDeadline {
            Thread.sleep(forTimeInterval: 0.01)
        }
        let statusNote: String? = process.isRunning ? nil : "Bridge exited (status \(process.terminationStatus))"
        let stderrNote = stderrSummary()
        let reason: String
        switch (!stderrNote.isEmpty, statusNote) {
        case (true, let st?):
            reason = "\(st): \(stderrNote)"
        case (true, nil):
            reason = stderrNote
        case (false, let st?):
            reason = st
        case (false, nil):
            reason = "Bridge connection lost"
        }

        let err = BridgeErrorInfo.disconnected(reason)
        for cb in callbacks {
            cb(.failure(err))
        }
        onEvent(.disconnected(reason))
    }
}
