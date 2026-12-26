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
        func push(_ k: ElementKind, _ t: String) { s.blocks.append(Block(k, plain(t))) }
        func after(_ s: String) -> String { String(s.dropFirst()).trimmingCharacters(in: .whitespaces) }
        var speech = false
        while i < lines.count {
            let l = lines[i], blankBefore = i == 0 || lines[i - 1].isEmpty, next = i + 1 < lines.count ? lines[i + 1] : ""
            i += 1
            if l.isEmpty { speech = false; continue }
            if speech {
                if l.hasPrefix("("), l.hasSuffix(")") { push(.parenthetical, l) }
                else if let b = s.blocks.last, b.kind == .dialogue { s.blocks[s.blocks.count - 1].text += "\n" + plain(l.hasPrefix("~") ? after(l) : l) }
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
            if !fresh, let b = s.blocks.last, b.kind == .action { s.blocks[s.blocks.count - 1].text += "\n" + plain(t) } else { push(.action, t) }
        }
        func attach() {
            guard !synopsis.isEmpty, let k = s.blocks.lastIndex(where: { $0.kind == .scene }) else { return }
            s.blocks[k].meta = SceneMeta(synopsis: synopsis.joined(separator: " ")); synopsis = []
        }
        return s
    }

    static func stripNumber(_ s: String) -> String { s.replacingOccurrences(of: #"\s*#[^#]+#\s*$"#, with: "", options: .regularExpression) }
    /// The page has no italics; emphasis marks are dropped, not printed.
    static func plain(_ s: String) -> String {
        s.replacingOccurrences(of: #"\*{1,3}([^*\n]+)\*{1,3}"#, with: "$1", options: .regularExpression)
            .replacingOccurrences(of: #"(?<![\w])_([^_\n]+)_(?![\w])"#, with: "$1", options: .regularExpression)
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
            let x = b.text
            switch b.kind {
            case .scene: o += "\n" + (SceneHeading.parse(x) == nil ? "." : "") + x + "\n"
                if let m = b.meta, !m.synopsis.isEmpty { o += "\n= " + m.synopsis.replacingOccurrences(of: "\n", with: " ") + "\n" }
            case .shot: o += "\n." + x + "\n"
            case .action:
                let risky = SceneHeading.parse(x) != nil || Vocabulary.isTransition(x) || Vocabulary.isShot(x) || Vocabulary.isEnd(x) || x.first.map { "@.>#=~!".contains($0) } == true
                o += "\n" + (risky ? "!" : "") + x + "\n"
            case .character: o += "\n@" + x + "\n"
            case .parenthetical, .dialogue:
                if i > 0, b.kind == .dialogue, s.blocks[i - 1].kind == .dialogue { /* merges on re-read */ }
                o += x + "\n"
            case .transition: o += "\n> " + x + "\n"
            case .centered: o += "\n>" + x + "<\n"
            }
        }
        return o.trimmingCharacters(in: .newlines) + "\n"
    }
}
