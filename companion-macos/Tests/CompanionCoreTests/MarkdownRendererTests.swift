import Testing
@testable import CompanionCore

@Suite
struct MarkdownRendererTests {
    @Test
    func emitsFullDocumentThemeAndCSP() {
        let output = MarkdownRenderer.render("# Title", dark: true)
        #expect(output.hasPrefix("<!doctype html>"))
        #expect(output.contains("data-theme=\"dark\""))
        #expect(output.contains("<h1>Title</h1>"))
        #expect(output.contains("default-src 'none'"))
        #expect(output.contains("img-src 'none'"))
    }

    @Test
    func rawHTMLIsVisibleTextNotMarkup() {
        let output = MarkdownRenderer.render("<script>alert('x')</script> <b onclick=x>bold</b>", dark: false)
        #expect(!output.contains("<script>"))
        #expect(!output.contains("<b onclick"))
        #expect(output.contains("&lt;script&gt;alert('x')&lt;/script&gt;"))
        #expect(output.contains("&lt;b onclick=x&gt;bold&lt;/b&gt;"))
    }

    @Test
    func onlyWebAndFragmentLinksSurvive() {
        let source = """
        [web](https://example.com/?a=1&b=q) [anchor](#part)
        [js](javascript:alert(1)) [data](data:text/html,x) [file](file:///etc/passwd)
        """
        let output = MarkdownRenderer.render(source, dark: false)
        #expect(output.contains("href=\"https://example.com/?a=1&amp;b=q\""))
        #expect(output.contains("target=\"_blank\" rel=\"noopener noreferrer\""))
        #expect(output.contains("href=\"#part\""))
        #expect(!output.contains("href=\"javascript:"))
        #expect(!output.contains("href=\"data:"))
        #expect(!output.contains("href=\"file:"))
        #expect(output.contains("js"))
        #expect(output.contains("data"))
        #expect(output.contains("file"))
    }

    @Test
    func imagesAreInertAltTextPlaceholders() {
        let output = MarkdownRenderer.render("![remote *kitten*](https://example.com/cat.png)", dark: false)
        #expect(output.contains("[image: remote kitten]"))
        #expect(!output.contains("example.com/cat.png"))
        #expect(!output.contains("<img"))
    }

    @Test
    func tablesTasksCodeQuotesAndNestedListsRender() {
        let source = """
        > quoted `code`

        - [x] done
          1. child & escaped

        | A | B |
        |---|---|
        | 1 | 2 |
        """
        let output = MarkdownRenderer.render(source, dark: false)
        #expect(output.contains("<blockquote>"))
        #expect(output.contains("<code>code</code>"))
        #expect(output.contains("type=\"checkbox\""))
        #expect(output.contains("checked=\"\""))
        #expect(output.contains("disabled=\"\""))
        #expect(output.contains("<ol>"))
        #expect(output.contains("child &amp; escaped"))
        #expect(output.contains("<table>"))
        #expect(output.contains("<th>A</th>"))
    }

    @Test
    func attributeEscapingAndInlineFormatting() {
        let output = MarkdownRenderer.render(
            "[x](<https://example.com/%22%27%3C%3E> \"title &'<>\\\"\") **bold** *italic* ~~gone~~",
            dark: false
        )
        #expect(!output.contains("<script"))
        #expect(!output.contains("onclick="))
        #expect(output.contains("href=\"https://example.com/%22%27%3C%3E\""))
        #expect(MarkdownRenderer.escapeAttribute("a&b'\"<>") == "a&amp;b&#39;&quot;&lt;&gt;")
        #expect(output.contains("<strong>bold</strong>"))
        #expect(output.contains("<em>italic</em>"))
        #expect(output.contains("<del>gone</del>"))
    }

    @Test
    func fencedCodeBlockEscapesHTML() {
        let source = """
        ```swift
        let x = "<tag>"
        ```
        """
        let output = MarkdownRenderer.render(source, dark: false)
        #expect(output.contains("<pre><code class=\"language-swift\">let x = \"&lt;tag&gt;\"\n</code></pre>"))
    }
}
