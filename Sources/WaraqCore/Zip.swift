import Foundation

/// The small part of ZIP that .docx needs. Foundation has no public ZIP API.
enum Zip {
    struct Failure: Error {}

    static func read(_ data: Data) throws -> [String: Data] {
        let d = [UInt8](data)
        func u16(_ i: Int) throws -> Int { guard i >= 0, i + 2 <= d.count else { throw Failure() }; return Int(d[i]) | Int(d[i + 1]) << 8 }
        func u32(_ i: Int) throws -> Int {
            // Nothing here is near 1 GB, and larger numbers would overflow where Int has 32 bits.
            let hi = try u16(i + 2); guard hi < 0x4000 else { throw Failure() }
            return try u16(i) | hi << 16
        }
        guard d.count >= 22 else { throw Failure() }
        var e = d.count - 22
        while !(d[e] == 0x50 && d[e + 1] == 0x4b && d[e + 2] == 5 && d[e + 3] == 6) { e -= 1; if e < 0 || e < d.count - 66000 { throw Failure() } }
        var p = try u32(e + 16), out: [String: Data] = [:]
        for _ in 0..<(try u16(e + 10)) {
            guard try u32(p) == 0x02014b50 else { throw Failure() }
            let method = try u16(p + 10), csize = try u32(p + 20), usize = try u32(p + 24)
            let nl = try u16(p + 28), xl = try u16(p + 30), cl = try u16(p + 32), off = try u32(p + 42)
            guard p + 46 + nl <= d.count else { throw Failure() }
            let name = String(decoding: d[(p + 46)..<(p + 46 + nl)], as: UTF8.self)
            let start = off + 30 + (try u16(off + 26)) + (try u16(off + 28))
            guard start + csize <= d.count else { throw Failure() }
            let body = d[start..<(start + csize)]
            // Refuse absurd sizes rather than exhausting memory on a crafted file.
            guard usize < 200_000_000 else { throw Failure() }
            switch method {
            case 0: out[name] = Data(body)
            case 8 where name.hasSuffix(".xml") || name.hasSuffix(".rels"): out[name] = Data(try inflate(Array(body), limit: usize))
            default: break
            }
            p += 46 + nl + xl + cl
        }
        return out
    }

    static func write(_ files: [(String, Data)]) -> Data {
        var out = Data(), dir = Data()
        func p16(_ v: Int, _ d: inout Data) { d.append(UInt8(v & 255)); d.append(UInt8(v >> 8 & 255)) }
        func p32(_ v: Int, _ d: inout Data) { p16(v & 0xFFFF, &d); p16(v >> 16 & 0xFFFF, &d) }
        for (name, body) in files {
            let off = out.count, crc = Int(truncatingIfNeeded: crc32(body)), n = Data(name.utf8)
            func common(_ d: inout Data) {
                p16(20, &d); p16(0x0800, &d); p16(0, &d); p16(0, &d); p16(0x5A21, &d)
                p32(crc, &d); p32(body.count, &d); p32(body.count, &d); p16(n.count, &d); p16(0, &d)
            }
            p32(0x04034b50, &out); common(&out); out.append(n); out.append(body)
            p32(0x02014b50, &dir); p16(20, &dir); common(&dir)
            p16(0, &dir); p16(0, &dir); p16(0, &dir); p32(0, &dir); p32(off, &dir); dir.append(n)
        }
        let start = out.count
        out.append(dir)
        p32(0x06054b50, &out); p16(0, &out); p16(0, &out); p16(files.count, &out); p16(files.count, &out)
        p32(dir.count, &out); p32(start, &out); p16(0, &out)
        return out
    }

    private static let table: [UInt32] = (0..<256).map { i in
        (0..<8).reduce(UInt32(i)) { c, _ in c & 1 == 1 ? 0xEDB88320 ^ (c >> 1) : c >> 1 }
    }
    static func crc32(_ d: Data) -> UInt32 { ~d.reduce(~UInt32(0)) { table[Int(($0 ^ UInt32($1)) & 255)] ^ ($0 >> 8) } }

    /// RFC 1951.
    static func inflate(_ s: [UInt8], limit: Int) throws -> [UInt8] {
        var out = [UInt8](); out.reserveCapacity(min(limit, 4_000_000)); try inflate(s, limit: limit, into: &out); return out
    }
    /// Whatever could be read before the data ran out or went wrong.
    static func inflatePartly(_ s: [UInt8], limit: Int) -> [UInt8] {
        var out = [UInt8](); out.reserveCapacity(min(limit, s.count * 4)); try? inflate(s, limit: limit, into: &out); return out
    }
    private static func inflate(_ s: [UInt8], limit: Int, into out: inout [UInt8]) throws {
        var pos = 0, bit = 0, buf = 0
        func bits(_ n: Int) throws -> Int {
            while bit < n { guard pos < s.count else { throw Failure() }; buf |= Int(s[pos]) << bit; pos += 1; bit += 8 }
            let v = buf & ((1 << n) - 1); buf >>= n; bit -= n; return v
        }
        struct Huff { var count = [Int](repeating: 0, count: 16), sym = [Int]() }
        func build(_ l: [Int]) -> Huff {
            var h = Huff(); for x in l { h.count[x] += 1 }; h.count[0] = 0
            var o = [Int](repeating: 0, count: 17); for i in 1..<16 { o[i + 1] = o[i] + h.count[i] }
            h.sym = [Int](repeating: 0, count: l.count)
            for (i, x) in l.enumerated() where x > 0 { h.sym[o[x]] = i; o[x] += 1 }
            return h
        }
        func decode(_ h: Huff) throws -> Int {
            var code = 0, first = 0, idx = 0
            for l in 1..<16 {
                code |= try bits(1); let c = h.count[l]
                if code - c < first { return h.sym[idx + code - first] }
                idx += c; first = (first + c) << 1; code <<= 1
            }
            throw Failure()
        }
        let lb = [3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258]
        let le = [0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0]
        let db = [1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577]
        let de = [0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13]
        var last = false
        while !last {
            last = try bits(1) == 1
            switch try bits(2) {
            case 0:
                bit = 0; buf = 0
                guard pos + 4 <= s.count else { throw Failure() }
                let n = Int(s[pos]) | Int(s[pos + 1]) << 8; pos += 4
                guard pos + n <= s.count, out.count + n <= limit else { throw Failure() }
                out += s[pos..<(pos + n)]; pos += n
            case let t where t < 3:
                let ll: Huff, dd: Huff
                if t == 1 {
                    ll = build((0..<288).map { $0 < 144 ? 8 : $0 < 256 ? 9 : $0 < 280 ? 7 : 8 }); dd = build([Int](repeating: 5, count: 30))
                } else {
                    let hl = try bits(5) + 257, hd = try bits(5) + 1, hc = try bits(4) + 4
                    var cl = [Int](repeating: 0, count: 19)
                    for i in 0..<hc { cl[[16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15][i]] = try bits(3) }
                    let ch = build(cl); var l = [Int]()
                    while l.count < hl + hd {
                        let y = try decode(ch)
                        switch y {
                        case 16: guard let p = l.last else { throw Failure() }; l += [Int](repeating: p, count: 3 + (try bits(2)))
                        case 17: l += [Int](repeating: 0, count: 3 + (try bits(3)))
                        case 18: l += [Int](repeating: 0, count: 11 + (try bits(7)))
                        default: l.append(y)
                        }
                    }
                    ll = build(Array(l[..<hl])); dd = build(Array(l[hl..<(hl + hd)]))
                }
                while true {
                    let y = try decode(ll)
                    if y < 256 { guard out.count < limit else { throw Failure() }; out.append(UInt8(y)); continue }
                    if y == 256 { break }
                    guard y - 257 < 29 else { throw Failure() }
                    let n = lb[y - 257] + (try bits(le[y - 257]))
                    let k = try decode(dd); guard k < 30 else { throw Failure() }
                    let dist = db[k] + (try bits(de[k]))
                    guard dist <= out.count, out.count + n <= limit else { throw Failure() }
                    for _ in 0..<n { out.append(out[out.count - dist]) }
                }
            default: throw Failure()
            }
        }
    }
}

func xmlEscape(_ s: String) -> String {
    // Character by character, so that a sign with an accent on it is escaped too.
    var o = String.UnicodeScalarView()
    for u in s.unicodeScalars {
        switch u {
        case "&": o.append(contentsOf: "&amp;".unicodeScalars)
        case "<": o.append(contentsOf: "&lt;".unicodeScalars)
        case ">": o.append(contentsOf: "&gt;".unicodeScalars)
        case "\"": o.append(contentsOf: "&quot;".unicodeScalars)
        default: if u.value >= 32 && u.value != 0xFFFE && u.value != 0xFFFF || u == "\n" || u == "\t" { o.append(u) }
        }
    }
    return String(o)
}
