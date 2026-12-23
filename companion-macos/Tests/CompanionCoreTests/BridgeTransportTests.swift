import Foundation
import Testing
@testable import CompanionCore

@Suite
struct BridgeTransportTests {
    @Test
    func mockProcessRoutesResponsesEventsAndDisconnects() async throws {
        let script = """
        echo '{"type":"event","event":"changed","timestamp":1}'
        echo 'not-json-line'
        while IFS= read -r line; do
          case "$line" in
            *'"method":"ping"'*)
              id=$(printf '%s' "$line" | sed -n 's/.*"request_id":\\([0-9]*\\).*/\\1/p')
              echo "{\\"type\\":\\"response\\",\\"request_id\\":$id,\\"ok\\":true,\\"result\\":{\\"version\\":\\"1.7.0\\",\\"max_content\\":1048576}}"
              ;;
            *'"method":"list_folders"'*)
              id=$(printf '%s' "$line" | sed -n 's/.*"request_id":\\([0-9]*\\).*/\\1/p')
              echo "{\\"type\\":\\"response\\",\\"request_id\\":$id,\\"ok\\":true,\\"result\\":{\\"folders\\":[{\\"id\\":1,\\"name\\":\\"Notes\\",\\"item_count\\":2,\\"position\\":1}]}}"
              ;;
            *'"method":"boom"'*)
              echo "simulated stderr failure" >&2
              exit 42
              ;;
          esac
        done
        """

        var continuation: AsyncStream<BridgeEvent>.Continuation!
        let stream = AsyncStream<BridgeEvent> { cont in
            continuation = cont
        }
        let eventSink = continuation!

        let client = try BridgeClient(
            executableURL: URL(fileURLWithPath: "/bin/sh"),
            arguments: ["-c", script]
        ) { event in
            eventSink.yield(event)
            if case .disconnected = event {
                eventSink.finish()
            }
        }
        defer {
            client.close()
            eventSink.finish()
        }

        var connectedVersion: String?
        var sawChanged = false
        var iterator = stream.makeAsyncIterator()
        while connectedVersion == nil || !sawChanged {
            guard let event = await iterator.next() else {
                Issue.record("Event stream ended before receiving connected and changed events")
                return
            }
            switch event {
            case .connected(let ping):
                connectedVersion = ping.version
            case .changed:
                sawChanged = true
            case .disconnected(let reason):
                Issue.record("Disconnected unexpectedly: \(reason)")
                return
            }
        }
        #expect(connectedVersion == "1.7.0")
        #expect(sawChanged)

        let folders: FoldersResponse = try await client.call("list_folders", params: ["include_history": false])
        #expect(folders.folders.count == 1)
        #expect(folders.folders[0].name == "Notes")

        do {
            let _: PingResult = try await client.call("boom", params: [:])
            Issue.record("Expected boom call to fail")
        } catch let error as BridgeErrorInfo {
            #expect(error.code == "DISCONNECTED")
        }

        var disconnectReason = ""
        while let event = await iterator.next() {
            if case .disconnected(let reason) = event {
                disconnectReason = reason
                break
            }
        }
        #expect(
            disconnectReason.contains("simulated stderr failure") || disconnectReason.contains("42"),
            "Unexpected disconnect reason: \(disconnectReason)"
        )
    }
}
