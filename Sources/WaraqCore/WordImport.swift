import Foundation
#if canImport(FoundationXML)
import FoundationXML
#endif

/// Turns a Word script into standard elements, from geometry first and wording second.
public enum WordImport {
    public struct Para: Equatable {
        public var text = "", center = false, end = false, bold = false
        /// Indent from the right (start) edge, in points.
        public var indent = 0.0
        public var size = 0.0
        public var font = ""
        public var pageBreakAfter = false
    }

    public static func read(_ data: Data) throws -> Script {
        guard let files = try? Zip.read(data), let doc = files["word/document.xml"] else { throw ImportError.unreadable }
        let styles = Handler(); if let s = files["word/styles.xml"] { let p = XMLParser(data: s); p.delegate = styles; _ = p.parse() }
        let h = Handler(); h.styles = styles.styles
        let p = XMLParser(data: doc); p.delegate = h
        guard p.parse() else { throw ImportError.unreadable }
        return classify(h.paras)
    }

    /// Plain text pasted from anywhere. Fountain/Hekaya marks win if present; otherwise wording decides.
    public static func readPlainText(_ t: String) -> Script {
        let marked = t.components(separatedBy: "\n").contains { l in
            let x = l.trimmingCharacters(in: .whitespaces); return x.hasPrefix("@") || x.hasPrefix(">") || (x.hasPrefix(".") && !x.hasPrefix(".."))
        } || Fountain.titleKeys.keys.contains { ArabicText.key(t).hasPrefix($0 + ":") }
        if marked || !ArabicText.hasArabic(t) { return Fountain.parse(t) }
        let lines = t.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: CharacterSet(charactersIn: "\n\r\u{2029}"))
        return classify(lines.map { Para(text: $0) })
    }

    static func classify(_ input: [Para]) -> Script {
        var s = Script()
        var paras: [Para] = input.map { var p = $0; p.text = clean(p.text); return p }

        // Title page: everything before the first heading, if it ends in a page break or looks like one.
        let first = paras.firstIndex { SceneHeading.parse($0.text).map { !$0.location.isEmpty } ?? false || Vocabulary.isTransition($0.text) } ?? paras.count
        if first < paras.count, first > 0 {
            let br = paras[..<first].lastIndex { $0.pageBreakAfter }
            let looks = paras[..<first].contains { creditWord($0.text) != nil || ($0.size >= 20 && !$0.text.isEmpty) }
            if br != nil || looks {
                let cut = br.map { $0 + 1 } ?? first
                readTitlePage(paras[..<cut].filter { !$0.text.isEmpty }, into: &s.titlePage)
                paras.removeSubrange(..<cut)
            }
        }

        // «أحمد: كلام» scripts: a short label counts as a name once it is used twice.
        var labels: [String: Int] = [:]
        for p in paras { if let (n, _) = inlineCue(p.text) { labels[ArabicText.key(n), default: 0] += 1 } }
        let known = Set(labels.filter { $0.value >= 2 }.keys)

        func nextText(_ i: Int) -> Para? { paras[(i + 1)...].first { !$0.text.isEmpty } }
        var inSpeech = false
        for (i, p) in paras.enumerated() {
            let t = p.text
            if t.isEmpty { if i > 0, s.blocks.last?.kind == .dialogue { inSpeech = false }; continue }
            let last = s.blocks.last?.kind
            func push(_ k: ElementKind, _ x: String) { s.blocks.append(Block(k, x)); inSpeech = k.isSpeech }

            if t.count < 120, !t.contains("\n"), let h = SceneHeading.parse(t), !h.location.isEmpty, p.indent < 36 {
                push(.scene, h.time.isEmpty ? t : h.standard); continue
            }
            if Vocabulary.isTransition(t) { push(.transition, t.trimmingCharacters(in: CharacterSet(charactersIn: " -–—"))); continue }
            if Vocabulary.isEnd(t) { push(.centered, t); continue }
            if inSpeech, t.hasPrefix("("), t.hasSuffix(")"), !t.contains("\n"), t.count < 80 { push(.parenthetical, t); continue }
            if Vocabulary.isShot(t), p.indent < 36 { push(.shot, t); continue }
            if let (n, rest) = inlineCue(t), known.contains(ArabicText.key(n)) {
                push(.character, Cue(n).text)
                if !rest.isEmpty { push(.dialogue, rest) }
                continue
            }
            if inSpeech, last == .character || last == .parenthetical { push(.dialogue, t); continue }
            let short = t.count <= 45 && !t.contains("\n") && !(t.last.map { ".!؟?،…".contains($0) } ?? false)
            let follows = nextText(i)
            let nextIsSpeech = follows.map { SceneHeading.parse($0.text) == nil && ($0.indent >= 20 || $0.center || p.center || $0.text.hasPrefix("(")) } ?? false
            if short, nextIsSpeech, p.indent >= 130 || (p.center && ArabicText.words(t) <= 6) || (p.bold && p.indent >= 60) { push(.character, Cue(t).text); continue }
            if p.indent >= 36, p.indent < 200, last == .dialogue || last == .parenthetical || last == .character { push(.dialogue, t); continue }
            if p.center { push(.centered, t); continue }
            push(.action, t)
        }
        return s
    }

    static func clean(_ s: String) -> String {
        s.components(separatedBy: "\n").map {
            $0.replacingOccurrences(of: #"[\t\x{00A0} ]+"#, with: " ", options: .regularExpression)
                .trimmingCharacters(in: CharacterSet(charactersIn: " \u{200E}\u{200F}\u{202A}\u{202B}\u{202C}"))
        }.joined(separator: "\n").trimmingCharacters(in: .newlines)
    }

    static func inlineCue(_ t: String) -> (String, String)? {
        guard let c = t.firstIndex(of: ":") else { return nil }
        let n = String(t[..<c]).trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty, n.count <= 30, ArabicText.words(Cue(n).name) <= 3, !n.contains("."), !n.contains("،") else { return nil }
        return (n, String(t[t.index(after: c)...]).trimmingCharacters(in: .whitespacesAndNewlines))
    }

    static func creditWord(_ s: String) -> String? {
        let k = ArabicText.key(s).trimmingCharacters(in: CharacterSet(charactersIn: " :"))
        return ["تاليف", "كتابه", "سيناريو", "سيناريو وحوار", "قصه وسيناريو وحوار", "تاليف وسيناريو وحوار", "قصه وسيناريو", "written by", "by"].contains(k) ? s.trimmingCharacters(in: CharacterSet(charactersIn: " :")) : nil
    }

    static func readTitlePage(_ ps: [Para], into t: inout TitlePage) {
        guard !ps.isEmpty else { return }
        let big = ps.map(\.size).max() ?? 0
        var titleAt = ps.firstIndex { $0.size == big } ?? 0
        if big == 0 { titleAt = 0 }
        t.title = ps[titleAt].text
        var writerNext = false
        for (i, p) in ps.enumerated() where i != titleAt {
            let x = p.text, k = ArabicText.key(x)
            if let c = creditWord(x) { t.credit = c; writerNext = true; continue }
            if writerNext {
                t.writersAreTeam = x.contains("&")
                t.writers = x.components(separatedBy: CharacterSet(charactersIn: "&،,\n")).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                writerNext = false; continue
            }
            if let c = x.firstIndex(of: ":"), let w = creditWord(String(x[..<c])) {
                t.credit = w; t.writers = [String(x[x.index(after: c)...]).trimmingCharacters(in: .whitespaces)]; continue
            }
            if k.hasPrefix("عن ") || k.hasPrefix("مقتبس") || k.hasPrefix("ماخوذ") { t.basedOn = x }
            else if k.contains("مسود") || k.contains("draft") { t.draft = x }
            else if k.hasPrefix("سيناريو") || k.hasPrefix("مسلسل") || k.hasPrefix("فيلم") { t.format = x }
            else if x.range(of: "[0-9٠-٩]{4}", options: .regularExpression) != nil, !x.contains("@"), x.count < 40, t.date.isEmpty,
                    x.range(of: #"[0-9٠-٩]{7,}"#, options: .regularExpression) == nil { t.date = x }
            else { t.contact += (t.contact.isEmpty ? "" : "\n") + x }
        }
    }

    final class Handler: NSObject, XMLParserDelegate {
        var paras: [Para] = [], styles: [String: Para] = [:]
        private var cur: Para?, inRun = false, inText = false, inPPr = false, depthMark = 0, skip = 0
        private var styleID: String?, chars = 0, boldChars = 0, runBold = false, bidi = false, jc = "", runText = ""

        private func on(_ a: [String: String]) -> Bool { !["0", "false", "off"].contains(a["w:val"] ?? "1") }
        func parser(_ parser: XMLParser, didStartElement e: String, namespaceURI: String?, qualifiedName: String?, attributes a: [String: String]) {
            // Alternate content repeats the same text for old readers, and deleted text is not part of the script.
            if e == "mc:Fallback" || e == "w:del" || e == "w:txbxContent" { skip += 1 }
            guard skip == 0 else { return }
            switch e {
            case "w:style": styleID = a["w:styleId"]; cur = Para(); bidi = true; jc = ""
            case "w:p": cur = Para(); chars = 0; boldChars = 0; bidi = false; jc = ""
            case "w:pPr": inPPr = true
            case "w:pStyle":
                if let s = styles[a["w:val"] ?? ""] { cur = s }
            case "w:bidi": bidi = on(a)
            case "w:jc": jc = a["w:val"] ?? ""
            case "w:ind":
                let start = a["w:start"] ?? a["w:left"], first = Double(a["w:firstLine"] ?? "0") ?? 0
                if let v = start.flatMap(Double.init) { cur?.indent = (v + first) / 20 } else if first > 0 { cur?.indent = first / 20 }
            case "w:sectPr": if inPPr { cur?.pageBreakAfter = true }
            case "w:r": inRun = true; runBold = cur?.bold ?? false; runText = ""
            case "w:b", "w:bCs":
                if inRun { runBold = on(a) } else if styleID != nil { cur?.bold = on(a) }
            case "w:sz", "w:szCs": if inRun || styleID != nil, let v = Double(a["w:val"] ?? "") { let old = inRun ? cur?.size ?? 0 : 0; cur?.size = max(old, v / 2) }
            case "w:rFonts": if inRun, let f = a["w:cs"] { cur?.font = f }
            case "w:t": inText = true
            case "w:tab": if inRun { runText += " " }
            case "w:br": if inRun { if a["w:type"] == "page" { cur?.pageBreakAfter = true } else { runText += "\n" } }
            case "w:cr": if inRun { runText += "\n" }
            default: break
            }
        }
        func parser(_ parser: XMLParser, foundCharacters c: String) { if inText, skip == 0 { runText += c } }
        func parser(_ parser: XMLParser, didEndElement e: String, namespaceURI: String?, qualifiedName: String?) {
            if e == "mc:Fallback" || e == "w:del" || e == "w:txbxContent" { skip -= 1; return }
            guard skip == 0 else { return }
            switch e {
            case "w:t": inText = false
            case "w:pPr": inPPr = false
            case "w:r":
                inRun = false; cur?.text += runText; chars += runText.count; if runBold { boldChars += runText.count }
            case "w:style":
                finishAlign(); if let id = styleID { styles[id] = cur }; styleID = nil; cur = nil
            case "w:p":
                guard styleID == nil, var p = cur else { return }
                finishAlign(); p.center = cur!.center; p.end = cur!.end
                p.bold = chars > 0 && boldChars * 2 > chars
                paras.append(p); cur = nil
            default: break
            }
        }
        private func finishAlign() {
            guard !jc.isEmpty else { return }
            // In a right-to-left paragraph Word's "right" means the end of the line, which is on the left.
            cur?.center = jc == "center"; cur?.end = bidi && (jc == "right" || jc == "end")
        }
    }
}
