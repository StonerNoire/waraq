import Foundation
#if canImport(FoundationXML)
import FoundationXML
#endif

/// Final Draft XML.
public enum FDX {
    static let names: [ElementKind: String] = [
        .scene: "Scene Heading", .action: "Action", .character: "Character", .parenthetical: "Parenthetical",
        .dialogue: "Dialogue", .transition: "Transition", .shot: "Shot", .centered: "General",
    ]

    public static func write(_ s: Script) -> Data {
        func text(_ t: String) -> String { "<Text>" + xmlEscape(t) + "</Text>" }
        var o = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n  <Content>\n"
        for b in s.blocks {
            // Final Draft has no RTL paragraph flag; right alignment is what its Arabic users set by hand.
            let align = b.kind == .centered ? "Center" : Standard.alignment(of: b) == .end ? "Left" : "Right"
            o += "    <Paragraph Alignment=\"\(align)\" Type=\"\(names[b.kind]!)\">"
            if b.kind == .scene, let m = b.meta, !m.synopsis.isEmpty { o += "<SceneProperties><Summary><Paragraph>" + text(m.synopsis) + "</Paragraph></Summary></SceneProperties>" }
            o += text(b.text) + "</Paragraph>\n"
        }
        o += "  </Content>\n  <TitlePage><Content>\n"
        let t = s.titlePage
        for l in [t.title, t.format, t.writers.isEmpty ? "" : t.credit, t.writersLine, t.basedOn, t.draft, t.date, t.contact] where !l.isEmpty {
            o += "    <Paragraph Alignment=\"Center\">" + text(l) + "</Paragraph>\n"
        }
        return Data((o + "  </Content></TitlePage>\n</FinalDraft>\n").utf8)
    }

    public static func read(_ data: Data) throws -> Script {
        let h = Handler(), p = XMLParser(data: data); p.delegate = h
        guard p.parse(), h.sawRoot else { throw ImportError.unreadable }
        var s = Script(blocks: h.blocks)
        WordImport.readTitlePage(h.title.filter { !$0.isEmpty }.map { WordImport.Para(text: $0, center: true) }, into: &s.titlePage)
        return s
    }

    final class Handler: NSObject, XMLParserDelegate {
        var sawRoot = false, blocks: [Block] = [], title: [String] = []
        var stack: [String] = [], type = "", buf = "", summary = ""
        func parser(_ parser: XMLParser, didStartElement e: String, namespaceURI: String?, qualifiedName: String?, attributes a: [String: String]) {
            if e == "FinalDraft" { sawRoot = true }
            if e == "Paragraph", !stack.contains("Summary") { type = a["Type"] ?? ""; buf = ""; summary = "" }
            stack.append(e)
        }
        func parser(_ parser: XMLParser, foundCharacters c: String) {
            guard stack.last == "Text" else { return }
            if stack.contains("Summary") { summary += c } else if !stack.contains("ScriptNote") { buf += c }
        }
        func parser(_ parser: XMLParser, didEndElement e: String, namespaceURI: String?, qualifiedName: String?) {
            stack.removeLast()
            guard e == "Paragraph", !stack.contains("Summary"), !stack.contains("ScriptNote") else { return }
            if stack.contains("TitlePage") { title.append(buf.trimmingCharacters(in: .whitespacesAndNewlines)) }
            else if stack.last == "Content" || stack.last == "DualDialogue" {
                guard !buf.isEmpty else { return }
                let k = FDX.names.first { $0.value == type }?.key ?? .action
                let kind = type == "General" && !Vocabulary.isEnd(buf) ? .action : k
                blocks.append(Block(kind, buf, meta: summary.isEmpty ? nil : SceneMeta(synopsis: summary)))
            }
        }
    }
}

public enum ImportError: Error { case unreadable, unsupported }
