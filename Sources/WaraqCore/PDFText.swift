import Foundation

/// Draws a page without drawing it: collects each letter with its place, size and weight.
final class PDFText {
    struct Glyph {
        var x = 0.0, y = 0.0, w = 0.0, size = 0.0
        /// Height of the shape's middle above the baseline, for telling dots above from dots below.
        var mid = 0.0, center = 0.0
        var text = "", bold = false, font = ""
        /// The text came from the shape itself, so a bracket is stored as it looks and not as it is typed.
        var shaped = false, mark = false
        /// Place in the order the page draws.
        var order = 0
    }

    // MARK: shapes

    private static let shapes: [UInt32: String] = {
        var o: [UInt32: String] = [:]
        guard let z = Data(base64Encoded: GlyphTable.data) else { return o }
        let b = Zip.inflatePartly([UInt8](z), limit: GlyphTable.size); var p = 0
        while p < b.count {
            let n = Int(b[p]), t = String(decoding: b[(p + 1)..<(p + 1 + n)], as: UTF8.self); p += 1 + n
            let c = Int(b[p]) | Int(b[p + 1]) << 8; p += 2
            for _ in 0..<c { o[UInt32(b[p]) | UInt32(b[p + 1]) << 8 | UInt32(b[p + 2]) << 16 | UInt32(b[p + 3]) << 24] = t; p += 4 }
        }
        return o
    }()

    /// The shapes stored in an embedded TrueType font.
    final class Outlines {
        let d: [UInt8]; private var tables: [String: (Int, Int)] = [:]; private(set) var em = 1000.0
        private var long = false, codes: [Int: Int] = [:]
        struct Shape { var hash: UInt32, mid: Double, center: Double, empty: Bool }
        private var cache: [Int: Shape] = [:]

        init?(_ d: [UInt8]) {
            self.d = d
            for i in 0..<u16(4) { let p = 12 + i * 16; guard p + 16 <= d.count else { break }; tables[String(decoding: d[p..<(p + 4)], as: UTF8.self)] = (u32(p + 8), u32(p + 12)) }
            guard tables["glyf"] != nil, tables["loca"] != nil, let h = tables["head"] else { return nil }
            em = Double(max(16, u16(h.0 + 18))); long = u16(h.0 + 50) == 1
            readCodes()
        }
        private func u16(_ i: Int) -> Int { i >= 0 && i + 2 <= d.count ? Int(d[i]) << 8 | Int(d[i + 1]) : 0 }
        private func s16(_ i: Int) -> Int { let v = u16(i); return v > 32767 ? v - 65536 : v }
        private func u32(_ i: Int) -> Int { let h = u16(i); return h < 0x4000 ? h << 16 | u16(i + 2) : 0x3FFFFFFF }
        private func readCodes() {
            guard let c = tables["cmap"]?.0 else { return }
            for i in 0..<min(20, u16(c + 2)) {
                let t = c + u32(c + 4 + i * 8 + 4)
                switch u16(t) {
                case 0: for k in 0..<256 where t + 6 + k < d.count && d[t + 6 + k] > 0 { codes[k] = Int(d[t + 6 + k]) }
                case 6: for k in 0..<min(65536, u16(t + 8)) { codes[(u16(t + 6) + k) & 0xFFFF] = u16(t + 10 + 2 * k) }
                case 4:
                    let n = u16(t + 6)
                    for s in stride(from: 0, to: min(n, 16384), by: 2) {
                        let end = u16(t + 14 + s), start = u16(t + 16 + n + s), delta = u16(t + 16 + 2 * n + s), at = t + 16 + 3 * n + s, off = u16(at)
                        guard start <= end, end < 0xFFFF else { continue }
                        for k in start...end { let g = off == 0 ? k + delta : u16(at + off + 2 * (k - start)); if g > 0 { codes[k] = (off == 0 ? g : g + delta) & 0xFFFF } }
                    }
                default: break
                }
            }
        }
        /// For fonts whose text is stored one byte per letter.
        func glyph(code: Int) -> Int? { codes[code] ?? codes[0xF000 + code] }

        private func range(_ g: Int) -> Range<Int>? {
            guard g >= 0, g < 65536, let l = tables["loca"], let t = tables["glyf"], (g + 2) * (long ? 4 : 2) <= l.1 else { return nil }
            let a = long ? u32(l.0 + g * 4) : u16(l.0 + g * 2) * 2, b = long ? u32(l.0 + g * 4 + 4) : u16(l.0 + g * 2 + 2) * 2
            return a < b && b < 0x3FFFFFF && t.0 + b <= d.count ? (t.0 + a)..<(t.0 + b) : nil
        }
        func shape(_ g: Int) -> Shape {
            if let s = cache[g] { return s }
            var s = Shape(hash: 0, mid: 0, center: 0, empty: true)
            if let r = range(g), r.count > 10 {
                var h: UInt32 = 0x811c9dc5, left = 4000; add(g, &h, 0, &left)
                s = Shape(hash: h, mid: Double(s16(r.lowerBound + 4) + s16(r.lowerBound + 8)) / 2 / em, center: Double(s16(r.lowerBound + 2) + s16(r.lowerBound + 6)) / 2 / em, empty: false)
            }
            cache[g] = s; return s
        }
        /// Matches outline() in scripts/make-glyph-table.py.
        private func add(_ g: Int, _ h: inout UInt32, _ depth: Int, _ left: inout Int) {
            func put(_ v: Int) { let v = UInt32(truncatingIfNeeded: v); h = (h ^ (v & 255)) &* 0x01000193; h = (h ^ (v >> 8 & 255)) &* 0x01000193 }
            guard let r = range(g), depth < 8, left > 0 else { return }
            left -= 1
            let n = s16(r.lowerBound); var p = r.lowerBound + 10
            if n < 0 {
                var more = true
                while more, p + 4 <= r.upperBound, left > 0 {
                    let f = u16(p), c = u16(p + 2); p += 4; more = f & 32 != 0
                    let x, y: Int
                    if f & 1 != 0 { x = s16(p); y = s16(p + 2); p += 4 } else { let a = Int(p < d.count ? d[p] : 0), b = Int(p + 1 < d.count ? d[p + 1] : 0); x = a > 127 ? a - 256 : a; y = b > 127 ? b - 256 : b; p += 2 }
                    if f & 8 != 0 { p += 2 } else if f & 64 != 0 { p += 4 } else if f & 128 != 0 { p += 8 }
                    put(x); put(y); add(c, &h, depth + 1, &left)
                }
                return
            }
            guard n > 0 else { return }
            let ends = (0..<n).map { u16(p + 2 * $0) }; p += 2 * n; p += 2 + u16(p)
            let total = (ends.last ?? -1) + 1; guard total > 0, total < 20000 else { return }
            var flags = [UInt8](); flags.reserveCapacity(total)
            while flags.count < total, p < r.upperBound {
                let f = d[p]; p += 1; flags.append(f)
                if f & 8 != 0, p < r.upperBound { flags += [UInt8](repeating: f, count: min(Int(d[p]), total - flags.count)); p += 1 }
            }
            guard flags.count == total else { return }
            func axis(_ short: UInt8, _ same: UInt8) -> [Int] {
                var v = 0
                return flags.map { f in
                    if f & short != 0 { if p < d.count { v += f & same != 0 ? Int(d[p]) : -Int(d[p]) }; p += 1 } else if f & same == 0 { v += s16(p); p += 2 }
                    return v
                }
            }
            let xs = axis(2, 16), ys = axis(4, 32)
            for i in 0..<total { put(xs[i]); put(ys[i]) }
            for e in ends { put(e) }
        }
    }

    // MARK: fonts

    final class Font {
        var wide = false, name = "", bold = false, widths: [Int: Double] = [:], normal = 1.0, unicode: [Int: String] = [:], outlines: Outlines?, gids: [Int: Int]?, scale = 0.001, lengths: [(Int, ClosedRange<Int>)] = []

        init(_ f: PDFFile, _ o: [String: PDFFile.Obj]) {
            name = f.get(o["BaseFont"]).name ?? ""
            let type = f.get(o["Subtype"]).name
            var desc = f.dict(o["FontDescriptor"])
            if type == "Type0" {
                wide = true
                let de = f.dict(f.arr(o["DescendantFonts"]).first); desc = f.dict(de["FontDescriptor"])
                normal = (f.get(de["DW"]).num ?? 1000) / 1000
                let w = f.arr(de["W"]); var i = 0
                while i + 1 < w.count {
                    guard let a = f.get(w[i]).int else { break }
                    if case .arr(let l) = f.get(w[i + 1]) { for (k, v) in l.enumerated() { widths[a + k] = (f.get(v).num ?? 0) / 1000 }; i += 2; continue }
                    guard i + 2 < w.count, let b = f.get(w[i + 1]).int, let v = f.get(w[i + 2]).num, b >= a, b - a < 70000 else { break }
                    for k in a...b { widths[k] = v / 1000 }; i += 3
                }
                if let m = f.data(de["CIDToGIDMap"]) { var g: [Int: Int] = [:]; for i in 0..<(m.count / 2) { let v = Int(m[2 * i]) << 8 | Int(m[2 * i + 1]); if v > 0 { g[i] = v } }; gids = g }
                if let e = f.data(o["Encoding"]) { lengths = Font.codespace(e) }
            } else {
                if type == "Type3" { scale = abs(f.nums(o["FontMatrix"]).first ?? 0.001); if scale == 0 { scale = 0.001 } }
                let first = f.get(o["FirstChar"]).int ?? 0
                for (i, v) in f.nums(o["Widths"]).enumerated().prefix(256) { widths[first &+ i] = v * scale }
                normal = (f.get(desc["MissingWidth"]).num ?? 500) * scale
                let latin = Font.windows
                for i in 32..<256 { unicode[i] = latin[i - 32] }
                var at = 0
                for x in f.arr(f.dict(o["Encoding"])["Differences"]) {
                    switch f.get(x) { case .num(let n): at = Int(max(0, min(n, 65535))); case .name(let n): if let u = Font.letter(n) { unicode[at] = u }; at += 1; default: break }
                }
            }
            if name.isEmpty { name = f.get(desc["FontName"]).name ?? "" }
            if let u = f.data(o["ToUnicode"]) { for (k, v) in Font.map(u) { unicode[k] = v } }
            if let d = f.data(desc["FontFile2"]) { outlines = Outlines(d) }
            let l = name.lowercased()
            bold = l.contains("bold") || l.contains("black") || l.contains("heavy") || (f.get(desc["FontWeight"]).num ?? 400) >= 600 || (f.get(desc["Flags"]).int ?? 0) & 0x40000 != 0
        }

        static let windows: [String] = (32..<256).map { i in
            let odd = ["€", "", "‚", "ƒ", "„", "…", "†", "‡", "ˆ", "‰", "Š", "‹", "Œ", "", "Ž", "", "", "‘", "’", "“", "”", "•", "–", "—", "˜", "™", "š", "›", "œ", "", "ž", "Ÿ"]
            return i >= 128 && i < 160 ? odd[i - 128] : String(UnicodeScalar(UInt8(i)))
        }
        static let named: [String: String] = ["space": " ", "period": ".", "comma": ",", "colon": ":", "semicolon": ";", "exclam": "!", "question": "?", "parenleft": "(", "parenright": ")", "hyphen": "-", "endash": "–", "emdash": "—",
            "quoteright": "’", "quoteleft": "‘", "quotedblleft": "“", "quotedblright": "”", "quotesingle": "'", "quotedbl": "\"", "guillemotleft": "«", "guillemotright": "»", "ellipsis": "…", "slash": "/", "numbersign": "#", "ampersand": "&",
            "zero": "0", "one": "1", "two": "2", "three": "3", "four": "4", "five": "5", "six": "6", "seven": "7", "eight": "8", "nine": "9", "fi": "fi", "fl": "fl", "eacute": "é", "bracketleft": "[", "bracketright": "]", "asterisk": "*"]
        static func letter(_ n: String) -> String? {
            let base = n.split(separator: ".").first.map(String.init) ?? n
            if let v = named[base] { return v }
            if base.utf8.count == 1 { return base }
            let hex = base.hasPrefix("uni") ? base.dropFirst(3).prefix(4) : base.hasPrefix("u") ? base.dropFirst(1) : ""
            guard hex.count >= 4, let v = UInt32(hex, radix: 16), let s = UnicodeScalar(v) else { return nil }
            return String(Character(s))
        }
        static func number(_ b: [UInt8]) -> Int { b.prefix(4).reduce(0) { ($0 & 0xFFFFFF) << 8 | Int($1) } }
        static func text(_ b: [UInt8]) -> String {
            var u = [UInt16](); for i in stride(from: 0, to: b.count - 1, by: 2) { u.append(UInt16(b[i]) << 8 | UInt16(b[i + 1])) }
            if b.count == 1 { u = [UInt16(b[0])] }
            return String(decoding: u, as: UTF16.self).filter { $0 != "\0" }
        }
        static func codespace(_ d: [UInt8]) -> [(Int, ClosedRange<Int>)] {
            var lx = PDFFile.Lexer(d), out: [(Int, ClosedRange<Int>)] = [], inside = false, p: [UInt8]?
            while let o = lx.next() {
                switch o {
                case .op("begincodespacerange"): inside = true; case .op("endcodespacerange"): inside = false
                case .str(let s) where inside: if let a = p { let x = number(a), y = number(s); if x <= y, !s.isEmpty { out.append((s.count, x...y)) }; p = nil } else { p = s }
                default: break
                }
            }
            return out.count > 1 || out.first?.0 == 1 ? out : []
        }
        static func map(_ d: [UInt8]) -> [Int: String] {
            var lx = PDFFile.Lexer(d), m: [Int: String] = [:], mode = 0, q: [PDFFile.Obj] = []
            while let o = lx.next() {
                if case .op(let w) = o { mode = w == "beginbfchar" ? 1 : w == "beginbfrange" ? 2 : 0; q = []; continue }
                guard mode > 0, m.count < 70000 else { continue }
                q.append(o)
                if mode == 1, q.count == 2 { if case .str(let a) = q[0], case .str(let b) = q[1] { m[number(a)] = text(b) }; q = [] }
                if mode == 2, q.count == 3 {
                    if case .str(let a) = q[0], case .str(let b) = q[1] {
                        let x = number(a), y = min(number(b), x + 65535)
                        if x <= y {
                            if case .arr(let l) = q[2] { for (i, v) in l.enumerated() where x + i <= y { if case .str(let s) = v { m[x + i] = text(s) } } }
                            if case .str(let s) = q[2], let e = s.last { for i in 0...(y - x) { var t = s; let v = Int(e) + i; t[t.count - 1] = UInt8(v & 255); if t.count > 1 { t[t.count - 2] = UInt8(truncatingIfNeeded: Int(t[t.count - 2]) + v >> 8) }; m[x + i] = text(t) } }
                        }
                    }
                    q = []
                }
            }
            return m
        }

        func codes(_ s: [UInt8]) -> [(Int, Int)] {
            guard wide else { return s.map { (Int($0), 1) } }
            if lengths.isEmpty { return stride(from: 0, to: s.count - 1, by: 2).map { (Int(s[$0]) << 8 | Int(s[$0 + 1]), 2) } }
            var o: [(Int, Int)] = [], i = 0
            while i < s.count {
                var n = 0
                for k in 1...4 where i + k <= s.count { let v = Font.number(Array(s[i..<(i + k)])); if lengths.contains(where: { $0.0 == k && $0.1.contains(v) }) { n = k; break } }
                if n == 0 { n = min(2, s.count - i) }
                o.append((Font.number(Array(s[i..<(i + n)])), n)); i += n
            }
            return o
        }
        func glyph(_ code: Int) -> Glyph {
            var g = Glyph(); g.w = widths[code] ?? normal; g.bold = bold; g.font = name; g.text = unicode[code] ?? ""; g.center = g.w / 2; g.mid = 0.3
            if let o = outlines, let id = wide ? (gids.map { $0[code] ?? 0 } ?? code) : o.glyph(code: code) {
                let s = o.shape(id)
                if s.empty { if g.w > 0.05, !wide || gids != nil || g.text.isEmpty { g.text = " " } } else {
                    g.mid = s.mid; g.center = s.center
                    if let t = PDFText.shapes[s.hash] { g.text = t; g.shaped = true }
                }
            }
            g.mark = !g.text.isEmpty && g.text.unicodeScalars.allSatisfy(PDFText.isMark)
            return g
        }
        private var known: [Int: Glyph] = [:]
        func cached(_ c: Int) -> Glyph { if let g = known[c] { return g }; let g = glyph(c); known[c] = g; return g }
    }
    static func isMark(_ u: UnicodeScalar) -> Bool { (0x64B...0x65F).contains(u.value) || u.value == 0x670 || (0xE110...0xE115).contains(u.value) || (0x300...0x36F).contains(u.value) || (0x6D6...0x6ED).contains(u.value) && u.value != 0x6E5 && u.value != 0x6E6 }

    // MARK: drawing

    struct Matrix {
        var a = 1.0, b = 0.0, c = 0.0, d = 1.0, e = 0.0, f = 0.0
        /// self first, then m.
        func then(_ m: Matrix) -> Matrix { Matrix(a: a * m.a + b * m.c, b: a * m.b + b * m.d, c: c * m.a + d * m.c, d: c * m.b + d * m.d, e: e * m.a + f * m.c + m.e, f: e * m.b + f * m.d + m.f) }
        init(a: Double = 1, b: Double = 0, c: Double = 0, d: Double = 1, e: Double = 0, f: Double = 0) { self.a = a; self.b = b; self.c = c; self.d = d; self.e = e; self.f = f }
        init?(_ n: [Double]) { guard n.count == 6 else { return nil }; self.init(a: n[0], b: n[1], c: n[2], d: n[3], e: n[4], f: n[5]) }
    }
    private struct State { var m: Matrix, font: Font? = nil, size = 0.0, char = 0.0, word = 0.0, stretch = 1.0, lead = 0.0, rise = 0.0 }

    let file: PDFFile
    private var fonts: [Int: Font] = [:], glyphs: [Glyph] = [], steps = 0, sideways = 0
    var images = 0
    init(_ f: PDFFile) { file = f }

    struct Page { var width: Double, height: Double, glyphs: [Glyph] }
    func read() -> [Page] {
        file.pages().map { p in
            let w = p.box[2] - p.box[0], h = p.box[3] - p.box[1]
            var best: (Page, Int)?
            // The way the page says it is turned, then the others if its text still lies on its side.
            for turn in [p.rotate, (p.rotate + 270) % 360, (p.rotate + 90) % 360] {
                glyphs = []; sideways = 0
                var m = Matrix(e: -p.box[0], f: -p.box[1])
                switch turn { case 90: m = m.then(Matrix(a: 0, b: -1, c: 1, d: 0, f: w)); case 180: m = m.then(Matrix(a: -1, d: -1, e: w, f: h)); case 270: m = m.then(Matrix(a: 0, b: 1, c: -1, d: 0, e: h)); default: break }
                draw(p.content, p.resources, State(m: m), 0)
                for i in glyphs.indices { glyphs[i].order = i }
                let side = turn % 180 != 0
                if glyphs.count > best?.1 ?? -1 { best = (Page(width: side ? h : w, height: side ? w : h, glyphs: glyphs), glyphs.count) }
                if sideways <= glyphs.count { break }
            }
            return best!.0
        }
    }

    private func draw(_ content: [UInt8], _ res: [String: PDFFile.Obj], _ start: State, _ depth: Int) {
        var lx = PDFFile.Lexer(content), s = start, stack: [State] = [], q: [PDFFile.Obj] = [], tm = Matrix(), lm = Matrix()
        let table = file.dict(res["Font"]), forms = file.dict(res["XObject"]), props = file.dict(res["Properties"])
        var local: [String: Font] = [:], spans: [(String?, Int)] = []
        func n(_ i: Int) -> Double { i < q.count ? q[i].num ?? 0 : 0 }
        func font(_ name: String) -> Font? {
            if let f = local[name] { return f }
            guard let o = table[name] else { return nil }
            let f: Font
            if case .ref(let id) = o { f = fonts[id] ?? Font(file, file.dict(o)); fonts[id] = f } else { f = Font(file, file.dict(o)) }
            local[name] = f; return f
        }
        func move(_ x: Double, _ y: Double) { lm = Matrix(e: x, f: y).then(lm); tm = lm }
        func show(_ b: [UInt8]) {
            guard let f = s.font, glyphs.count < 400_000 else { return }
            for (code, len) in f.codes(b) {
                var g = f.cached(code)
                let t = Matrix(a: s.size * s.stretch, d: s.size, f: s.rise).then(tm).then(s.m)
                let sx = (t.a * t.a + t.b * t.b).squareRoot(), adv = g.w * s.size + s.char + (len == 1 && code == 32 ? s.word : 0)
                // Skip sideways text, such as a watermark across the page.
                if abs(t.b) >= 0.2 * max(sx, 0.001) || t.a < 0 { sideways += 1 } else if t.e.isFinite, t.f.isFinite, sx > 0.5, sx < 1000 {
                    g.size = max(sx, abs(t.d)); g.x = t.e; g.y = t.f; g.center = t.e + g.center * t.a; g.mid *= t.d; g.w *= sx
                    glyphs.append(g)
                }
                tm = Matrix(e: adv * s.stretch).then(tm)
            }
        }
        while let o = lx.next() {
            guard case .op(let w) = o else { q.append(o); if q.count > 200 { q.removeFirst(100) }; continue }
            steps += 1; if steps > 8_000_000 { return }
            switch w {
            case "q": if stack.count < 500 { stack.append(s) }
            case "Q": if let l = stack.popLast() { s = l }
            case "cm": if let m = Matrix(q.suffix(6).map { $0.num ?? 0 }) { s.m = m.then(s.m) }
            case "BT": tm = Matrix(); lm = tm
            case "Tf": if case .name(let f)? = q.first { s.font = font(f) }; s.size = n(1)
            case "Td": move(n(0), n(1))
            case "TD": s.lead = -n(1); move(n(0), n(1))
            case "Tm": if let m = Matrix(q.suffix(6).map { $0.num ?? 0 }) { lm = m; tm = m }
            case "T*": move(0, -s.lead)
            case "TL": s.lead = n(0)
            case "Tc": s.char = n(0)
            case "Tw": s.word = n(0)
            case "Tz": s.stretch = n(0) / 100
            case "Ts": s.rise = n(0)
            case "Tj": if case .str(let b)? = q.last { show(b) }
            case "'": move(0, -s.lead); if case .str(let b)? = q.last { show(b) }
            case "\"": s.word = n(0); s.char = n(1); move(0, -s.lead); if case .str(let b)? = q.last { show(b) }
            case "TJ":
                if case .arr(let a)? = q.last { for x in a { if case .str(let b) = x { show(b) } else if let v = x.num { tm = Matrix(e: -v / 1000 * s.size * s.stretch).then(tm) } } }
            case "gs":
                if case .name(let g)? = q.last { let f = file.arr(file.dict(file.dict(res["ExtGState"])[g])["Font"]); if f.count == 2 { if case .ref(let id) = f[0] { let x = fonts[id] ?? Font(file, file.dict(f[0])); fonts[id] = x; s.font = x }; s.size = file.get(f[1]).num ?? s.size } }
            case "Do":
                guard case .name(let x)? = q.last, let form = forms[x] else { break }
                let fd = file.dict(form)
                if file.get(fd["Subtype"]).name == "Image" { images += 1 }
                guard depth < 12, file.get(fd["Subtype"]).name == "Form", let body = file.data(form) else { break }
                var t = s; t.m = (Matrix(file.nums(fd["Matrix"])) ?? Matrix()).then(s.m)
                draw(body, fd["Resources"] == nil ? res : file.dict(fd["Resources"]), t, depth + 1)
            case "BDC":
                var d: [String: PDFFile.Obj] = [:]
                if let l = q.last { if case .name(let k) = l { d = file.dict(props[k]) } else { d = l.dict ?? [:] } }
                var actual: String?
                if case .str(let b) = file.get(d["ActualText"]) { actual = b.starts(with: [0xFE, 0xFF]) ? Font.text(Array(b[2...])) : b.starts(with: [0xEF, 0xBB, 0xBF]) ? String(decoding: b[3...], as: UTF8.self) : String(b.map { Character(UnicodeScalar($0)) }) }
                spans.append((actual, glyphs.count))
            case "BMC": spans.append((nil, glyphs.count))
            case "EMC":
                guard let (t, at) = spans.popLast(), let t = t, at < glyphs.count, !glyphs[at...].allSatisfy({ $0.shaped || $0.text == " " }) else { break }
                // The file says what these shapes read as, so they become one piece.
                var g = glyphs[at]; let part = glyphs[at...], x = part.map(\.x).min()!, r = part.map { $0.x + $0.w }.max()!
                if let b = part.first(where: { !$0.mark && $0.w > 0 }) { g.y = b.y }
                g.x = x; g.w = r - x; g.center = (x + r) / 2; g.text = t; g.shaped = false; g.mark = !t.isEmpty && t.unicodeScalars.allSatisfy(PDFText.isMark)
                glyphs.removeSubrange(at...); glyphs.append(g)
            case "BI":
                // Inline picture: jump to its end.
                images += 1
                var p = lx.p
                while p + 3 < content.count, !(PDFFile.Lexer.space(content[p]) && content[p + 1] == 69 && content[p + 2] == 73 && (p + 3 == content.count || PDFFile.Lexer.space(content[p + 3]))) { p += 1 }
                lx.p = min(content.count, p + 3)
            default: break
            }
            q.removeAll(keepingCapacity: true)
        }
    }
}
