import Foundation

/// Turns a Word script into standard elements, from geometry first and wording second.
public enum WordImport {
    public struct Para: Equatable {
        public var text = "", center = false, end = false, bold = false
        /// Indent from the right (start) edge, in points.
        public var indent = 0.0
        public var size = 0.0
        public var font = ""
        public var pageBreakAfter = false
        /// The same text with its bold and underlined runs marked.
        var marked = ""
        /// For a PDF, which words are bold.
        var strong: [Bool] = []
        /// The element, when the file came from Waraq and says so itself.
        var kind: ElementKind?
    }

    public static func read(_ data: Data) throws -> Script {
        if data.starts(with: [0xD0, 0xCF, 0x11, 0xE0]) { throw ImportError.oldWord }
        guard let files = try? Zip.read(data), let main = files["word/document.xml"] ?? files.first(where: { $0.key.hasPrefix("word/document") && $0.key.hasSuffix(".xml") })?.value else { throw ImportError.unreadable }
        // Word writes «w:p», but any prefix is allowed and a few programs use their own.
        let word = [(part: "wordprocessingml", prefix: "w")]
        let styles = Handler(); if let s = files["word/styles.xml"] { _ = styles.read(s, known: word) }
        let h = Handler(); h.styles = styles.resolved()
        guard h.read(main, known: word) else { throw ImportError.unreadable }
        var s = classify(h.paras)
        // Keep the pages the writer knows: their paper, and markers only if they used them.
        if h.pageWidth > 0, h.pageWidth < 603 { s.settings.paper = .a4 }
        let more = ArabicText.key(Vocabulary.more)
        s.settings.pageMarks = h.paras.contains { ArabicText.key($0.text).contains("(" + more + ")") }
        s.blocks.removeAll { ArabicText.key($0.text) == "(" + more + ")" }
        return s
    }

    /// Short, unpunctuated and not a word scripts repeat on its own.
    static func nameLike(_ t: String) -> Bool {
        guard t.count <= 30, let c = t.last, c.isLetter || c == ")", !t.contains("\n"), !t.hasPrefix("(") else { return false }
        let n = Cue(t).name, k = ArabicText.key(n)
        return !n.isEmpty && ArabicText.words(n) <= 3 && !n.contains(where: { ".,،:؛!؟?".contains($0) }) && !["صمت", "لحظه صمت", "لحظه", "قطع", "يتبع", "تابع", "فاصل", "سكون", "ظلام", "اظلام", "النهايه", "تمت"].contains(k) && !Vocabulary.isTransition(t) && !Vocabulary.isShot(t) && SceneHeading.parse(t) == nil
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
        var paras: [Para] = input.map { var p = $0; p.text = clean(p.text); p.marked = clean(p.marked); return p }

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

        // Typed with no layout at all: a name is then a short line of its own that keeps coming back before other text.
        var names = Set<String>()
        if !paras.contains(where: { $0.indent >= 36 || ($0.center && nameLike($0.text)) || $0.kind != nil }), known.isEmpty {
            var seen: [String: Int] = [:]
            for (i, p) in paras.enumerated() where nameLike(p.text) && i + 1 < paras.count { seen[ArabicText.key(Cue(p.text).name), default: 0] += 1 }
            names = Set(seen.filter { $0.value >= 2 }.keys)
            // Where empty lines separate everything, a short line stuck to the one below it is a name too.
            for (i, p) in paras.enumerated() where nameLike(p.text) && i > 0 && i + 1 < paras.count && paras[i - 1].text.isEmpty && !paras[i + 1].text.isEmpty { names.insert(ArabicText.key(Cue(p.text).name)) }
        }

        func nextText(_ i: Int) -> Para? { paras[(i + 1)...].first { !$0.text.isEmpty } }
        var inSpeech = false
        for (i, p) in paras.enumerated() {
            let t = p.text
            if t.isEmpty { if i > 0, s.blocks.last?.kind == .dialogue { inSpeech = false }; continue }
            let last = s.blocks.last?.kind
            func push(_ k: ElementKind, _ x: String) {
                let m = Marked.read(p.marked)
                s.blocks.append(Block(k, x, emphasis: k.takesEmphasis && m.text == x ? m.emphasis : nil)); inSpeech = k.isSpeech
            }

            if let k = p.kind { push(k, t); continue }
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
            if !names.isEmpty, nameLike(t), let f = nextText(i), last != .character, last != .parenthetical, names.contains(ArabicText.key(Cue(t).name)) || (f.text.hasPrefix("(") && f.text.hasSuffix(")")),
               SceneHeading.parse(f.text).map({ $0.location.isEmpty }) ?? true { push(.character, Cue(t).text); continue }
            if inSpeech, last == .character || last == .parenthetical { push(.dialogue, t); continue }
            let short = t.count <= 45 && !t.contains("\n") && !(t.last.map { ".!؟?،…".contains($0) } ?? false)
            let follows = nextText(i)
            let nextIsSpeech = follows.map { SceneHeading.parse($0.text) == nil && ($0.indent >= 20 || $0.center || p.center || $0.text.hasPrefix("(")) } ?? false
            if short, nextIsSpeech || (follows == nil && p.indent >= 130 && nameLike(t)), p.indent >= 130 || (p.center && ArabicText.words(t) <= 6) || (p.bold && p.indent >= 60) { push(.character, Cue(t).text); continue }
            if p.indent >= 36, p.indent < 200, last == .dialogue || last == .parenthetical || last == .character { push(.dialogue, t); continue }
            if p.center { push(.centered, t); continue }
            push(.action, t)
        }
        // When most paragraphs are bold from end to end, bold is that file's typeface, not emphasis.
        let prose = s.blocks.indices.filter { s.blocks[$0].kind == .action || s.blocks[$0].kind == .dialogue }
        let solid = prose.filter { i in s.blocks[i].emphasis.map { $0.allSatisfy(\.bold) && $0.reduce(0) { $0 + $1.length } == s.blocks[i].text.utf16.count } ?? false }
        if solid.count * 2 > prose.count {
            for i in s.blocks.indices { s.blocks[i].emphasis = Emphasis.tidy(s.blocks[i].emphasis?.map { var e = $0; e.bold = false; return e }, length: s.blocks[i].text.utf16.count) }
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

    /// «سارة علي وفريد حسن» is two people, «محمد وليد» and «علي وجدي حسن» are one.
    private static func writers(_ t: String) -> [String] {
        let w = t.split(separator: " ").map(String.init)
        guard let i = w.indices.dropFirst(2).first(where: { i in
            i + 1 < w.count && w[i].hasPrefix("و") && w[i].count > 3 && !["ولي", "وائل", "وجد", "وجي", "وحي", "وسا", "وسي", "ورد", "وفا", "وفي", "ودا", "ودي", "وهب", "وهي", "وصف", "ولا", "وئا", "وعد", "وحد", "وطف"].contains { w[i].hasPrefix($0) }
        }) else { return [t.trimmingCharacters(in: .whitespaces)] }
        return [w[..<i].joined(separator: " ")] + writers(([String(w[i].dropFirst())] + w[(i + 1)...]).joined(separator: " "))
    }

    static func readTitlePage(_ lines: [Para], into t: inout TitlePage) {
        let ps = lines.flatMap { p in p.text.components(separatedBy: "\n").filter { !$0.isEmpty }.map { x -> Para in var q = p; q.text = x; return q } }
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
                t.writers = x.components(separatedBy: CharacterSet(charactersIn: "&،,\n")).flatMap(writers).filter { !$0.isEmpty }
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

    final class Handler: XMLReader {
        var paras: [Para] = [], styles: [String: Para] = [:]
        var pageWidth = 0.0
        private static let hidden: Set<String> = ["mc:Fallback", "w:del", "w:moveFrom", "w:txbxContent"]
        /// What each style says itself, and the style it starts from.
        private var own: [String: [String: String]] = [:], said: [String: String] = [:]
        /// Styles with what they take from the ones they are based on.
        func resolved() -> [String: Para] {
            var out: [String: Para] = [:]
            for id in styles.keys {
                var p = Para(), chain: [String] = [], at: String? = id
                while let x = at, let o = own[x], !chain.contains(x) { chain.append(x); at = o["based"] }
                for x in chain.reversed() {
                    let o = own[x]!, q = styles[x]!
                    if o["ind"] != nil { p.indent = q.indent }; if o["b"] != nil { p.bold = q.bold }; if o["sz"] != nil { p.size = q.size }
                    if o["jc"] != nil { p.center = q.center; p.end = q.end }
                }
                out[id] = p
            }
            return out
        }
        private var cur: Para?, inRun = false, inText = false, inPPr = false, depthMark = 0, skip = 0
        private var styleID: String?, chars = 0, boldChars = 0, runBold = false, runLine = false, runStrike = false, bidi = false, jc = "", runText = ""

        private func on(_ a: [String: String]) -> Bool { !["0", "false", "off"].contains(a["w:val"] ?? "1") }
        override func start(_ e: String, _ a: [String: String]) {
            // Alternate content repeats the same text for old readers, and deleted text is not part of the script.
            if Self.hidden.contains(e) { skip += 1 }
            guard skip == 0 else { return }
            if styleID != nil { said[String(e.dropFirst(2)).replacingOccurrences(of: "Cs", with: "").replacingOccurrences(of: "CS", with: "")] = a["w:val"] ?? "" }
            switch e {
            case "w:style": styleID = a["w:styleId"]; said = [:]; cur = Para(); bidi = true; jc = ""
            case "w:basedOn": said["based"] = a["w:val"]
            case "w:pageBreakBefore": if inPPr, styleID == nil, on(a), !paras.isEmpty { paras[paras.count - 1].pageBreakAfter = true }
            case "w:noBreakHyphen": if inRun { runText += "-" }
            case "w:p": cur = Para(); chars = 0; boldChars = 0; bidi = false; jc = ""
            case "w:pPr": inPPr = true
            case "w:pStyle":
                if let s = styles[a["w:val"] ?? ""] { cur = s }
                cur?.kind = WordExport.styleIDs.first { $0.value == a["w:val"] }?.key
            case "w:bidi": bidi = on(a)
            case "w:jc": jc = a["w:val"] ?? ""
            case "w:ind":
                let start = a["w:start"] ?? a["w:left"], first = Double(a["w:firstLine"] ?? "0") ?? 0
                if let v = start.flatMap(Double.init) { cur?.indent = (v + first) / 20 } else if first > 0 { cur?.indent = first / 20 }
            case "w:pgSz": pageWidth = (Double(a["w:w"] ?? "") ?? 0) / 20
            case "w:sectPr": if inPPr { cur?.pageBreakAfter = true }
            case "w:r": inRun = true; runBold = cur?.bold ?? false; runLine = false; runStrike = false; runText = ""
            case "w:b", "w:bCs":
                if inRun { runBold = on(a) } else if styleID != nil { cur?.bold = on(a) }
            case "w:u": if inRun { runLine = (a["w:val"] ?? "single") != "none" }
            case "w:strike": if inRun { runStrike = on(a) }
            case "w:sz", "w:szCs": if inRun || styleID != nil, let v = Double(a["w:val"] ?? "") { let old = inRun ? cur?.size ?? 0 : 0; cur?.size = max(old, v / 2) }
            case "w:rFonts": if inRun, let f = a["w:cs"] { cur?.font = f }
            case "w:t": inText = true
            case "w:tab":
                guard inRun else { break }
                // Tabs before the first word are how some writers indent; half an inch each unless set otherwise.
                if (cur?.text ?? "").isEmpty, runText.isEmpty { cur?.indent += 36 } else { runText += " " }
            case "w:br": if inRun { if a["w:type"] == "page" { cur?.pageBreakAfter = true } else { runText += "\n" } }
            case "w:cr": if inRun { runText += "\n" }
            default: break
            }
        }
        override func text(_ c: String) { if inText, skip == 0 { runText += c } }
        override func end(_ e: String) {
            if Self.hidden.contains(e) { skip -= 1; return }
            guard skip == 0 else { return }
            switch e {
            case "w:t": inText = false
            case "w:pPr": inPPr = false
            case "w:r":
                inRun = false; cur?.text += runText; cur?.marked += Marked.wrap(runText, bold: runBold, underline: runLine, strike: runStrike); chars += runText.count; if runBold { boldChars += runText.count }
            case "w:style":
                finishAlign(); if let id = styleID { styles[id] = cur; own[id] = said }; styleID = nil; cur = nil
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
