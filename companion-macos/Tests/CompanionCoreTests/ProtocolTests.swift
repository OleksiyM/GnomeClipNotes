import Foundation
import Testing
@testable import CompanionCore

@Suite
struct ProtocolTests {
    @Test
    func decodesAllBridgeResponsesAndDefaultsPinnedAt() throws {
        let foldersJSON = """
        {"folders":[{"id":1,"name":"Notes","item_count":3,"position":1},{"id":2,"name":"Trash","item_count":1,"position":2}]}
        """.data(using: .utf8)!
        let folders = try JSONDecoder().decode(FoldersResponse.self, from: foldersJSON).folders
        #expect(folders.count == 2)
        #expect(findTrashFolder(in: folders)?.id == 2)

        let searchJSON = """
        {"items":[{"id":10,"folder_id":1,"folder_name":"Notes","title":"Hello","snippet":"World","kind":"text","origin":"manual","source":"App","created_at":100,"updated_at":200,"copied_at":100}]}
        """.data(using: .utf8)!
        let items = try JSONDecoder().decode(SearchResponse.self, from: searchJSON).items
        #expect(items.count == 1)
        #expect(items[0].pinnedAt == 0)

        let detailsJSON = """
        {"id":10,"folder_id":1,"folder_name":"Notes","title":"Hello","kind":"text","origin":"manual","source":"App","source_id":"app","created_at":100,"updated_at":200,"copied_at":100,"char_count":5,"word_count":1,"category_name":"Work","subcategory_name":"Docs","comment":"Note comment"}
        """.data(using: .utf8)!
        let details = try JSONDecoder().decode(ItemDetails.self, from: detailsJSON)
        #expect(details.charCount == 5)
        #expect(details.categoryName == "Work")
        #expect(details.subcategoryName == "Docs")
        #expect(details.comment == "Note comment")
    }

    @Test
    func parsesConflictError() throws {
        let json = """
        {
          "code": "CONFLICT",
          "message": "Item revision does not match expected_revision",
          "details": {
            "current_revision": "abcd1234",
            "title": "Server title",
            "content": "Server body",
            "updated_at": 12345
          }
        }
        """.data(using: .utf8)!
        let err = try JSONDecoder().decode(BridgeErrorInfo.self, from: json)
        #expect(err.code == "CONFLICT")
        #expect(err.conflictDetails?.currentRevision == "abcd1234")
        #expect(err.conflictDetails?.title == "Server title")
        #expect(err.conflictDetails?.content == "Server body")
        #expect(err.conflictDetails?.updatedAt == 12345)
    }

    @Test
    func searchParamsAndActiveFilterCount() {
        var params = SearchParams(
            query: "swift",
            folderId: 1,
            kind: "link",
            since: 1000,
            until: 2000,
            pinned: true,
            limit: 50,
            offset: 0
        )
        #expect(params.hasActiveFilters)
        #expect(params.activeFilterCount == 3)

        let obj = params.toJSONObject()
        #expect(obj["include_history"] as? Bool == false)
        #expect(obj["query"] as? String == "swift")
        #expect(obj["folder_id"] as? Int64 == 1)
        #expect(obj["kind"] as? String == "link")
        #expect(obj["since"] as? Int64 == 1000)
        #expect(obj["until"] as? Int64 == 2000)
        #expect(obj["pinned"] as? Bool == true)

        params = SearchParams(comment: "urgent")
        #expect(params.activeFilterCount == 1)
        #expect(SearchParams().activeFilterCount == 0)
    }

    @Test
    func computeDateRangePresets() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(secondsFromGMT: 0)!
        // Wednesday 2026-12-23 15:30:00 UTC
        let comps = DateComponents(year: 2026, month: 12, day: 23, hour: 15, minute: 30, second: 0)
        let now = calendar.date(from: comps)!
        let startOfToday = Int64(calendar.startOfDay(for: now).timeIntervalSince1970)

        let any = computeDateRange(preset: .anyTime, now: now, calendar: calendar)
        #expect(any.since == 0)
        #expect(any.until == 0)

        let today = computeDateRange(preset: .today, now: now, calendar: calendar)
        #expect(today.since == startOfToday)
        #expect(today.until == 0)

        let yesterday = computeDateRange(preset: .yesterday, now: now, calendar: calendar)
        #expect(yesterday.since == startOfToday - 86_400)
        #expect(yesterday.until == startOfToday - 1)

        let thisWeek = computeDateRange(preset: .thisWeek, now: now, calendar: calendar)
        // Monday 2026-12-21 is 2 days before Wednesday 2026-12-23.
        #expect(thisWeek.since == startOfToday - 2 * 86_400)
        #expect(thisWeek.until == 0)

        let last30 = computeDateRange(preset: .last30Days, now: now, calendar: calendar)
        #expect(last30.since == Int64(now.timeIntervalSince1970) - 30 * 86_400)
        #expect(last30.until == 0)

        let from = calendar.date(from: DateComponents(year: 2026, month: 12, day: 20, hour: 10))!
        let to = calendar.date(from: DateComponents(year: 2026, month: 12, day: 22, hour: 4))!
        let custom = computeDateRange(preset: .custom, customFrom: from, customTo: to, now: now, calendar: calendar)
        #expect(custom.since == Int64(calendar.startOfDay(for: from).timeIntervalSince1970))
        #expect(custom.until == Int64(calendar.startOfDay(for: to).timeIntervalSince1970) + 86_399)
    }

    @Test
    func validatesSSHHostAndQuotesRemoteCommand() throws {
        #expect(try validateSSHHost(" user@dell ") == "user@dell")
        #expect(throws: (any Error).self) { _ = try validateSSHHost("") }
        #expect(throws: (any Error).self) { _ = try validateSSHHost("-oProxyCommand=bad") }
        #expect(throws: (any Error).self) { _ = try validateSSHHost("host with space") }
        #expect(throws: (any Error).self) { _ = try validateSSHHost("host\nline") }

        #expect(quotePosixShellArg("a'b") == "'a'\\''b'")

        let defaultCmd = try buildRemoteBridgeCommand("gnome-clip-notes")
        #expect(defaultCmd.contains("DBUS_SESSION_BUS_ADDRESS"))
        #expect(defaultCmd.contains("exec gnome-clip-notes --bridge"))

        let tildeCmd = try buildRemoteBridgeCommand("~/my dir/gcn'x")
        #expect(tildeCmd.contains("exec \"$HOME\"/'my dir/gcn'\\''x' --bridge"))

        #expect(throws: (any Error).self) { _ = try buildRemoteBridgeCommand("~") }
        #expect(throws: (any Error).self) { _ = try buildRemoteBridgeCommand("bad\npath") }
    }

    @Test
    func trashHelpersAndContentCounts() {
        let makeItem: (Int64, Int64, String) -> SearchItem = { id, folderId, folderName in
            SearchItem(
                id: id, folderId: folderId, folderName: folderName,
                title: "Item \(id)", snippet: "", kind: "text", origin: "manual",
                source: "", createdAt: 1, updatedAt: 1, copiedAt: 1
            )
        }
        let items = [
            makeItem(1, 1, "Notes"),
            makeItem(2, 2, "Trash"),
            makeItem(3, 3, "Work"),
        ]
        #expect(filterGlobalTrash(items, selectedFolderId: nil).map(\.id) == [1, 3])
        #expect(filterGlobalTrash(items, selectedFolderId: 2).count == 3)

        let counts = contentCounts("Hello  world\nпривет")
        #expect(counts.words == 3)
        #expect(counts.chars == "Hello  world\nпривет".count)
    }
}
