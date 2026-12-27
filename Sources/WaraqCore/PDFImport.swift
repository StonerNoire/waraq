import Foundation

/// Turns a PDF back into a script: letters into lines, lines into paragraphs, then the same rules as a Word file.
public enum PDFImport {
    struct Line {
        var text = "", x = 0.0, right = 0.0, y = 0.0, size = 0.0, bold = false, font = "", arabic = false
        /// Width of the first word, to tell a line that wrapped from one the writer ended.
        var first = 0.0, space = 4.0, number = false
        /// Which of its words are set in bold.
        var strong: [Bool] = []
    }

    public static func read(_ data: Data) throws -> Script {
        let f = try PDFFile(data)
        if f.encrypted { throw ImportError.locked }
        let t = PDFText(f), pages = t.read()
        // Half a script must never pass for a whole one.
        if f.incomplete { throw ImportError.damaged }
        guard pages.contains(where: { $0.glyphs.contains { !$0.text.isEmpty && $0.text != " " } }) else { throw t.images > 0 ? ImportError.scanned : ImportError.empty }
        try check(pages)
        let flipped = mirrored(pages)
        var lines = pages.map { self.lines($0.glyphs, flipped) }
        let arabic = lines.joined().filter(\.arabic).count * 3 > lines.joined().filter { $0.text.contains(where: \.isLetter) }.count
        if arabic, scrambled(Array(lines.joined())) { throw ImportError.garbled }
        let numbered = furniture(&lines, pages, arabic)
        guard arabic else { var s = latin(lines); s.settings.sceneNumbers = numbered; return s }

        let (paras, marks) = paragraphs(lines, pages)
        var s = WordImport.classify(paras)
        let widths = pages.map(\.width).sorted(); if widths[widths.count / 2] < 603 { s.settings.paper = .a4 }
        s.settings.pageMarks = marks; s.settings.sceneNumbers = numbered
        return s
    }

    // MARK: is the text usable?

    /// Some programs store wrong letters behind the right shapes. Better to say so than to open nonsense.
    static func check(_ pages: [PDFText.Page]) throws {
        var bad = 0, letters = 0
        for g in pages.lazy.flatMap(\.glyphs) where !g.mark && g.text != " " {
            letters += 1
            if g.text.isEmpty || g.text.unicodeScalars.contains(where: { $0.value == 0xFFFD || (0xE000...0xF8FF).contains($0.value) && $0.value != 0xE11F || $0.value < 32 }) { bad += 1 }
        }
        if letters > 20, bad * 5 > letters { throw ImportError.garbled }
    }
    /// «ة» never comes inside a word. Real scripts have a stray typo; scrambled ones have it everywhere.
    static func scrambled(_ lines: [Line]) -> Bool {
        var words = 0, odd = 0
        for w in lines.lazy.flatMap({ $0.text.split(whereSeparator: { !$0.isLetter }) }) where w.count > 1 && ArabicText.hasArabic(String(w)) {
            words += 1; if w.dropLast().contains(where: { $0 == "ة" || $0 == "ى" }) { odd += 1 }
        }
        return words > 30 && odd * 12 > words
    }

    // MARK: letters into lines

    static let pairs: [Character: Character] = ["(": ")", ")": "(", "«": "»", "»": "«", "[": "]", "]": "[", "{": "}", "}": "{", "<": ">", ">": "<", "‹": "›", "›": "‹"]

    /// Whether brackets are stored the way they look. Files differ, so ask the lines that hold a matching pair.
    static func mirrored(_ pages: [PDFText.Page]) -> Bool {
        var looks = 0, typed = 0
        for p in pages {
            for l in group(p.glyphs) {
                let row = l.filter { !$0.shaped }.sorted { $0.x > $1.x }.map(\.text)
                guard let a = row.firstIndex(where: { "()«»".contains($0) && !$0.isEmpty }), l.contains(where: { ArabicText.hasArabic($0.text) }) else { continue }
                if row[a] == ")" || row[a] == "»" { if row[a...].contains(row[a] == ")" ? "(" : "«") { looks += 1 } }
                if row[a] == "(" || row[a] == "«" { if row[a...].contains(row[a] == "(" ? ")" : "»") { typed += 1 } }
            }
        }
        return looks > typed
    }

    static func group(_ glyphs: [PDFText.Glyph]) -> [[PDFText.Glyph]] {
        var rows: [(y: Double, size: Double, g: [PDFText.Glyph])] = []
        for g in glyphs.filter({ !$0.mark && $0.text != " " && !$0.text.isEmpty }).sorted(by: { $0.y > $1.y }) {
            // Joined letters may sit a little above or below each other, and more so in Ruqaa.
            if let i = rows.indices.last(where: { i in abs(rows[i].y - g.y) < 0.42 * max(rows[i].size, g.size) }) {
                rows[i].g.append(g); rows[i].size = max(rows[i].size, g.size)
                rows[i].y += (g.y - rows[i].y) / Double(rows[i].g.count)
            } else { rows.append((g.y, g.size, [g])) }
        }
        return rows.sorted { $0.y > $1.y }.map(\.g)
    }

    private static let dotted: [String: String] = {
        var o: [String: String] = [:]
        for b in ["ٮ", "ں", "ى"] { for (m, c) in [("\u{E110}", "ن"), ("\u{E111}", "ت"), ("\u{E112}", "ث"), ("\u{E113}", "ب"), ("\u{E114}", "ي"), ("\u{654}", "ئ"), ("\u{E115}", "پ")] { o[b + m] = c } }
        for (b, m, c) in [("ح", "\u{E110}", "خ"), ("ح", "\u{E113}", "ج"), ("ح", "\u{E115}", "چ"), ("د", "\u{E110}", "ذ"), ("ر", "\u{E110}", "ز"), ("ص", "\u{E110}", "ض"), ("ط", "\u{E110}", "ظ"), ("ع", "\u{E110}", "غ"), ("ڡ", "\u{E110}", "ف"), ("ٯ", "\u{E110}", "ف"),
                          ("ڡ", "\u{E111}", "ق"), ("ٯ", "\u{E111}", "ق"), ("ڡ", "\u{E112}", "ڤ"), ("ه", "\u{E111}", "ة"), ("س", "\u{E112}", "ش"), ("ا", "\u{654}", "أ"), ("ا", "\u{655}", "إ"), ("ا", "\u{653}", "آ"), ("و", "\u{654}", "ؤ")] { o[b + m] = c }
        return o
    }()
    private static func plain(_ s: String) -> String {
        var t = s
        if t.unicodeScalars.contains(where: { (0xFB50...0xFDFF).contains($0.value) || (0xFE70...0xFEFC).contains($0.value) }) { t = t.precomposedStringWithCompatibilityMapping }
        return t
    }

    static func lines(_ all: [PDFText.Glyph], _ flipped: Bool) -> [Line] {
        let marks = all.filter(\.mark), blanks = all.filter { $0.text == " " && $0.w > 0 }
        var rows = group(all).map { row in row.map { g -> (g: PDFText.Glyph, m: [PDFText.Glyph]) in var g = g; g.text = plain(g.text); return (g, []) }.sorted { $0.g.x + $0.g.w > $1.g.x + $1.g.w } }
        // Lam-alef can put two letters on one spot. There the drawing order decides, whichever way this file draws.
        var forward = 0
        for r in rows { for (a, b) in zip(r, r.dropFirst()) { forward += a.g.order > b.g.order ? 1 : -1 } }
        for i in rows.indices { for k in rows[i].indices.dropFirst() {
            let a = rows[i][k - 1].g, b = rows[i][k].g
            if abs(a.x + a.w - b.x - b.w) < 0.03 * a.size, (a.order > b.order) != (forward > 0) { rows[i].swapAt(k - 1, k) }
        } }
        let heights = rows.map { r in r.map(\.g.y).reduce(0, +) / Double(r.count) }
        // Dots and vowel signs belong to the letter they sit on. Programs draw them right before or right after that letter,
        // always the same way, so see which it is here and only go by position alone when neither is near.
        var place: [Int: (Int, Int)] = [:]
        for (i, r) in rows.enumerated() { for (k, b) in r.enumerated() { place[b.g.order] = (i, k) } }
        func off(_ m: PDFText.Glyph, _ at: (Int, Int)) -> Double { let b = rows[at.0][at.1].g; return max(0, b.x - m.center, m.center - b.x - b.w) + max(0, abs(b.y - m.y) - 1.3 * m.size) }
        func beside(_ m: PDFText.Glyph, _ step: Int) -> (Int, Int)? {
            var i = m.order + step
            while i >= 0, i < all.count, abs(i - m.order) < 6 { if let p = place[i] { return p }; if !all[i].mark { return nil }; i += step }
            return nil
        }
        let after = marks.map { m in beside(m, 1).map { min(1, off(m, $0) / m.size) } ?? 1 }.reduce(0, +), before = marks.map { m in beside(m, -1).map { min(1, off(m, $0) / m.size) } ?? 1 }.reduce(0, +)
        for m in marks {
            if let p = beside(m, after <= before ? 1 : -1), off(m, p) < 0.45 * m.size { rows[p.0][p.1].m.append(m); continue }
            var best = (Double.infinity, 0, 0)
            for (i, r) in rows.enumerated() where abs(heights[i] - m.y) < 1.3 * m.size {
                for (k, b) in r.enumerated() {
                    let dx = max(0, b.g.x - m.center, m.center - b.g.x - b.g.w), d = dx * 3 + abs(b.g.y - m.y) + abs(b.g.x + b.g.w / 2 - m.center) * 0.05
                    if dx < 0.6 * m.size, d < best.0 { best = (d, i, k) }
                }
            }
            if best.0 < .infinity { rows[best.1][best.2].m.append(m) }
        }
        return rows.map { line($0, blanks, flipped) }.filter { !$0.text.isEmpty }
    }

    private static func line(_ row: [(g: PDFText.Glyph, m: [PDFText.Glyph])], _ blanks: [PDFText.Glyph], _ flipped: Bool) -> Line {
        var l = Line(); let gs = row.map(\.g)
        l.size = gs.map(\.size).max() ?? 0; l.y = gs.map(\.y).reduce(0, +) / Double(gs.count)
        l.x = gs.map(\.x).min() ?? 0; l.right = gs.map { $0.x + $0.w }.max() ?? 0
        l.bold = gs.filter(\.bold).count * 2 > gs.count; l.font = gs[gs.count / 2].font; l.space = l.size * 0.3
        l.arabic = gs.contains { ArabicText.hasArabic($0.text) || $0.text.unicodeScalars.contains { [0x66E, 0x6BA, 0x6A1, 0x66F].contains($0.value) } }
        let near = blanks.filter { abs($0.y - l.y) < 0.6 * l.size }

        // Each blank the file draws opens the one space nearest to it, however tight the font sets it.
        var blank = Set<Int>()
        for b in near {
            let c = b.x + b.w / 2; var best = (min(0.35 * l.size, abs(l.x - c), abs(l.right - c)), -1), edge = gs[0].x
            for k in 1..<max(1, gs.count) { let d = abs((edge + gs[k].x + gs[k].w) / 2 - c); if d < best.0 { best = (d, k) }; edge = min(edge, gs[k].x) }
            if best.1 > 0 { blank.insert(best.1) }
        }

        // Pieces from right to left, with a blank wherever the page shows one.
        var out: [(text: String, gap: Bool, strong: Bool, digit: Bool, bold: Bool)] = [], left = Double.infinity
        for (at, (g, m)) in row.enumerated() {
            var t = g.text
            for k in m.sorted(by: { rank($0.text) < rank($1.text) }) {
                var x = k.text
                let above = k.y + k.mid > g.y + g.mid
                switch x { case "\u{E111}", "\u{E114}": x = above ? "\u{E111}" : "\u{E114}"; case "\u{64B}", "\u{64D}": if k.shaped { x = above ? "\u{64B}" : "\u{64D}" }; case "\u{64E}", "\u{650}": if k.shaped { x = above ? "\u{64E}" : "\u{650}" }; default: break }
                let last = t.last.map(String.init) ?? ""
                if x.count == 1, let c = dotted[last + x] { t = t.dropLast() + c } else if !x.unicodeScalars.contains(where: { (0xE110...0xE115).contains($0.value) }) { t += x }
            }
            t = t.replacingOccurrences(of: "\u{E11F}", with: "").replacingOccurrences(of: "ٮ", with: "ى").replacingOccurrences(of: "ں", with: "ن").replacingOccurrences(of: "ڡ", with: "ف").replacingOccurrences(of: "ٯ", with: "ق")
            if l.arabic, t.count == 1, g.shaped || flipped, let c = t.first, let p = pairs[c] { t = String(p) }
            let r = g.x + g.w, gap = left - r
            let blank = left < .infinity && (gap > space(g) || blank.contains(at))
            left = min(left, g.x)
            if t.isEmpty { continue }
            let u = t.unicodeScalars.first!.value
            let digit = t.unicodeScalars.allSatisfy { (48...57).contains($0.value) || (0x660...0x669).contains($0.value) || (0x6F0...0x6F9).contains($0.value) }
            out.append((t, blank, !digit && t.first!.isLetter && !(0x590...0x8FF).contains(u), digit, g.bold))
        }
        if !l.arabic { out.reverse(); for i in out.indices { out[i].gap = false }; return finishLatin(row.map(\.g), l) }

        // Numbers and Latin words read left to right inside the line.
        var i = 0
        while i < out.count {
            guard out[i].strong || out[i].digit else { i += 1; continue }
            var j = i + 1, end = i + 1, latin = out[i].strong
            while j < out.count {
                if out[j].strong || out[j].digit { end = j + 1; latin = latin || out[j].strong } else if ArabicText.hasArabic(out[j].text) && !out[j].text.unicodeScalars.allSatisfy({ $0.value == 0x66B || $0.value == 0x66C }) { break }
                if !latin, j >= end, j - end > 0 { break }
                if !latin, out[j].gap, !(out[j...].prefix(while: { !ArabicText.hasArabic($0.text) }).contains { $0.strong }) { if out[j].strong || out[j].digit { end = j }; break }
                j += 1
            }
            if !latin { // A number may hold one separator between digits, as in ٢٫٥ or 10:30.
                end = i + 1; var k = i + 1
                while k < out.count, !out[k].gap { if out[k].digit { end = k + 1; k += 1 } else if k + 1 < out.count, out[k + 1].digit, !out[k + 1].gap, ".,:/٫٬".contains(out[k].text) { k += 1 } else { break } }
            }
            let gaps = out[i..<end].map(\.gap); var part = Array(out[i..<end].reversed())
            for k in part.indices { part[k].gap = k == 0 ? gaps[0] : gaps[part.count - k]; if l.arabic, latin, part[k].text.count == 1, let c = part[k].text.first, let p = pairs[c] { part[k].text = String(p) } }
            out.replaceSubrange(i..<end, with: part); i = end
        }
        l.text = out.map { ($0.gap ? " " : "") + $0.text }.joined()
        if gs.contains(where: \.bold) { l.strong = WordImport.clean(out.map { ($0.gap ? " " : "") + ($0.bold ? String(Marked.boldOn) : "") + $0.text }.joined()).split(separator: " ").map { $0.contains(Marked.boldOn) } }
        // A name font may carry its own kashida between lam and kaf.
        l.text = WordImport.clean(l.text)
        var w = 0.0, edge = l.right
        for (g, _) in row { let r = g.x + g.w; if edge - r > space(g) { break }; edge = min(edge, g.x); w = l.right - edge }
        l.first = w; return l
    }
    /// Kufi leaves 0.13 between words and up to 0.10 inside one, after letters such as «ر».
    private static func space(_ g: PDFText.Glyph) -> Double { (g.shaped && g.font.contains("Kufi") ? 0.117 : 0.17) * g.size }
    private static func rank(_ s: String) -> Int { s.unicodeScalars.first.map { $0.value >= 0xE110 || (0x653...0x655).contains($0.value) ? 0 : $0.value == 0x651 ? 1 : 2 } ?? 3 }
    private static func finishLatin(_ gs: [PDFText.Glyph], _ line: Line) -> Line {
        var l = line, last = -Double.infinity, t = "", done = false
        for g in gs.sorted(by: { $0.x < $1.x }) {
            if last > -.infinity, g.x - last > 0.17 * g.size { t += " "; if !done { l.first = last - l.x; done = true } }
            t += g.text; last = max(last, g.x + g.w)
        }
        if !done { l.first = l.right - l.x }
        l.text = WordImport.clean(t); return l
    }

    // MARK: page numbers and scene numbers

    private static func isNumber(_ t: String) -> Bool {
        let x = t.filter { !" .-–—()/".contains($0) }
        return !x.isEmpty && x.count <= 5 && x.contains(where: \.isNumber) && x.filter { !$0.isNumber }.count <= 1
    }
    /// Removes what the page adds around the script. Returns whether the scenes were numbered.
    private static func furniture(_ pages: inout [[Line]], _ size: [PDFText.Page], _ arabic: Bool) -> Bool {
        // The same words at the very top or bottom of most pages are a running header.
        var seen: [String: Int] = [:]
        func key(_ t: String) -> String { ArabicText.key(t).filter { !$0.isNumber } }
        for p in pages { for t in Set([p.first, p.last].compactMap { $0 }.map { key($0.text) }) where t.count > 1 { seen[t, default: 0] += 1 } }
        let marks = [Vocabulary.more, "تابع"].map { key("(" + $0 + ")") }
        var headings = 0, numbered = 0
        for i in pages.indices {
            let h = size[i].height, many = pages.count > 3, count = pages.count, ys = pages[i].map(\.y)
            pages[i].removeAll { l in
                let edge = l.y > h * 0.87 || l.y < h * 0.11
                if edge, isNumber(l.text) { return true }
                // A header stands apart from the text. A name or «قطع» that happens to open many pages does not.
                guard edge, many, !alone(l.text), !ys.contains(where: { abs($0 - l.y) > 3 && abs($0 - l.y) < 26 }) else { return false }
                return !marks.contains(key(l.text)) && (seen[key(l.text)] ?? 0) * 2 > count
            }
            for k in pages[i].indices where arabic {
                // «١   داخلي. مكتب - ليل   ١»
                let t = pages[i][k].text, w = t.split(separator: " ").map(String.init)
                guard w.count > 2, let a = w.first else { continue }
                let rest = isNumber(a) ? Array(w.dropFirst()) : w, inner = rest.count > 2 && isNumber(rest.last!) && (rest.last == a || !isNumber(a)) && isNumber(a) ? Array(rest.dropLast()) : rest
                guard let head = SceneHeading.parse(t), !head.location.isEmpty else {
                    if isNumber(a), let s = SceneHeading.parse(inner.joined(separator: " ")), !s.location.isEmpty, !s.time.isEmpty { headings += 1; numbered += 1; strip(&pages[i][k], inner) }
                    continue
                }
                headings += 1
                if inner.count < w.count, isNumber(a) { numbered += 1; strip(&pages[i][k], inner) }
            }
        }
        return numbered > 0 && numbered * 2 > headings
    }
    private static func strip(_ l: inout Line, _ words: [String]) { l.text = words.joined(separator: " "); l.number = true }

    // MARK: lines into paragraphs

    private static func common(_ v: [Double], _ step: Double) -> [Double: Int] { v.reduce(into: [:]) { $0[($1 / step).rounded() * step, default: 0] += 1 } }

    /// Lines that never share a paragraph with anything.
    private static func alone(_ t: String) -> Bool {
        SceneHeading.parse(t).map { !$0.location.isEmpty && !$0.time.isEmpty } ?? false || t.count < 60 && (Vocabulary.isTransition(t) || Vocabulary.isShot(t) || Vocabulary.isEnd(t))
    }

    static func paragraphs(_ pages: [[Line]], _ size: [PDFText.Page]) -> ([WordImport.Para], Bool) {
        let all = pages.joined().filter { !$0.number }
        // The edge most lines start from, taking the outermost one that is really used.
        let edges = common(all.map(\.right), 3), total = all.count
        let edge = edges.filter { $0.value * 25 >= total }.keys.max() ?? edges.max { ($0.value, $0.key) < ($1.value, $1.key) }?.key ?? 540
        let used = Set(edges.filter { $0.value >= max(3, total / 40) }.keys)
        var gaps: [Double] = []
        for p in pages { for (a, b) in zip(p, p.dropFirst()) where a.y - b.y > 4 { gaps.append(a.y - b.y) } }
        let tally = common(gaps, 1).sorted { ($0.value, -$0.key) > ($1.value, -$1.key) }
        // Usual distance between lines of one paragraph: the smallest that comes up often.
        let pitch = tally.filter { $0.value * 5 >= (tally.first?.value ?? 1) }.map(\.key).min() ?? 20

        // How far left each column runs. Descriptions fill theirs, and the standard says how speech sits inside it.
        let prose = all.filter { abs(edge - $0.right) < 5 }.map { $0.right - $0.x }.sorted()
        let body = prose.count > 5 ? prose[prose.count - 1] + 1 : Standard.bodyWidth
        func column(_ indent: Double) -> Double {
            if indent < 8 { return body }
            let widest = all.filter { abs(edge - $0.right - indent) < 5 }.map { $0.right - $0.x }.max() ?? body
            for k in [ElementKind.dialogue, .parenthetical] {
                let e = Standard.element(k), w = min(body, Standard.bodyWidth) - e.indentStart - e.indentEnd
                if abs(e.indentStart - indent) < 8, widest <= w + 4 { return w }
            }
            return widest + 1
        }
        var widths: [Int: Double] = [:]
        var middleColumn = 0.0
        func wrapped(_ a: Line, _ b: Line, _ both: Bool) -> Bool {
            if both { return a.right - a.x + a.space + b.first > middleColumn + 1 }
            let i = Int((edge - a.right) / 4); let w = widths[i] ?? column(edge - a.right); widths[i] = w
            return a.right - a.x + a.space + b.first > w - 1.5
        }

        var out: [WordImport.Para] = [], breaks: [Int: [(flows: Bool, text: String)]] = [:], last: Line?, marks = false, carry = false
        func middle(_ l: Line, _ w: Double) -> Double { edge - l.right < 24 ? 99 : min(abs((l.x + l.right) / 2 - (edge - body / 2)), abs((l.x + l.right) / 2 - w / 2)) }
        // Some scripts centre every speech. Elsewhere a centred line is one that shares its edge with nothing else.
        let centred = zip(pages, size).reduce(0) { n, p in n + p.0.filter { middle($0, p.1.width) < 2 }.count } * 4 > total
        func center(_ l: Line, _ w: Double) -> Bool { centred ? middle(l, w) < 4 : middle(l, w) < 12 && !used.contains((l.right / 3).rounded() * 3) }
        middleColumn = zip(pages, size).flatMap { p, z in p.filter { center($0, z.width) }.map { $0.right - $0.x } }.max() ?? 0
        // With space between paragraphs, lines without it belong together.
        let spaced = gaps.filter { $0 > pitch * 1.3 }.count * 5 > gaps.count
        func words(_ t: String) -> Int { t.split(whereSeparator: { $0 == " " || $0 == "\n" }).count }
        func strong(_ l: Line) -> [Bool] { let n = words(l.text); return l.strong.count == n ? l.strong : Array(repeating: false, count: n) }
        for (n, p) in pages.enumerated() {
            var top = true
            for l in p {
                let key = ArabicText.key(l.text)
                if key == "(" + ArabicText.key(Vocabulary.more) + ")" { marks = true; carry = true; continue }
                if top, carry, Cue(l.text).isContinued { top = false; continue }
                let indent = max(0, edge - l.right), mid = center(l, size[n].width)
                var joined = false
                if let a = last, !out.isEmpty, !l.number, !a.number {
                    let sameLook = a.bold == l.bold && abs(a.size - l.size) < 1.5
                    let both = mid && center(a, size[n].width), same = both || abs(a.right - l.right) < 5
                    let begins = l.text.hasPrefix("("), closed = out.last!.text.hasPrefix("(") && a.text.hasSuffix(")")
                    let heading = alone(l.text) || alone(out.last!.text)
                    let flows = wrapped(a, l, both), speech = indent > 20
                    let near = top ? (speech || !(a.text.last.map { ".!؟?:»…".contains($0) } ?? false)) : a.y - l.y < pitch * 1.22
                    if same, sameLook, near, !heading, !(begins && !flows), !closed, speech || flows || (spaced && !top), !(top && (a.bold || both && WordImport.nameLike(l.text))) {
                        out[out.count - 1].text += " " + l.text; breaks[out.count - 1, default: []].append((flows, l.text)); out[out.count - 1].strong += strong(l); joined = true
                    }
                }
                if !joined {
                    if let a = last, !top, a.y - l.y > pitch * 1.3 { out.append(WordImport.Para()) }
                    var q = WordImport.Para(text: l.text); q.indent = mid ? 0 : indent; q.center = mid; q.size = l.size; q.bold = l.bold; q.font = l.font; q.strong = strong(l); out.append(q)
                }
                last = l; top = false; carry = false
            }
            if !p.isEmpty, !out.isEmpty { out[out.count - 1].pageBreakAfter = true }
        }
        // Verse: once one line of a speech ends early, the writer ended them all, save a word or two that ran over.
        for (i, b) in breaks where b.contains(where: { !$0.flows }) {
            let length = b.reduce(0) { $0 + $1.text.count + 1 }
            out[i].text = b.reduce(String(out[i].text.dropLast(length))) { $0 + ($1.flows && $1.text.split(separator: " ").count < 3 ? " " : "\n") + $1.text }
        }
        // A name set just like its speech, seen again and again on a first line, is a name.
        var names: [String: Int] = [:]
        func opening(_ t: String) -> String? {
            guard let c = t.firstIndex(of: "\n"), WordImport.nameLike(String(t[..<c])) else { return nil }
            return ArabicText.key(Cue(String(t[..<c])).name)
        }
        for p in out { if let n = opening(p.text) { names[n, default: 0] += 1 } }
        out = out.flatMap { p -> [WordImport.Para] in
            let ls = p.text.components(separatedBy: "\n"); var parts: [[String]] = [[]]
            for (i, l) in ls.enumerated() {
                // Centred speeches with no space between them run together, so there every such line begins a new one.
                let name = (i == 0 || p.center) && i + 1 < ls.count && WordImport.nameLike(l) && names[ArabicText.key(Cue(l).name), default: 0] > 1
                if name { parts += [[l], []] } else { parts[parts.count - 1].append(l) }
            }
            parts.removeAll { $0.isEmpty }
            guard parts.count > 1 else { return [p] }
            var used = 0
            return parts.enumerated().map { i, x in var q = p; let n = words(x.joined(separator: " ")); q.strong = Array(p.strong.dropFirst(used).prefix(n)); used += n; q.text = x.joined(separator: "\n"); q.pageBreakAfter = p.pageBreakAfter && i == parts.count - 1; return q }
        }
        for i in out.indices {
            out[i].marked = out[i].text
            guard out[i].strong.contains(true), out[i].strong.count == words(out[i].text) else { continue }
            var k = -1, inside = false, m = ""
            // Neighbouring bold words are one stretch, spaces included.
            for (j, c) in out[i].text.enumerated() {
                let space = c == " " || c == "\n"
                if !space, j == 0 || m.last == " " || m.last == "\n" { k += 1; if out[i].strong[k], !inside { m.append(Marked.boldOn); inside = true } }
                if space, inside, !(k + 1 < out[i].strong.count && out[i].strong[k + 1]) { m.append(Marked.boldOff); inside = false }
                m.append(c)
            }
            out[i].marked = m + (inside ? String(Marked.boldOff) : "")
        }
        return (out, marks)
    }

    /// English pages: spacing becomes Fountain, which already knows these elements.
    private static func latin(_ pages: [[Line]]) -> Script {
        let all = Array(pages.joined()), left = common(all.map(\.x), 3).filter { $0.value * 25 >= all.count }.keys.min() ?? all.map(\.x).min() ?? 72
        func indent(_ l: Line) -> Double { l.x - left }
        func cue(_ l: Line) -> Bool { indent(l) > 90 && l.text == l.text.uppercased() && l.text.contains(where: \.isLetter) && !l.text.hasSuffix(":") && !l.text.hasPrefix("(") }
        // How wide each column runs: a line that had no room for the next word wrapped by itself.
        var widths: [Int: Double] = [:]
        func column(_ l: Line) -> Int { Int((indent(l) / 12).rounded()) }
        for l in all { widths[column(l)] = max(widths[column(l)] ?? 0, l.right - l.x) }
        var t = "", last: Line?, carry = false
        for p in pages {
            var top = true
            for l in p {
                let k = l.text.uppercased().filter(\.isLetter)
                if l.text.hasPrefix("("), k == "MORE" { carry = true; continue }
                if top, carry, k.hasSuffix("CONTD") { top = false; continue }
                if let a = last {
                    let speech = indent(a) > 60 && indent(l) > 36 && !cue(l), wrapped = a.right - a.x + a.space + l.first > (widths[column(a)] ?? 0)
                    let same = abs(a.x - l.x) < 6, near = top ? speech || (same && !".!?:".contains(a.text.last ?? ".")) : a.y - l.y <= 1.5 * l.size
                    if near, same, !cue(l), wrapped { t += " " + l.text } else { t += (near && !cue(l) && (same || speech) ? "\n" : "\n\n") + l.text }
                } else { t = l.text }
                last = l; top = false; carry = false
            }
        }
        return Fountain.parse(t)
    }
}
