import AppKit
import SwiftUI
import WebKit

enum Links {
    static let repo = URL(string: "https://github.com/jgoodliffe/Sonance")!
    static let issues = URL(string: "https://github.com/jgoodliffe/Sonance/issues")!
    static let license = URL(string: "https://www.gnu.org/licenses/gpl-3.0.html")!
}

// MARK: - About

enum AboutPanel {
    static var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "dev"
    }

    @MainActor static func show() {
        let body = NSMutableAttributedString()
        let para = NSMutableParagraphStyle()
        para.alignment = .center
        para.paragraphSpacing = 6
        func add(_ s: String, size: CGFloat = 11, bold: Bool = false, color: NSColor = .labelColor, link: URL? = nil) {
            var attrs: [NSAttributedString.Key: Any] = [
                .font: bold ? NSFont.boldSystemFont(ofSize: size) : NSFont.systemFont(ofSize: size),
                .foregroundColor: color,
                .paragraphStyle: para,
            ]
            if let link { attrs[.link] = link }
            body.append(NSAttributedString(string: s, attributes: attrs))
        }
        add("A free, open-source audio editor.\n")
        add("Native SwiftUI on macOS, built on a portable Rust audio engine.\n\n", color: .secondaryLabelColor)
        add("github.com/jgoodliffe/Sonance", link: Links.repo)
        add("\n\nLicensed under the ", color: .secondaryLabelColor)
        add("GNU GPL v3.0 or later", color: .secondaryLabelColor, link: Links.license)
        add(".\nNo warranty; see the licence for details.\n\n", color: .secondaryLabelColor)
        add("Built with\n", bold: true)
        add("cpal · Symphonia · hound · RustFFT · serde\n", color: .secondaryLabelColor)
        NSApp.orderFrontStandardAboutPanel(options: [
            .applicationName: "Sonance",
            .applicationVersion: version,
            .version: "",
            .credits: body,
            NSApplication.AboutPanelOptionKey(rawValue: "Copyright"): "© 2026 Sonance contributors",
        ])
    }
}

// MARK: - Help window

/// Shared so menu items can ask the help window to open at a section.
@MainActor @Observable final class HelpModel {
    static let shared = HelpModel()
    var anchor: String?
    func jump(to anchor: String) { self.anchor = anchor }
}

/// The manual, rendered from MANUAL.md (bundled in the app, so the help is
/// identical to docs/MANUAL.md on GitHub), with a contents sidebar and search.
struct HelpView: View {
    @State private var help = HelpModel.shared
    @State private var query = ""
    @State private var selection: String?
    private let doc = Manual.load()

    var body: some View {
        NavigationSplitView {
            List(doc.sections, id: \.id, selection: $selection) { s in
                Text(s.title).padding(.leading, s.level == 3 ? 12 : 0)
                    .font(s.level == 2 ? .body : .callout)
                    .foregroundStyle(s.level == 2 ? .primary : .secondary)
            }
            .navigationSplitViewColumnWidth(min: 190, ideal: 220)
        } detail: {
            ManualWebView(html: doc.html, anchor: selection, query: query)
                .searchable(text: $query, placement: .toolbar, prompt: "Search the manual")
        }
        .onAppear { if let a = help.anchor { selection = a; help.anchor = nil } }
        .onChange(of: help.anchor) { _, a in if let a { selection = a; help.anchor = nil } }
    }
}

struct ManualWebView: NSViewRepresentable {
    var html: String
    var anchor: String?
    var query: String

    final class Coordinator: NSObject, WKNavigationDelegate {
        var loaded = false
        var pendingAnchor: String?
        var lastAnchor: String?
        var lastQuery = ""

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            loaded = true
            if let a = pendingAnchor { scroll(webView, to: a) }
        }

        func scroll(_ w: WKWebView, to a: String) {
            w.evaluateJavaScript("document.getElementById('\(a)')?.scrollIntoView({behavior:'smooth'})")
        }

        // Open external links in the browser, keep in-page anchors here.
        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                     decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
            if action.navigationType == .linkActivated, let url = action.request.url, url.scheme?.hasPrefix("http") == true {
                NSWorkspace.shared.open(url)
                decisionHandler(.cancel)
            } else {
                decisionHandler(.allow)
            }
        }
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> WKWebView {
        let w = WKWebView()
        w.navigationDelegate = context.coordinator
        w.setValue(false, forKey: "drawsBackground")
        w.loadHTMLString(html, baseURL: nil)
        return w
    }

    func updateNSView(_ w: WKWebView, context: Context) {
        let c = context.coordinator
        if let a = anchor, a != c.lastAnchor {
            c.lastAnchor = a
            if c.loaded { c.scroll(w, to: a) } else { c.pendingAnchor = a }
        }
        if query != c.lastQuery {
            c.lastQuery = query
            let q = query.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "'", with: "\\'")
            w.evaluateJavaScript("highlight('\(q)')")
        }
    }
}

// MARK: - Manual (Markdown → HTML)

/// A deliberately small Markdown renderer covering what the manual uses:
/// headings, paragraphs, lists, tables, block quotes, code, rules, images,
/// and inline **bold**, *italic*, `code`, [links](…) and <kbd> keys.
struct Manual {
    struct Section { var id: String; var title: String; var level: Int }
    var html: String
    var sections: [Section]

    static func load() -> Manual {
        let candidates = [
            Bundle.main.url(forResource: "MANUAL", withExtension: "md"),
            // Running from the source tree (swift run): docs/MANUAL.md
            URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../docs/MANUAL.md"),
        ]
        let md = candidates.compactMap { $0 }.lazy.compactMap { try? String(contentsOf: $0, encoding: .utf8) }.first
            ?? "# Sonance Manual\n\nThe manual could not be found. Read it online at https://github.com/jgoodliffe/Sonance/blob/main/docs/MANUAL.md"
        return render(md)
    }

    static func slug(_ s: String) -> String {
        let lowered = s.lowercased().map { $0.isLetter || $0.isNumber ? String($0) : ($0 == " " || $0 == "-" ? "-" : "") }.joined()
        return lowered.split(separator: "-").joined(separator: "-")
    }

    static func esc(_ s: String) -> String {
        s.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;").replacingOccurrences(of: ">", with: "&gt;")
    }

    static func inline(_ raw: String) -> String {
        // Protect code spans first.
        var codes: [String] = []
        var s = raw.replacing(#/`([^`]+)`/#) { m in
            codes.append("<code>\(esc(String(m.1)))</code>")
            return "\u{1}\(codes.count - 1)\u{1}"
        }
        // Keep <kbd> tags, escape everything else.
        s = esc(s).replacingOccurrences(of: "&lt;kbd&gt;", with: "<kbd>").replacingOccurrences(of: "&lt;/kbd&gt;", with: "</kbd>")
        s = s.replacing(#/!\[[^\]]*\]\([^)]+\)/#) { _ in "" } // images are omitted in-app
        s = s.replacing(#/\[([^\]]+)\]\(([^)]+)\)/#) { m in
            let href = String(m.2)
            let target = href.hasPrefix("#") ? href : (href.hasPrefix("http") ? href : "https://github.com/jgoodliffe/Sonance/blob/main/docs/\(href)")
            return "<a href=\"\(target)\">\(m.1)</a>"
        }
        s = s.replacing(#/\*\*([^*]+)\*\*/#) { m in "<strong>\(m.1)</strong>" }
        s = s.replacing(#/(^|[^\w*])\*([^*\s][^*]*)\*(?!\w)/#) { m in "\(m.1)<em>\(m.2)</em>" }
        s = s.replacing(#/\u{1}(\d+)\u{1}/#) { m in codes[Int(m.1)!] }
        return s
    }

    static func render(_ md: String) -> Manual {
        var out = ""
        var sections: [Section] = []
        let lines = md.components(separatedBy: "\n")
        var i = 0
        var para: [String] = []
        func flushPara() {
            if !para.isEmpty { out += "<p>\(inline(para.joined(separator: " ")))</p>\n"; para = [] }
        }
        while i < lines.count {
            let line = lines[i]
            let t = line.trimmingCharacters(in: .whitespaces)
            if t.isEmpty { flushPara(); i += 1; continue }
            if t.hasPrefix("```") {
                flushPara()
                var code: [String] = []
                i += 1
                while i < lines.count, !lines[i].trimmingCharacters(in: .whitespaces).hasPrefix("```") { code.append(lines[i]); i += 1 }
                out += "<pre><code>\(esc(code.joined(separator: "\n")))</code></pre>\n"
                i += 1
                continue
            }
            if let m = t.firstMatch(of: #/^(#{1,4})\s+(.*)$/#) {
                flushPara()
                let level = m.1.count, title = String(m.2)
                let id = slug(title)
                if level == 2 || level == 3 { sections.append(Section(id: id, title: title, level: level)) }
                out += "<h\(level) id=\"\(id)\">\(inline(title))</h\(level)>\n"
                i += 1
                continue
            }
            if t == "---" || t == "***" { flushPara(); out += "<hr>\n"; i += 1; continue }
            if t.hasPrefix("<!--") { // skip HTML comments
                while i < lines.count, !lines[i].contains("-->") { i += 1 }
                i += 1
                continue
            }
            if t.hasPrefix(">") {
                flushPara()
                var q: [String] = []
                while i < lines.count, lines[i].trimmingCharacters(in: .whitespaces).hasPrefix(">") {
                    q.append(String(lines[i].trimmingCharacters(in: .whitespaces).dropFirst()).trimmingCharacters(in: .whitespaces))
                    i += 1
                }
                out += "<blockquote>\(inline(q.joined(separator: " ")))</blockquote>\n"
                continue
            }
            if t.hasPrefix("|") {
                flushPara()
                var rows: [[String]] = []
                while i < lines.count, lines[i].trimmingCharacters(in: .whitespaces).hasPrefix("|") {
                    let r = lines[i].trimmingCharacters(in: .whitespaces)
                    let cells = r.dropFirst().dropLast().components(separatedBy: "|").map { $0.trimmingCharacters(in: .whitespaces) }
                    if !cells.allSatisfy({ $0.allSatisfy { "-: ".contains($0) } }) { rows.append(cells) }
                    i += 1
                }
                out += "<table>"
                for (ri, r) in rows.enumerated() {
                    let tag = ri == 0 ? "th" : "td"
                    out += "<tr>" + r.map { "<\(tag)>\(inline($0))</\(tag)>" }.joined() + "</tr>"
                }
                out += "</table>\n"
                continue
            }
            if t.firstMatch(of: #/^([-*]|\d+\.)\s+/#) != nil {
                flushPara()
                let ordered = t.first!.isNumber
                out += ordered ? "<ol>" : "<ul>"
                while i < lines.count {
                    let l = lines[i].trimmingCharacters(in: .whitespaces)
                    guard let m = l.firstMatch(of: #/^([-*]|\d+\.)\s+(.*)$/#) else {
                        // continuation line of the previous item
                        if !l.isEmpty, lines[i].hasPrefix("  ") { out = String(out.dropLast(5)) + " " + inline(l) + "</li>"; i += 1; continue }
                        break
                    }
                    out += "<li>\(inline(String(m.2)))</li>"
                    i += 1
                }
                out += ordered ? "</ol>\n" : "</ul>\n"
                continue
            }
            para.append(t)
            i += 1
        }
        flushPara()
        return Manual(html: page(out), sections: sections)
    }

    static func page(_ body: String) -> String {
        """
        <!DOCTYPE html><html><head><meta charset="utf-8"><style>
        :root { color-scheme: light dark; }
        body { font: 14px/1.55 -apple-system, system-ui; margin: 28px 40px 80px; max-width: 760px; color: CanvasText; }
        h1 { font-size: 28px; margin: 0 0 4px; } h2 { font-size: 21px; margin-top: 34px; padding-top: 6px; border-top: 1px solid rgba(128,128,128,.25); }
        h3 { font-size: 16px; margin-top: 22px; } h4 { font-size: 14px; }
        code { font: 12px ui-monospace, Menlo; background: rgba(128,128,128,.14); padding: 1px 4px; border-radius: 4px; }
        pre { background: rgba(128,128,128,.12); padding: 10px 12px; border-radius: 8px; overflow-x: auto; }
        pre code { background: none; padding: 0; }
        kbd { font: 12px -apple-system; border: 1px solid rgba(128,128,128,.5); border-bottom-width: 2px; border-radius: 4px; padding: 0 5px; white-space: nowrap; }
        table { border-collapse: collapse; margin: 10px 0; width: 100%; }
        th, td { text-align: left; padding: 5px 10px; border-bottom: 1px solid rgba(128,128,128,.22); vertical-align: top; }
        th { font-weight: 600; }
        blockquote { margin: 12px 0; padding: 8px 14px; border-left: 3px solid #5b5ce2; background: rgba(91,92,226,.08); border-radius: 0 6px 6px 0; }
        a { color: #5b5ce2; } mark { background: #ffe066; color: black; border-radius: 2px; }
        </style>
        <script>
        function highlight(q) {
          document.querySelectorAll('mark').forEach(m => m.replaceWith(document.createTextNode(m.textContent)));
          document.body.normalize();
          if (!q) return;
          const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
          const hits = []; let n;
          const lq = q.toLowerCase();
          while ((n = walker.nextNode())) if (n.nodeValue.toLowerCase().includes(lq)) hits.push(n);
          let first = null;
          for (const node of hits) {
            const parts = node.nodeValue.split(new RegExp('(' + q.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&') + ')', 'gi'));
            const frag = document.createDocumentFragment();
            for (const p of parts) {
              if (p.toLowerCase() === lq) { const m = document.createElement('mark'); m.textContent = p; frag.appendChild(m); first = first || m; }
              else frag.appendChild(document.createTextNode(p));
            }
            node.replaceWith(frag);
          }
          if (first) first.scrollIntoView({block: 'center'});
        }
        </script></head><body>
        \(body)
        </body></html>
        """
    }
}
