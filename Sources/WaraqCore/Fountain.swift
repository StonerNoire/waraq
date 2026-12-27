import Foundation

/// Reads and writes Fountain, with Hekaya's Arabic additions, so scripts move freely between the two.
public enum Fountain {
    static let titleKeys: [String: WritableKeyPath<TitlePage, String>] = [
        "title": \.title, "العنوان": \.title, "format": \.format, "النوع": \.format, "source": \.basedOn, "المصدر": \.basedOn,
        "draft": \.draft, "مسوده": \.draft, "المسوده": \.draft, "draft date": \.date, "date": \.date, "تاريخ": \.date, "التاريخ": \.date,
        "تاريخ المسوده": \.date, "contact": \.contact, "تواصل": \.contact, "بيانات الاتصال": \.contact,
    ]
    static let authorKeys = ["author", "authors", "سيناريو", "كتابه", "تاليف", "سيناريو وحوار"]

    public static func parse(_ source: String) -> Script {
        var src = source.replacingOccurrences(of: "\r\n", with: "\n").replacingOccurrences(of: "\r", with: "\n").replacingOccurrences(of: "\u{FEFF}", with: "")
        // «\*» is a star the writer typed, not the start of bold text.
        for (i, c) in escaped.enumerated() { src = src.replacingOccurrences(of: "\\" + c, with: held(i)) }
        src = src.replacingOccurrences(of: #"/\*[\s\S]*?\*/"#, with: "", options: .regularExpression)
        src = src.replacingOccurrences(of: #"\[\[[\s\S]*?\]\]"#, with: "", options: .regularExpression)
        var lines = src.components(separatedBy: "\n").map { $0.trimmingCharacters(in: CharacterSet(charactersIn: " \t\u{200E}\u{200F}")) }
        while lines.first?.isEmpty == true { lines.removeFirst() }
        var s = Script(), i = 0

        // Title page: "key: value" lines before the first blank line.
        func keyValue(_ l: String) -> (String, String)? {
            guard let c = l.firstIndex(of: ":") else { return nil }
            let k = ArabicText.key(String(l[..<c])).trimmingCharacters(in: .whitespaces)
            guard titleKeys[k] != nil || authorKeys.contains(k) || ["credit", "copyright", "notes", "direction", "ملاحظات", "حقوق النشر"].contains(k) else { return nil }
            return (k, String(l[l.index(after: c)...]).trimmingCharacters(in: .whitespaces))
        }
        if let f = lines.first, keyValue(f) != nil {
            var key = ""
            while i < lines.count, !lines[i].isEmpty {
                var v = lines[i]
                if let kv = keyValue(v) { key = kv.0; v = kv.1 }
                if !v.isEmpty {
                    if authorKeys.contains(key) {
                        if ArabicText.hasArabic(key) { s.titlePage.credit = String(lines[i].split(separator: ":")[0]) }
                        s.titlePage.writersAreTeam = v.contains("&")
                        s.titlePage.writers += v.components(separatedBy: CharacterSet(charactersIn: "&،,")).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                    } else if key == "credit" { s.titlePage.credit = v
                    } else if let kp = titleKeys[key] {
                        s.titlePage[keyPath: kp] += (s.titlePage[keyPath: kp].isEmpty ? "" : "\n") + v
                    }
                }
                i += 1
            }
        }

        var names = Set<String>(), synopsis: [String] = []
        func push(_ k: ElementKind, _ t: String) { s.blocks.append(Block(k, marked(t))) }
        func after(_ s: String) -> String { String(s.dropFirst()).trimmingCharacters(in: .whitespaces) }
        var speech = false
        while i < lines.count {
            let l = lines[i], blankBefore = i == 0 || lines[i - 1].isEmpty, next = i + 1 < lines.count ? lines[i + 1] : ""
            i += 1
            if l.isEmpty { speech = false; continue }
            if speech {
                let bare = l.trimmingCharacters(in: CharacterSet(charactersIn: "*_"))
                if bare.hasPrefix("("), bare.hasSuffix(")") { push(.parenthetical, l) }
                else if let b = s.blocks.last, b.kind == .dialogue { s.blocks[s.blocks.count - 1].text += "\n" + marked(l.hasPrefix("~") ? after(l) : l) }
                else { push(.dialogue, l.hasPrefix("~") ? after(l) : l) }
                continue
            }
            if l.range(of: "^={3,}$", options: .regularExpression) != nil { continue }
            if l.hasPrefix("=") { synopsis.append(after(l)); attach(); continue }
            if l.hasPrefix("#") { continue }
            if l.hasPrefix(">"), l.hasSuffix("<") { push(.centered, String(l.dropFirst().dropLast()).trimmingCharacters(in: .whitespaces)); continue }
            if l.hasPrefix(">") { push(.transition, after(l)); continue }
            if l.hasPrefix("!") { action(after(l), blankBefore); continue }
            if l.hasPrefix("@") {
                let c = Cue(after(l).replacingOccurrences(of: "^", with: "")); names.insert(ArabicText.key(c.name)); push(.character, c.text); speech = true; continue
            }
            if l.hasPrefix("."), !l.hasPrefix("..") {
                let t = stripNumber(after(l)); push(SceneHeading.parse(t) == nil ? .shot : .scene, t); continue
            }
            if blankBefore || next.isEmpty, let h = SceneHeading.parse(stripNumber(l)), l.count < 120, !h.location.isEmpty {
                push(.scene, h.time.isEmpty ? stripNumber(l) : h.standard); attach(); continue
            }
            if blankBefore, Vocabulary.isTransition(l) { push(.transition, l.trimmingCharacters(in: CharacterSet(charactersIn: " -–—"))); continue }
            if blankBefore, Vocabulary.isEnd(l) { push(.centered, l); continue }
            if blankBefore, Vocabulary.isShot(l) { push(.shot, l); continue }
            if blankBefore, !next.isEmpty {
                let c = Cue(l.replacingOccurrences(of: "^", with: ""))
                let caps = c.name.range(of: "[A-Z]", options: .regularExpression) != nil && c.name == c.name.uppercased()
                if caps || names.contains(ArabicText.key(c.name)) { push(.character, c.text); speech = true; continue }
            }
            action(l, blankBefore)
        }
        func action(_ t: String, _ fresh: Bool) {
            if !fresh, let b = s.blocks.last, b.kind == .action { s.blocks[s.blocks.count - 1].text += "\n" + marked(t) } else { push(.action, t) }
        }
        func attach() {
            guard !synopsis.isEmpty, let k = s.blocks.lastIndex(where: { $0.kind == .scene }) else { return }
            s.blocks[k].meta = SceneMeta(synopsis: synopsis.joined(separator: " ")); synopsis = []
        }
        for i in s.blocks.indices {
            let r = Marked.read(released(s.blocks[i].text))
            s.blocks[i].text = r.text; s.blocks[i].emphasis = s.blocks[i].kind.takesEmphasis ? r.emphasis : nil
        }
        return s
    }

    private static let escaped = ["\\", "*", "_", "/", "["]
    private static func held(_ i: Int) -> String { String(Character(Unicode.Scalar(0xE106 + UInt32(i))!)) }
    private static func released(_ t: String) -> String {
        guard t.unicodeScalars.contains(where: { (0xE106...0xE10A).contains($0.value) }) else { return t }
        return escaped.enumerated().reduce(t) { $0.replacingOccurrences(of: held($1.offset), with: $1.element) }
    }
    /// Only what would be read as something else is escaped, so ordinary text stays as typed.
    private static func plain(_ t: String, styled: Bool) -> String {
        var o = t.replacingOccurrences(of: #"\\(?=[\\*_/\[]|$)"#, with: #"\\\\"#, options: .regularExpression)
        if styled || t.filter({ $0 == "*" }).count > 1 { o = o.replacingOccurrences(of: "*", with: "\\*") }
        if styled || t.filter({ $0 == "_" }).count > 1 { o = o.replacingOccurrences(of: "_", with: "\\_") }
        return o.replacingOccurrences(of: "/*", with: "\\/*").replacingOccurrences(of: #"/(?=\\\*|$)"#, with: #"\\/"#, options: .regularExpression).replacingOccurrences(of: "[[", with: "\\[[")
    }

    static func stripNumber(_ s: String) -> String { s.replacingOccurrences(of: #"\s*#[^#]+#\s*$"#, with: "", options: .regularExpression) }
    /// Bold and underline become marks; the page has no italics, so those stars are dropped.
    static func marked(_ s: String) -> String {
        let bold = String(Marked.boldOn) + "$1" + String(Marked.boldOff), line = String(Marked.lineOn) + "$1" + String(Marked.lineOff)
        return s.replacingOccurrences(of: #"\*{2,3}([^*\n]+)\*{2,3}"#, with: bold, options: .regularExpression)
            .replacingOccurrences(of: #"\*([^*\n]+)\*"#, with: "$1", options: .regularExpression)
            .replacingOccurrences(of: #"(?<![A-Za-z0-9])_([^_\n]+)_(?![A-Za-z0-9])"#, with: line, options: .regularExpression)
    }
    /// Marks may not cross a line break, so a longer stretch is marked line by line.
    static func text(_ b: Block) -> String {
        guard b.kind.takesEmphasis else { return plain(b.text, styled: false) }
        let styled = !(b.emphasis ?? []).isEmpty
        return b.runs.map { r in
            r.text.components(separatedBy: "\n").map { p in
                // The marks hug the words; other programs ignore them when a space comes between.
                let words = p.trimmingCharacters(in: .whitespaces)
                guard !words.isEmpty, let at = p.range(of: words) else { return p }
                let mark = (r.underline ? "_" : "", r.bold ? "**" : "")
                return p[..<at.lowerBound] + mark.0 + mark.1 + plain(words, styled: styled || b.text.contains("\n")) + mark.1 + mark.0 + p[at.upperBound...]
            }.joined(separator: "\n")
        }.joined()
    }

    public static func write(_ s: Script) -> String {
        var o = "", t = s.titlePage
        func key(_ k: String, _ v: String) { if !v.isEmpty { o += k + ": " + v.replacingOccurrences(of: "\n", with: "\n    ") + "\n" } }
        if t.credit.isEmpty { t.credit = "تأليف" }
        key("العنوان", t.title); key("النوع", t.format)
        if !t.writers.isEmpty { key("Credit", t.credit); key("Author", t.writers.joined(separator: t.writersAreTeam ? " & " : "، ")) }
        key("المصدر", t.basedOn); key("مسودة", t.draft); key("تاريخ", t.date); key("تواصل", t.contact)
        if !o.isEmpty { o += "\n" }
        for (i, b) in s.blocks.enumerated() {
            let x = b.text, y = text(b)
            switch b.kind {
            case .scene: o += "\n" + (SceneHeading.parse(x) == nil ? "." : "") + x + "\n"
                if let m = b.meta, !m.synopsis.isEmpty { o += "\n= " + m.synopsis.replacingOccurrences(of: "\n", with: " ") + "\n" }
            case .shot: o += "\n." + x + "\n"
            case .action:
                let risky = SceneHeading.parse(x) != nil || Vocabulary.isTransition(x) || Vocabulary.isShot(x) || Vocabulary.isEnd(x) || x.first.map { "@.>#=~!".contains($0) } == true
                o += "\n" + (risky ? "!" : "") + y + "\n"
            case .character: o += "\n@" + x + "\n"
            case .parenthetical, .dialogue:
                if i > 0, b.kind == .dialogue, s.blocks[i - 1].kind == .dialogue { /* merges on re-read */ }
                o += y + "\n"
            case .transition: o += "\n> " + x + "\n"
            case .centered: o += "\n>" + y + "<\n"
            }
        }
        return o.trimmingCharacters(in: .newlines) + "\n"
    }
}
