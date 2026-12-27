import Foundation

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
            o += b.runs.map { r in
                let style = [r.bold ? "Bold" : "", r.underline ? "Underline" : "", r.strike ? "Strikeout" : ""].filter { !$0.isEmpty }.joined(separator: "+")
                return style.isEmpty || !b.kind.takesEmphasis ? text(r.text) : "<Text Style=\"\(style)\">" + xmlEscape(r.text) + "</Text>"
            }.joined() + "</Paragraph>\n"
        }
        o += "  </Content>\n  <TitlePage><Content>\n"
        let t = s.titlePage
        for l in [t.title, t.format, t.writers.isEmpty ? "" : t.credit, t.writersLine, t.basedOn, t.draft, t.date, t.contact] where !l.isEmpty {
            o += "    <Paragraph Alignment=\"Center\">" + text(l) + "</Paragraph>\n"
        }
        return Data((o + "  </Content></TitlePage>\n</FinalDraft>\n").utf8)
    }

    public static func read(_ data: Data) throws -> Script {
        let h = Handler()
        guard h.read(data), h.sawRoot else { throw ImportError.unreadable }
        var s = Script(blocks: h.blocks)
        WordImport.readTitlePage(h.title.filter { !$0.isEmpty }.map { WordImport.Para(text: $0, center: true) }, into: &s.titlePage)
        return s
    }

    final class Handler: XMLReader {
        var sawRoot = false, blocks: [Block] = [], title: [String] = []
        var stack: [String] = [], type = "", buf = "", summary = "", run = "", bold = false, line = false, strike = false
        override func start(_ e: String, _ a: [String: String]) {
            if e == "FinalDraft" { sawRoot = true }
            if e == "Paragraph", !stack.contains("Summary") { type = a["Type"] ?? ""; buf = ""; summary = "" }
            stack.append(e)
            if e == "Text" { let s = a["Style"] ?? ""; bold = s.contains("Bold"); line = s.contains("Underline"); strike = s.contains("Strikeout"); run = "" }
        }
        override func text(_ c: String) {
            guard stack.last == "Text" else { return }
            if stack.contains("Summary") { summary += c } else if !stack.contains("ScriptNote") { run += c }
        }
        override func end(_ e: String) {
            stack.removeLast()
            if e == "Text" { buf += Marked.wrap(run, bold: bold, underline: line, strike: strike); run = "" }
            guard e == "Paragraph", !stack.contains("Summary"), !stack.contains("ScriptNote") else { return }
            if stack.contains("TitlePage") { title.append(Marked.strip(buf).trimmingCharacters(in: .whitespacesAndNewlines)) }
            else if stack.last == "Content" || stack.last == "DualDialogue" {
                let read = Marked.read(buf), buf = read.text
                guard !buf.isEmpty else { return }
                let k = FDX.names.first { $0.value == type }?.key ?? .action
                let kind = type == "General" && !Vocabulary.isEnd(buf) ? .action : k
                blocks.append(Block(kind, buf, meta: summary.isEmpty ? nil : SceneMeta(synopsis: summary), emphasis: kind.takesEmphasis ? read.emphasis : nil))
            }
        }
    }
}

public enum ImportError: String, Error {
    case unreadable, unsupported
    /// An empty file, one with a password, pictures of pages, and text stored with the wrong letters.
    case empty, locked, scanned, garbled, oldWord, damaged

    public var arabic: String {
        switch self {
        case .locked: return "الملف محمي بكلمة مرور. احفظ نسخة منه بلا حماية ثم أعد المحاولة."
        case .scanned: return "الصفحات صور ممسوحة ضوئيًا، ولا نص فيها يمكن قراءته. استورد ملف وورد الأصلي إن وُجد."
        case .garbled: return "البرنامج الذي صنع هذا الملف خزّن حروفًا خاطئة خلف الشكل الظاهر، فلا يمكن استخراج النص بأمان. استورد ملف وورد الأصلي بدلًا منه."
        case .oldWord: return "هذا ملف بصيغة قديمة (doc أو rtf). افتحه في وورد واحفظه بصيغة docx ثم أعد المحاولة."
        case .damaged: return "جزء من الملف مفقود، فقد يكون تنزيله لم يكتمل. نزّله مرة أخرى ثم أعد المحاولة."
        case .empty: return "لم يُعثر على نص سيناريو في الملف."
        case .unreadable, .unsupported: return "الملف تالف أو بصيغة لا يعرفها ورق."
        }
    }
    public var english: String {
        switch self {
        case .locked: return "It is protected with a password. Save a copy without protection, then try again."
        case .scanned: return "Its pages are scanned pictures, with no text to read. Import the original Word file if there is one."
        case .garbled: return "The program that made this file stored the wrong letters behind the pages, so the text can’t be read safely. Import the original Word file instead."
        case .oldWord: return "This is an old kind of file (doc or rtf). Open it in Word, save it as docx, then try again."
        case .damaged: return "Part of the file is missing, perhaps because a download didn’t finish. Get it again, then try once more."
        case .empty: return "No script text was found in it."
        case .unreadable, .unsupported: return "It is damaged, or in a format Waraq doesn’t know."
        }
    }
}
