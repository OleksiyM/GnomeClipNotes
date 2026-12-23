import Foundation

/// Zero-dependency GFM Markdown to self-contained, inert HTML renderer
/// mirroring the security contract in `src/preview_html.rs`.
public enum MarkdownRenderer {
    public static let contentSecurityPolicy =
        "default-src 'none'; style-src 'unsafe-inline'; img-src 'none'; "
        + "base-uri 'none'; form-action 'none'; frame-src 'none'"

    public static func render(_ markdown: String, dark: Bool) -> String {
        let normalized = markdown
            .replacingOccurrences(of: "\r\n", with: "\n")
            .replacingOccurrences(of: "\r", with: "\n")
        let lines = normalized.components(separatedBy: "\n")
        let body = renderBlocks(lines)
        return wrapPage(body: body, dark: dark)
    }

    public static func escapeHTML(_ value: String) -> String {
        var out = String()
        out.reserveCapacity(value.count)
        for ch in value {
            switch ch {
            case "&": out.append("&amp;")
            case "<": out.append("&lt;")
            case ">": out.append("&gt;")
            default: out.append(ch)
            }
        }
        return out
    }

    public static func escapeAttribute(_ value: String) -> String {
        var out = String()
        out.reserveCapacity(value.count)
        for ch in value {
            switch ch {
            case "&": out.append("&amp;")
            case "<": out.append("&lt;")
            case ">": out.append("&gt;")
            case "\"": out.append("&quot;")
            case "'": out.append("&#39;")
            default:
                if ch.unicodeScalars.allSatisfy({ CharacterSet.controlCharacters.contains($0) }) {
                    out.append(" ")
                } else {
                    out.append(ch)
                }
            }
        }
        return out
    }

    public static func allowedHref(_ href: String) -> String? {
        if href.hasPrefix("#") {
            let hasControl = href.unicodeScalars.contains { CharacterSet.controlCharacters.contains($0) }
            return hasControl ? nil : href
        }
        let lower = href.lowercased()
        if lower.hasPrefix("http://") || lower.hasPrefix("https://") {
            return href
        }
        return nil
    }

    // MARK: - Block parser

    private static func renderBlocks(_ lines: [String]) -> String {
        var html = ""
        var i = 0

        while i < lines.count {
            let line = lines[i]
            let trimmed = line.trimmingCharacters(in: .whitespaces)

            if trimmed.isEmpty {
                i += 1
                continue
            }

            // Fenced code block (``` or ~~~)
            if let fence = parseCodeFenceOpen(line) {
                i += 1
                var codeLines: [String] = []
                while i < lines.count {
                    if isCodeFenceClose(lines[i], char: fence.char, minCount: fence.count) {
                        i += 1
                        break
                    }
                    codeLines.append(lines[i])
                    i += 1
                }
                let joined = codeLines.isEmpty ? "" : codeLines.joined(separator: "\n") + "\n"
                let langAttr: String
                if !fence.language.isEmpty {
                    langAttr = " class=\"language-\(escapeAttribute(fence.language))\""
                } else {
                    langAttr = ""
                }
                html += "<pre><code\(langAttr)>\(escapeHTML(joined))</code></pre>\n"
                continue
            }

            // ATX heading
            if let heading = parseHeading(line) {
                html += "<h\(heading.level)>\(renderInline(heading.text))</h\(heading.level)>\n"
                i += 1
                continue
            }

            // Horizontal rule
            if isHorizontalRule(trimmed) {
                html += "<hr>\n"
                i += 1
                continue
            }

            // Blockquote
            if isBlockquoteLine(line) {
                var quoteLines: [String] = []
                while i < lines.count && isBlockquoteLine(lines[i]) {
                    quoteLines.append(stripBlockquotePrefix(lines[i]))
                    i += 1
                }
                let inner = renderBlocks(quoteLines)
                html += "<blockquote>\n\(inner)</blockquote>\n"
                continue
            }

            // GFM Table
            if i + 1 < lines.count,
               let alignments = parseTableSeparator(lines[i + 1]),
               lines[i].contains("|") {
                let headerCells = splitTableRow(lines[i])
                i += 2
                var bodyRows: [[String]] = []
                while i < lines.count {
                    let rowLine = lines[i]
                    if rowLine.trimmingCharacters(in: .whitespaces).isEmpty || !rowLine.contains("|") {
                        break
                    }
                    bodyRows.append(splitTableRow(rowLine))
                    i += 1
                }
                html += renderTable(headers: headerCells, alignments: alignments, rows: bodyRows)
                continue
            }

            // Lists (unordered / ordered / nested / task lists)
            if parseListItem(line) != nil {
                let parsed = parseList(lines, start: i)
                html += parsed.html
                i = parsed.nextIndex
                continue
            }

            // Paragraph
            var paraLines: [String] = []
            while i < lines.count {
                let current = lines[i]
                let curTrimmed = current.trimmingCharacters(in: .whitespaces)
                if curTrimmed.isEmpty { break }
                if !paraLines.isEmpty {
                    if parseCodeFenceOpen(current) != nil
                        || parseHeading(current) != nil
                        || isHorizontalRule(curTrimmed)
                        || isBlockquoteLine(current)
                        || parseListItem(current) != nil {
                        break
                    }
                    if i + 1 < lines.count && current.contains("|") && parseTableSeparator(lines[i + 1]) != nil {
                        break
                    }
                }
                paraLines.append(current)
                i += 1
            }
            html += "<p>\(renderParagraphLines(paraLines))</p>\n"
        }

        return html
    }

    private static func renderParagraphLines(_ lines: [String]) -> String {
        var result = ""
        for (idx, line) in lines.enumerated() {
            let isLast = idx == lines.count - 1
            if !isLast && line.hasSuffix("  ") {
                let stripped = stripTrailingSpaces(line)
                result += renderInline(stripped) + "<br>\n"
            } else if !isLast && line.hasSuffix("\\") {
                let stripped = String(line.dropLast())
                result += renderInline(stripped) + "<br>\n"
            } else {
                result += renderInline(line.trimmingCharacters(in: .whitespaces))
                if !isLast {
                    result += "\n"
                }
            }
        }
        return result
    }

    private static func stripTrailingSpaces(_ s: String) -> String {
        var chars = Array(s)
        while let last = chars.last, last == " " || last == "\t" {
            chars.removeLast()
        }
        return String(chars).trimmingCharacters(in: .whitespaces)
    }

    private static func leadingIndent(_ line: String) -> Int {
        var count = 0
        for ch in line {
            if ch == " " {
                count += 1
            } else if ch == "\t" {
                count += 4
            } else {
                break
            }
        }
        return count
    }

    private static func parseCodeFenceOpen(_ line: String) -> (char: Character, count: Int, language: String)? {
        let trimmed = line.drop(while: { $0 == " " })
        let indent = line.count - trimmed.count
        guard indent <= 3, let first = trimmed.first, (first == "`" || first == "~") else {
            return nil
        }
        var count = 0
        for ch in trimmed {
            if ch == first { count += 1 } else { break }
        }
        guard count >= 3 else { return nil }
        let rest = String(trimmed.dropFirst(count)).trimmingCharacters(in: .whitespaces)
        if first == "`" && rest.contains("`") {
            return nil
        }
        let rawLang = rest.split(whereSeparator: { $0.isWhitespace }).first.map(String.init) ?? ""
        let safeLang = String(rawLang.filter { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" || $0 == "+" || $0 == "#" })
        return (first, count, safeLang)
    }

    private static func isCodeFenceClose(_ line: String, char: Character, minCount: Int) -> Bool {
        let trimmed = line.drop(while: { $0 == " " })
        let indent = line.count - trimmed.count
        guard indent <= 3 else { return false }
        var count = 0
        for ch in trimmed {
            if ch == char { count += 1 } else { break }
        }
        guard count >= minCount else { return false }
        return trimmed.dropFirst(count).allSatisfy { $0 == " " || $0 == "\t" }
    }

    private static func parseHeading(_ line: String) -> (level: Int, text: String)? {
        let trimmed = line.drop(while: { $0 == " " })
        guard line.count - trimmed.count <= 3 else { return nil }
        var level = 0
        for ch in trimmed {
            if ch == "#" { level += 1 } else { break }
        }
        guard level >= 1 && level <= 6 else { return nil }
        let after = trimmed.dropFirst(level)
        guard after.isEmpty || after.first == " " || after.first == "\t" else { return nil }
        var text = String(after).trimmingCharacters(in: .whitespaces)
        // Strip optional closing # sequence
        if let lastNonHash = text.lastIndex(where: { $0 != "#" }) {
            let nextIdx = text.index(after: lastNonHash)
            if nextIdx < text.endIndex && text[lastNonHash] == " " {
                text = String(text[..<lastNonHash]).trimmingCharacters(in: .whitespaces)
            }
        } else if text.allSatisfy({ $0 == "#" }) {
            text = ""
        }
        return (level, text)
    }

    private static func isHorizontalRule(_ trimmed: String) -> Bool {
        let compact = trimmed.filter { $0 != " " && $0 != "\t" }
        guard compact.count >= 3, let first = compact.first,
              first == "-" || first == "*" || first == "_" else {
            return false
        }
        return compact.allSatisfy { $0 == first }
    }

    private static func isBlockquoteLine(_ line: String) -> Bool {
        let trimmed = line.drop(while: { $0 == " " })
        return line.count - trimmed.count <= 3 && trimmed.first == ">"
    }

    private static func stripBlockquotePrefix(_ line: String) -> String {
        let trimmed = line.drop(while: { $0 == " " })
        let after = trimmed.dropFirst()
        if after.first == " " {
            return String(after.dropFirst())
        }
        return String(after)
    }

    // MARK: - Tables

    private enum ColumnAlign {
        case none, left, center, right

        var attr: String {
            switch self {
            case .none: return ""
            case .left: return " style=\"text-align: left\""
            case .center: return " style=\"text-align: center\""
            case .right: return " style=\"text-align: right\""
            }
        }
    }

    private static func parseTableSeparator(_ line: String) -> [ColumnAlign]? {
        let cells = splitTableRow(line)
        guard !cells.isEmpty, line.contains("-") else { return nil }
        var alignments: [ColumnAlign] = []
        for rawCell in cells {
            let cell = rawCell.trimmingCharacters(in: .whitespaces)
            guard !cell.isEmpty else { return nil }
            let leftColon = cell.hasPrefix(":")
            let rightColon = cell.hasSuffix(":")
            var inner = Substring(cell)
            if leftColon { inner = inner.dropFirst() }
            if rightColon && !inner.isEmpty { inner = inner.dropLast() }
            guard !inner.isEmpty && inner.allSatisfy({ $0 == "-" }) else {
                return nil
            }
            if leftColon && rightColon {
                alignments.append(.center)
            } else if rightColon {
                alignments.append(.right)
            } else if leftColon {
                alignments.append(.left)
            } else {
                alignments.append(.none)
            }
        }
        return alignments
    }

    private static func splitTableRow(_ line: String) -> [String] {
        var trimmed = line.trimmingCharacters(in: .whitespaces)
        if trimmed.hasPrefix("|") {
            trimmed.removeFirst()
        }
        if trimmed.hasSuffix("|") && !trimmed.hasSuffix("\\|") {
            trimmed.removeLast()
        }
        var cells: [String] = []
        var current = ""
        let chars = Array(trimmed)
        var i = 0
        while i < chars.count {
            if chars[i] == "\\" && i + 1 < chars.count && chars[i + 1] == "|" {
                current.append("|")
                i += 2
            } else if chars[i] == "|" {
                cells.append(current.trimmingCharacters(in: .whitespaces))
                current = ""
                i += 1
            } else {
                current.append(chars[i])
                i += 1
            }
        }
        cells.append(current.trimmingCharacters(in: .whitespaces))
        return cells
    }

    private static func renderTable(headers: [String], alignments: [ColumnAlign], rows: [[String]]) -> String {
        let colCount = max(headers.count, alignments.count)
        var out = "<table>\n<thead>\n<tr>"
        for col in 0..<colCount {
            let text = col < headers.count ? headers[col] : ""
            let align = col < alignments.count ? alignments[col].attr : ""
            out += "<th\(align)>\(renderInline(text))</th>"
        }
        out += "</tr>\n</thead>\n<tbody>\n"
        for row in rows {
            out += "<tr>"
            for col in 0..<colCount {
                let text = col < row.count ? row[col] : ""
                let align = col < alignments.count ? alignments[col].attr : ""
                out += "<td\(align)>\(renderInline(text))</td>"
            }
            out += "</tr>\n"
        }
        out += "</tbody>\n</table>\n"
        return out
    }

    // MARK: - Lists

    private struct ListItem {
        let indent: Int
        let ordered: Bool
        let startNumber: Int
        let text: String
        let taskChecked: Bool?
    }

    private static func parseListItem(_ line: String) -> ListItem? {
        let indent = leadingIndent(line)
        let afterIndent = String(line.drop(while: { $0 == " " || $0 == "\t" }))
        guard !afterIndent.isEmpty else { return nil }

        // Unordered: -, *, +
        if let first = afterIndent.first, (first == "-" || first == "*" || first == "+") {
            let rest = afterIndent.dropFirst()
            guard rest.first == " " || rest.first == "\t" else { return nil }
            let body = String(rest.drop(while: { $0 == " " || $0 == "\t" }))
            if let task = parseTaskPrefix(body) {
                return ListItem(indent: indent, ordered: false, startNumber: 1, text: task.text, taskChecked: task.checked)
            }
            return ListItem(indent: indent, ordered: false, startNumber: 1, text: body, taskChecked: nil)
        }

        // Ordered: 1. or 1)
        var digits = ""
        for ch in afterIndent {
            if ch.isASCII && ch.isNumber {
                digits.append(ch)
            } else {
                break
            }
        }
        if !digits.isEmpty && digits.count <= 9 {
            let afterDigits = afterIndent.dropFirst(digits.count)
            if let delim = afterDigits.first, (delim == "." || delim == ")") {
                let rest = afterDigits.dropFirst()
                if rest.first == " " || rest.first == "\t" {
                    let body = String(rest.drop(while: { $0 == " " || $0 == "\t" }))
                    let num = Int(digits) ?? 1
                    return ListItem(indent: indent, ordered: true, startNumber: num, text: body, taskChecked: nil)
                }
            }
        }
        return nil
    }

    private static func parseTaskPrefix(_ body: String) -> (checked: Bool, text: String)? {
        if body.hasPrefix("[ ] ") || body == "[ ]" {
            return (false, body.count > 4 ? String(body.dropFirst(4)) : "")
        }
        if body.hasPrefix("[x] ") || body.hasPrefix("[X] ") || body == "[x]" || body == "[X]" {
            return (true, body.count > 4 ? String(body.dropFirst(4)) : "")
        }
        return nil
    }

    private static func parseList(_ lines: [String], start: Int) -> (html: String, nextIndex: Int) {
        guard let firstItem = parseListItem(lines[start]) else {
            return ("", start + 1)
        }
        let baseIndent = firstItem.indent
        let isOrdered = firstItem.ordered
        let tag = isOrdered ? "ol" : "ul"
        let startAttr = (isOrdered && firstItem.startNumber != 1) ? " start=\"\(firstItem.startNumber)\"" : ""
        var out = "<\(tag)\(startAttr)>\n"
        var i = start

        while i < lines.count {
            let line = lines[i]
            if line.trimmingCharacters(in: .whitespaces).isEmpty {
                // Continue list only if another item at >= baseIndent follows.
                var lookahead = i
                while lookahead < lines.count && lines[lookahead].trimmingCharacters(in: .whitespaces).isEmpty {
                    lookahead += 1
                }
                if lookahead < lines.count, let nextItem = parseListItem(lines[lookahead]),
                   nextItem.indent == baseIndent && nextItem.ordered == isOrdered {
                    i = lookahead
                    continue
                }
                break
            }
            guard let item = parseListItem(line),
                  item.indent == baseIndent,
                  item.ordered == isOrdered else {
                break
            }
            i += 1
            var itemHTML = ""
            if let checked = item.taskChecked {
                let checkedAttr = checked ? " checked=\"\"" : ""
                itemHTML += "<input type=\"checkbox\" disabled=\"\"\(checkedAttr)>"
            }
            itemHTML += renderInline(item.text)

            // Nested lists immediately below
            while i < lines.count {
                let nextLine = lines[i]
                if nextLine.trimmingCharacters(in: .whitespaces).isEmpty {
                    break
                }
                if let childItem = parseListItem(nextLine), childItem.indent > baseIndent {
                    let nested = parseList(lines, start: i)
                    itemHTML += "\n" + nested.html
                    i = nested.nextIndex
                } else {
                    break
                }
            }
            out += "<li>\(itemHTML)</li>\n"
        }

        out += "</\(tag)>\n"
        return (out, i)
    }

    // MARK: - Inline parser

    private static func renderInline(_ text: String) -> String {
        let chars = Array(text)
        return parseInlineSlice(chars, from: 0, to: chars.count)
    }

    private static func parseInlineSlice(_ chars: [Character], from start: Int, to end: Int) -> String {
        var out = ""
        var i = start

        while i < end {
            let ch = chars[i]

            // Backslash escape for ASCII punctuation
            if ch == "\\" && i + 1 < end && isAsciiPunctuation(chars[i + 1]) {
                out += escapeHTML(String(chars[i + 1]))
                i += 2
                continue
            }

            // Code span
            if ch == "`" {
                var tickCount = 0
                while i + tickCount < end && chars[i + tickCount] == "`" {
                    tickCount += 1
                }
                if let closeStart = findClosingTicks(chars, from: i + tickCount, to: end, count: tickCount) {
                    var content = String(chars[(i + tickCount)..<closeStart])
                    if content.count >= 2 && content.hasPrefix(" ") && content.hasSuffix(" ") && !content.allSatisfy({ $0 == " " }) {
                        content = String(content.dropFirst().dropLast())
                    }
                    out += "<code>\(escapeHTML(content))</code>"
                    i = closeStart + tickCount
                    continue
                } else {
                    out += String(repeating: "`", count: tickCount)
                    i += tickCount
                    continue
                }
            }

            // Image: ![alt](url) -> inert text placeholder
            if ch == "!" && i + 1 < end && chars[i + 1] == "[" {
                if let parsed = parseBracketLink(chars, openBracket: i + 1, to: end) {
                    let plainAlt = stripInlineMarkup(String(chars[parsed.labelStart..<parsed.labelEnd]))
                    let collapsed = plainAlt.split(whereSeparator: { $0.isWhitespace }).joined(separator: " ")
                    let placeholder = collapsed.isEmpty ? "[image]" : "[image: \(collapsed)]"
                    out += escapeHTML(placeholder)
                    i = parsed.nextIndex
                    continue
                }
            }

            // Link: [label](url "title")
            if ch == "[" {
                if let parsed = parseBracketLink(chars, openBracket: i, to: end) {
                    let labelHTML = parseInlineSlice(chars, from: parsed.labelStart, to: parsed.labelEnd)
                    if let safeHref = allowedHref(parsed.url) {
                        let escapedHref = escapeAttribute(safeHref)
                        let titleAttr = parsed.title.isEmpty ? "" : " title=\"\(escapeAttribute(parsed.title))\""
                        let externalAttr = safeHref.hasPrefix("#") ? "" : " target=\"_blank\" rel=\"noopener noreferrer\""
                        out += "<a href=\"\(escapedHref)\"\(titleAttr)\(externalAttr)>\(labelHTML)</a>"
                    } else {
                        out += labelHTML
                    }
                    i = parsed.nextIndex
                    continue
                }
            }

            // Autolink <https://...> or literal escaped HTML <...>
            if ch == "<" {
                if let closeIdx = chars[(i + 1)..<end].firstIndex(of: ">") {
                    let candidate = String(chars[(i + 1)..<closeIdx])
                    if !candidate.contains(" ") && !candidate.contains("\t"),
                       let safeHref = allowedHref(candidate),
                       !safeHref.hasPrefix("#") {
                        let escapedHref = escapeAttribute(safeHref)
                        out += "<a href=\"\(escapedHref)\" target=\"_blank\" rel=\"noopener noreferrer\">\(escapeHTML(safeHref))</a>"
                        i = closeIdx + 1
                        continue
                    }
                }
                out += "&lt;"
                i += 1
                continue
            }

            // Strikethrough ~~...~~
            if ch == "~" && i + 1 < end && chars[i + 1] == "~" {
                if let closeIdx = findDoubleDelimiter(chars, from: i + 2, to: end, char: "~") {
                    let inner = parseInlineSlice(chars, from: i + 2, to: closeIdx)
                    out += "<del>\(inner)</del>"
                    i = closeIdx + 2
                    continue
                }
            }

            // Strong **...** or __...__
            if (ch == "*" || ch == "_") && i + 1 < end && chars[i + 1] == ch {
                if let closeIdx = findDoubleDelimiter(chars, from: i + 2, to: end, char: ch) {
                    let inner = parseInlineSlice(chars, from: i + 2, to: closeIdx)
                    out += "<strong>\(inner)</strong>"
                    i = closeIdx + 2
                    continue
                }
            }

            // Emphasis *...* or _..._
            if ch == "*" || ch == "_" {
                let prevIsWord = i > start && chars[i - 1].isLetterOrNumber
                if !prevIsWord, let closeIdx = findSingleDelimiter(chars, from: i + 1, to: end, char: ch) {
                    let inner = parseInlineSlice(chars, from: i + 1, to: closeIdx)
                    out += "<em>\(inner)</em>"
                    i = closeIdx + 1
                    continue
                }
            }

            out += escapeHTML(String(ch))
            i += 1
        }

        return out
    }

    private struct ParsedLink {
        let labelStart: Int
        let labelEnd: Int
        let url: String
        let title: String
        let nextIndex: Int
    }

    private static func parseBracketLink(_ chars: [Character], openBracket: Int, to end: Int) -> ParsedLink? {
        var depth = 0
        var closeBracket: Int?
        var i = openBracket
        while i < end {
            if chars[i] == "\\" && i + 1 < end {
                i += 2
                continue
            }
            if chars[i] == "[" {
                depth += 1
            } else if chars[i] == "]" {
                depth -= 1
                if depth == 0 {
                    closeBracket = i
                    break
                }
            }
            i += 1
        }
        guard let closeIdx = closeBracket, closeIdx + 1 < end, chars[closeIdx + 1] == "(" else {
            return nil
        }

        var cursor = closeIdx + 2
        while cursor < end && chars[cursor].isWhitespace {
            cursor += 1
        }
        guard cursor < end else { return nil }

        // Parse destination URL (supports <url> or bare url with balanced parentheses)
        var url = ""
        if chars[cursor] == "<" {
            cursor += 1
            let startURL = cursor
            while cursor < end && chars[cursor] != ">" && chars[cursor] != "\n" {
                cursor += 1
            }
            guard cursor < end && chars[cursor] == ">" else { return nil }
            url = String(chars[startURL..<cursor])
            cursor += 1
        } else {
            var parenDepth = 0
            while cursor < end {
                let c = chars[cursor]
                if c == "\\" && cursor + 1 < end && isAsciiPunctuation(chars[cursor + 1]) {
                    url.append(chars[cursor + 1])
                    cursor += 2
                    continue
                }
                if c == "(" {
                    parenDepth += 1
                    url.append(c)
                    cursor += 1
                } else if c == ")" {
                    if parenDepth == 0 {
                        break
                    }
                    parenDepth -= 1
                    url.append(c)
                    cursor += 1
                } else if c.isWhitespace {
                    break
                } else {
                    url.append(c)
                    cursor += 1
                }
            }
        }

        while cursor < end && chars[cursor].isWhitespace {
            cursor += 1
        }

        // Optional title "..." or '...'
        var title = ""
        if cursor < end && (chars[cursor] == "\"" || chars[cursor] == "'") {
            let quote = chars[cursor]
            cursor += 1
            while cursor < end {
                let c = chars[cursor]
                if c == "\\" && cursor + 1 < end && isAsciiPunctuation(chars[cursor + 1]) {
                    title.append(chars[cursor + 1])
                    cursor += 2
                    continue
                }
                if c == quote {
                    cursor += 1
                    break
                }
                title.append(c)
                cursor += 1
            }
            while cursor < end && chars[cursor].isWhitespace {
                cursor += 1
            }
        }

        guard cursor < end && chars[cursor] == ")" else {
            return nil
        }

        return ParsedLink(
            labelStart: openBracket + 1,
            labelEnd: closeIdx,
            url: url,
            title: title,
            nextIndex: cursor + 1
        )
    }

    private static func findClosingTicks(_ chars: [Character], from start: Int, to end: Int, count: Int) -> Int? {
        var i = start
        while i < end {
            if chars[i] == "`" {
                var run = 0
                while i + run < end && chars[i + run] == "`" {
                    run += 1
                }
                if run == count {
                    return i
                }
                i += run
            } else {
                i += 1
            }
        }
        return nil
    }

    private static func findDoubleDelimiter(_ chars: [Character], from start: Int, to end: Int, char: Character) -> Int? {
        var i = start
        if i >= end || chars[i].isWhitespace {
            return nil
        }
        while i + 1 < end {
            if chars[i] == "\\" && i + 1 < end {
                i += 2
                continue
            }
            if chars[i] == char && chars[i + 1] == char && !chars[i - 1].isWhitespace {
                return i
            }
            i += 1
        }
        return nil
    }

    private static func findSingleDelimiter(_ chars: [Character], from start: Int, to end: Int, char: Character) -> Int? {
        var i = start
        if i >= end || chars[i].isWhitespace {
            return nil
        }
        while i < end {
            if chars[i] == "\\" && i + 1 < end {
                i += 2
                continue
            }
            if chars[i] == char {
                let prev = chars[i - 1]
                let nextIsSame = (i + 1 < end && chars[i + 1] == char)
                if !prev.isWhitespace && !nextIsSame {
                    return i
                }
            }
            i += 1
        }
        return nil
    }

    private static func stripInlineMarkup(_ raw: String) -> String {
        var out = ""
        for ch in raw {
            if ch == "*" || ch == "_" || ch == "`" || ch == "~" {
                continue
            }
            out.append(ch)
        }
        return out
    }

    private static func isAsciiPunctuation(_ ch: Character) -> Bool {
        guard let scalar = ch.unicodeScalars.first, ch.unicodeScalars.count == 1 else {
            return false
        }
        let v = scalar.value
        return (0x21...0x2F).contains(v)
            || (0x3A...0x40).contains(v)
            || (0x5B...0x60).contains(v)
            || (0x7B...0x7E).contains(v)
    }

    // MARK: - Document wrapper

    private static func wrapPage(body: String, dark: Bool) -> String {
        let scheme = dark ? "dark" : "light"
        let palette = dark
            ? """
            --fg: rgba(235, 235, 240, 0.84);
            --heading: rgba(242, 242, 247, 0.90);
            --muted: rgba(235, 235, 245, 0.56);
            --code-bg: rgba(255, 255, 255, 0.075);
            --border: rgba(255, 255, 255, 0.15);
            --link: #64b5ff;
            """
            : """
            --fg: rgba(29, 29, 31, 0.86);
            --heading: rgba(29, 29, 31, 0.92);
            --muted: rgba(29, 29, 31, 0.56);
            --code-bg: rgba(0, 0, 0, 0.05);
            --border: rgba(0, 0, 0, 0.13);
            --link: #0066cc;
            """
        return """
        <!doctype html>
        <html lang="en" data-theme="\(scheme)">
        <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        <meta http-equiv="Content-Security-Policy" content="\(contentSecurityPolicy)">
        <title>Markdown preview</title>
        <style>
        :root {
            color-scheme: \(scheme);
            \(palette)
            font: 14.5px/1.65 -apple-system, BlinkMacSystemFont, "SF Pro Text", system-ui, sans-serif;
            -webkit-font-smoothing: antialiased;
            text-rendering: optimizeLegibility;
        }
        * { box-sizing: border-box; }
        html, body { background: transparent; color: var(--fg); }
        body { max-width: 52rem; margin: 0 auto; padding: 1.4rem; overflow-wrap: anywhere; }
        h1, h2, h3, h4, h5, h6 { color: var(--heading); font-weight: 600; letter-spacing: -0.015em; line-height: 1.28; margin: 1.35em 0 .5em; }
        h1:first-child, h2:first-child, p:first-child { margin-top: 0; }
        p, ul, ol, blockquote, pre, table { margin: 0 0 1em; }
        ul, ol { padding-inline-start: 1.7em; }
        blockquote { margin-inline: 0; padding-inline: 1em; border-inline-start: 3px solid var(--border); color: var(--muted); }
        code, pre { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; background: var(--code-bg); border-radius: .35rem; }
        code { padding: .1em .3em; font-size: .92em; }
        pre { padding: .85rem; overflow-x: auto; overflow-wrap: normal; }
        pre code { padding: 0; background: none; white-space: pre; font-size: .88em; }
        table { width: 100%; border-collapse: collapse; display: block; overflow-x: auto; }
        th, td { padding: .42rem .65rem; border: 1px solid var(--border); text-align: start; }
        th { color: var(--heading); font-weight: 600; }
        hr { border: 0; border-top: 1px solid var(--border); margin: 1.5em 0; }
        a { color: var(--link); }
        input[type="checkbox"] { margin-inline: 0 .45em; }
        </style>
        </head>
        <body>\(body)</body>
        </html>
        """
    }
}

private extension Character {
    var isLetterOrNumber: Bool {
        self.isLetter || self.isNumber
    }
}
