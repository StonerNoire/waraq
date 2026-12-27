import Foundation

/// The part of PDF needed to read text: objects, compression, pages and fonts. Written here, not taken from PDFKit,
/// so the Mac and Windows apps read a file the same way.
final class PDFFile {
    indirect enum Obj {
        case null, bool(Bool), num(Double), str([UInt8]), name(String), arr([Obj]), dict([String: Obj]), ref(Int), stream([String: Obj], Range<Int>), op(String)
        var num: Double? { if case .num(let v) = self, v.isFinite, abs(v) < 1e9 { return v }; return nil }
        var int: Int? { num.map { Int($0) } }
        var name: String? { if case .name(let v) = self { return v }; return nil }
        var dict: [String: Obj]? { switch self { case .dict(let d), .stream(let d, _): return d; default: return nil } }
    }

    /// Reads PDF syntax. Never fails: anything it can't make sense of is skipped.
    struct Lexer {
        let d: [UInt8]; var p: Int; let end: Int
        init(_ d: [UInt8], _ p: Int = 0, _ end: Int? = nil) { self.d = d; self.p = p; self.end = min(end ?? d.count, d.count) }
        static func space(_ c: UInt8) -> Bool { c == 32 || c == 10 || c == 13 || c == 9 || c == 12 || c == 0 }
        static func delimiter(_ c: UInt8) -> Bool { "()<>[]{}/%".utf8.contains(c) }
        static func hex(_ c: UInt8) -> UInt8? { c >= 48 && c <= 57 ? c - 48 : c >= 65 && c <= 70 ? c - 55 : c >= 97 && c <= 102 ? c - 87 : nil }

        mutating func skip() {
            while p < end {
                if Self.space(d[p]) { p += 1 } else if d[p] == 37 { while p < end, d[p] != 10, d[p] != 13 { p += 1 } } else { return }
            }
        }
        mutating func next(_ depth: Int = 0) -> Obj? {
            skip(); guard p < end else { return nil }
            let c = d[p]
            switch c {
            case 47: // /Name
                p += 1; var n = [UInt8]()
                while p < end, !Self.space(d[p]), !Self.delimiter(d[p]) {
                    if d[p] == 35, p + 2 < end, let a = Self.hex(d[p + 1]), let b = Self.hex(d[p + 2]) { n.append(a << 4 | b); p += 3 } else { n.append(d[p]); p += 1 }
                }
                return .name(String(decoding: n, as: UTF8.self))
            case 40: return .str(literal())
            case 60:
                if p + 1 < end, d[p + 1] == 60 {
                    p += 2; guard depth < 60 else { p = end; return nil }
                    var o: [String: Obj] = [:]
                    while true {
                        skip(); guard p < end else { return .dict(o) }
                        if d[p] == 62 { p = min(end, p + 2); return .dict(o) }
                        guard let k = next(depth + 1) else { return .dict(o) }
                        guard case .name(let key) = k else { if case .op = k { return .dict(o) }; continue }
                        skip(); if p < end, d[p] == 62 { continue }
                        guard let v = value(depth + 1) else { return .dict(o) }
                        if case .op = v { return .dict(o) }
                        o[key] = v
                    }
                }
                p += 1; var h = [UInt8]()
                while p < end, d[p] != 62 { if let v = Self.hex(d[p]) { h.append(v) }; p += 1 }
                p += 1; if h.count % 2 == 1 { h.append(0) }
                return .str(stride(from: 0, to: h.count, by: 2).map { h[$0] << 4 | h[$0 + 1] })
            case 91:
                p += 1; guard depth < 60 else { p = end; return nil }
                var a: [Obj] = []
                while true {
                    skip(); guard p < end else { return .arr(a) }
                    if d[p] == 93 { p += 1; return .arr(a) }
                    guard let v = value(depth + 1) else { return .arr(a) }
                    if case .op(let o) = v, o == "endobj" || o == "stream" { return .arr(a) }
                    a.append(v)
                }
            case 41, 62, 93, 123, 125: p += 1; return next(depth)
            default:
                let s = p
                while p < end, !Self.space(d[p]), !Self.delimiter(d[p]) { p += 1 }
                let c0 = d[s]
                if (c0 >= 48 && c0 <= 57) || c0 == 43 || c0 == 45 || c0 == 46, let v = number(s, p) { return .num(v) }
                let w = String(decoding: d[s..<p], as: UTF8.self)
                switch w { case "true": return .bool(true); case "false": return .bool(false); case "null": return .null; default: return .op(w) }
            }
        }
        /// An object, joining «12 0 R» into a reference.
        mutating func value(_ depth: Int = 0) -> Obj? {
            guard let a = next(depth) else { return nil }
            guard case .num(let n) = a, n >= 0, n == n.rounded(), n < 1e8 else { return a }
            let keep = p; skip()
            guard p < end, d[p] >= 48, d[p] <= 57, case .num(let g)? = next(depth), g < 65536 else { p = keep; return a }
            skip()
            if p < end, d[p] == 82, p + 1 == end || Self.space(d[p + 1]) || Self.delimiter(d[p + 1]) { p += 1; return .ref(Int(n)) }
            p = keep; return a
        }
        private func number(_ a: Int, _ b: Int) -> Double? {
            var neg = false, v = 0.0, f = 0.0, any = false
            for c in d[a..<b] {
                switch c {
                case 45: if any { return neg ? -v : v }; neg = true
                case 43: break
                case 46: if f > 0 { return neg ? -v : v }; f = 1
                case 48...57: any = true; if f > 0 { f /= 10; v += Double(c - 48) * f } else { v = v * 10 + Double(c - 48) }
                default: return any ? (neg ? -v : v) : nil
                }
            }
            return any || f > 0 || neg ? (neg ? -v : v) : nil
        }
        private mutating func literal() -> [UInt8] {
            p += 1; var o = [UInt8](), level = 1
            while p < end {
                let c = d[p]; p += 1
                switch c {
                case 40: level += 1; o.append(c)
                case 41: level -= 1; if level == 0 { return o }; o.append(c)
                case 92:
                    guard p < end else { return o }
                    let e = d[p]; p += 1
                    switch e {
                    case 110: o.append(10); case 114: o.append(13); case 116: o.append(9); case 98: o.append(8); case 102: o.append(12)
                    case 13: if p < end, d[p] == 10 { p += 1 }
                    case 10: break
                    case 48...55:
                        var v = Int(e - 48), n = 1
                        while n < 3, p < end, d[p] >= 48, d[p] <= 55 { v = v * 8 + Int(d[p] - 48); p += 1; n += 1 }
                        o.append(UInt8(truncatingIfNeeded: v))
                    default: o.append(e)
                    }
                default: o.append(c)
                }
            }
            return o
        }
    }

    let d: [UInt8]
    private var objects: [Int: Obj] = [:], trailer: [String: Obj] = [:]
    private var budget = 300_000_000
    var encrypted: Bool { trailer["Encrypt"] != nil }

    init(_ data: Data) throws {
        d = [UInt8](data)
        guard d.count > 20, find("%PDF-", from: 0, to: min(d.count, 2048)) != nil else { throw ImportError.unreadable }
        scan()
    }

    func find(_ w: String, from: Int, to: Int? = nil) -> Int? {
        let w = Array(w.utf8), end = (to ?? d.count) - w.count
        guard from >= 0, from <= end else { return nil }
        return d.withUnsafeBufferPointer { b in
            var i = from
            while i <= end { if b[i] == w[0] { var k = 1; while k < w.count, b[i + k] == w[k] { k += 1 }; if k == w.count { return i } }; i += 1 }
            return nil
        }
    }

    /// Reads every object in file order, so damaged or missing indexes don't matter and later versions of an object win.
    private func scan() {
        var p = 0
        while let o = find("obj", from: p) {
            p = o + 3
            // «12 0 obj», read backwards from the keyword.
            var i = o - 1
            func back(_ f: (UInt8) -> Bool) -> Range<Int> { let e = i + 1; while i >= 0, f(d[i]) { i -= 1 }; return (i + 1)..<e }
            let digit: (UInt8) -> Bool = { $0 >= 48 && $0 <= 57 }
            _ = back(Lexer.space); let g = back(digit), s = back(Lexer.space), n = back(digit)
            guard !g.isEmpty, !s.isEmpty, !n.isEmpty, n.count < 9, let num = Int(String(decoding: d[n], as: UTF8.self)) else { continue }
            var lx = Lexer(d, o + 3)
            guard let v = lx.value() else { continue }
            p = max(p, lx.p)
            guard case .dict(let dict) = v else { objects[num] = v; continue }
            lx.skip()
            guard lx.p + 6 <= d.count, d[lx.p] == 115, find("stream", from: lx.p, to: lx.p + 6) != nil else { objects[num] = v; continue }
            var a = lx.p + 6
            if a < d.count, d[a] == 13 { a += 1 }
            if a < d.count, d[a] == 10 { a += 1 }
            var b = -1
            if let l = dict["Length"]?.int, l >= 0, a + l <= d.count, let e = find("endstream", from: a + l, to: min(d.count, a + l + 32)) { b = a + l; p = e + 9 }
            if b < 0 { b = find("endstream", from: a) ?? d.count; p = min(d.count, b + 9) }
            let st = Obj.stream(dict, a..<b)
            objects[num] = st
            switch dict["Type"]?.name {
            case "XRef": merge(dict)
            case "ObjStm":
                guard let n = dict["N"]?.int, let first = dict["First"]?.int, let body = data(st) else { continue }
                var h = Lexer(body, 0, first)
                for _ in 0..<max(0, min(n, 100_000)) {
                    guard let k = h.next()?.int, let off = h.next()?.int, off >= 0, first + off < body.count else { break }
                    var x = Lexer(body, first + off); if let v = x.value() { objects[k] = v }
                }
            default: break
            }
        }
        p = 0
        while let t = find("trailer", from: p) { p = t + 7; var lx = Lexer(d, p); if case .dict(let x)? = lx.value() { merge(x) } }
    }
    private func merge(_ t: [String: Obj]) { for (k, v) in t where k == "Root" || k == "Encrypt" { trailer[k] = v } }

    func get(_ o: Obj?) -> Obj {
        var o = o ?? .null, n = 0
        while case .ref(let i) = o { n += 1; if objects[i] == nil, i > 0 { dangling = true }; o = n > 20 ? .null : objects[i] ?? .null }
        return o
    }
    func dict(_ o: Obj?) -> [String: Obj] { get(o).dict ?? [:] }
    func arr(_ o: Obj?) -> [Obj] { if case .arr(let a) = get(o) { return a }; return [] }
    func nums(_ o: Obj?) -> [Double] { arr(o).map { get($0).num ?? 0 } }

    func data(_ o: Obj?) -> [UInt8]? {
        guard case .stream(let dict, let r) = get(o) else { return nil }
        var b = Array(d[r])
        let f = get(dict["Filter"] ?? dict["F"]), parms = get(dict["DecodeParms"] ?? dict["DP"])
        let names: [String] = f.name.map { [$0] } ?? arr(f).compactMap { get($0).name }
        for (i, n) in names.enumerated() {
            let q: [String: Obj]; if case .arr(let a) = parms { q = i < a.count ? self.dict(a[i]) : [:] } else { q = parms.dict ?? [:] }
            switch n {
            case "FlateDecode", "Fl":
                guard b.count > 2 else { return [] }
                // A cut-off stream still gives what it holds.
                let zlib = b[0] & 15 == 8 && (Int(b[0]) << 8 | Int(b[1])) % 31 == 0
                b = Zip.inflatePartly(zlib ? Array(b[2...]) : b, limit: min(budget, 120_000_000)); budget -= b.count
                guard budget > 0 else { return nil }
                b = unpredict(b, q)
            case "LZWDecode", "LZW": b = unpredict(lzw(b, early: get(q["EarlyChange"]).int ?? 1), q)
            case "ASCIIHexDecode", "AHx": var l = Lexer([60] + b + [62]); if case .str(let s)? = l.next() { b = s }
            case "ASCII85Decode", "A85": b = a85(b)
            case "Crypt": break
            default: return nil
            }
        }
        return b
    }
    private func unpredict(_ b: [UInt8], _ q: [String: Obj]) -> [UInt8] {
        guard let p = get(q["Predictor"]).int, p > 1 else { return b }
        let bpp = max(1, (get(q["Colors"]).int ?? 1) * (get(q["BitsPerComponent"]).int ?? 8) / 8), row = max(1, min(100_000, (get(q["Columns"]).int ?? 1))) * bpp
        guard p >= 10, bpp < 64 else { return b }
        var out = [UInt8](), prev = [UInt8](repeating: 0, count: row), i = 0
        out.reserveCapacity(b.count)
        while i < b.count {
            let t = b[i]; i += 1
            var cur = Array(b[i..<min(b.count, i + row)]); i += row
            if cur.count < row { cur += [UInt8](repeating: 0, count: row - cur.count) }
            for k in 0..<row {
                let l = k >= bpp ? Int(cur[k - bpp]) : 0, u = Int(prev[k]), c = k >= bpp ? Int(prev[k - bpp]) : 0
                let add: Int
                switch t {
                case 1: add = l
                case 2: add = u
                case 3: add = (l + u) / 2
                case 4: let e = l + u - c, a = abs(e - l), bb = abs(e - u), cc = abs(e - c); add = a <= bb && a <= cc ? l : bb <= cc ? u : c
                default: add = 0
                }
                cur[k] = UInt8(truncatingIfNeeded: Int(cur[k]) + add)
            }
            out += cur; prev = cur
        }
        return out
    }
    private func a85(_ b: [UInt8]) -> [UInt8] {
        var o = [UInt8](), t = [UInt32]()
        func flush(_ n: Int) { let v = t.reduce(UInt32(0)) { $0 &* 85 &+ $1 }; for i in 0..<n { o.append(UInt8(truncatingIfNeeded: v >> UInt32(24 - 8 * i))) }; t = [] }
        for c in b {
            if c == 126 { break }
            if c == 122, t.isEmpty { o += [0, 0, 0, 0] } else if c >= 33, c <= 117 { t.append(UInt32(c - 33)); if t.count == 5 { flush(4) } }
        }
        if t.count > 1 { let n = t.count - 1; while t.count < 5 { t.append(84) }; flush(n) }
        return o
    }
    private func lzw(_ b: [UInt8], early: Int) -> [UInt8] {
        var out = [UInt8](), table = [[UInt8]](), w = 9, buf = 0, n = 0, prev: [UInt8]?
        func reset() { table = (0..<256).map { [UInt8($0)] } + [[], []]; w = 9; prev = nil }
        reset()
        for x in b {
            buf = (buf << 8 | Int(x)) & 0xFFFFFF; n += 8
            guard n >= w else { continue }
            let c = buf >> (n - w) & ((1 << w) - 1); n -= w
            if c == 256 { reset(); continue }
            if c == 257 { break }
            let e: [UInt8]
            if c < table.count { e = table[c] } else if let p = prev { e = p + [p[0]] } else { break }
            out += e; if let p = prev, table.count < 4096, let f = e.first { table.append(p + [f]) }
            prev = e; w = table.count + early >= 2048 ? 12 : table.count + early >= 1024 ? 11 : table.count + early >= 512 ? 10 : 9
            if out.count > 60_000_000 { break }
        }
        return out
    }

    /// Pages the file promises but no longer holds, as when a download was cut short.
    private(set) var missing = 0
    /// Cut short: the end is gone and something the pages use went with it.
    var incomplete: Bool { missing > 0 || (dangling && find("startxref", from: max(0, d.count - 2048)) == nil) }
    private var dangling = false
    struct Page { var resources: [String: Obj], box: [Double], rotate: Int, content: [UInt8] }
    func pages() -> [Page] {
        var out: [Page] = [], seen = Set<Int>()
        func walk(_ o: Obj?, _ up: [String: Obj], _ depth: Int) {
            if case .ref(let i)? = o, !seen.insert(i).inserted { return }
            guard depth < 60, out.count < 3000 else { return }
            var n = dict(o); for k in ["Resources", "MediaBox", "CropBox", "Rotate"] where n[k] == nil { n[k] = up[k] }
            if n["Kids"] != nil { for k in arr(n["Kids"]) { walk(k, n, depth + 1) }; return }
            guard n["Contents"] != nil || get(n["Type"]).name == "Page" else { return }
            var b = nums(n["MediaBox"]); if b.count != 4 || abs(b[2] - b[0]) < 10 || abs(b[3] - b[1]) < 10 { b = [0, 0, 612, 792] }
            let c = get(n["Contents"]), body: [UInt8]
            if n["Contents"] != nil, case .null = c { missing += 1 }
            if case .arr(let a) = c { body = Array(a.map { data($0) ?? [] }.joined(separator: [10])) } else { body = data(c) ?? [] }
            let r = (((get(n["Rotate"]).int ?? 0) % 360) + 360) % 360
            out.append(Page(resources: dict(n["Resources"]), box: [min(b[0], b[2]), min(b[1], b[3]), max(b[0], b[2]), max(b[1], b[3])], rotate: r, content: body))
        }
        let root = dict(trailer["Root"])["Pages"]
        walk(root, [:], 0)
        missing += max(0, (get(dict(root)["Count"]).int ?? 0) - max(out.count, 0))
        if out.isEmpty { for k in objects.keys.sorted() where get(objects[k]).dict?["Type"].map({ get($0).name == "Page" }) ?? false { walk(.ref(k), [:], 0) } }
        return out
    }
}
