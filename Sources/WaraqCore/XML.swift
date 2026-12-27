import Foundation

/// A small XML reader, so that both apps read a file the same way and a damaged one is refused instead of bringing the app down.
/// It expands no entities of the file's own and opens nothing outside it.
class XMLReader {
    func start(_ name: String, _ a: [String: String]) {}
    func text(_ t: String) {}
    func end(_ name: String) {}

    /// False when the file is not well formed. `known` gives a namespace, by part of its address, the prefix the reader expects.
    final func read(_ data: Data, known: [(part: String, prefix: String)] = []) -> Bool {
        var d = [UInt8](data)
        if d.starts(with: [0xFF, 0xFE]) || d.starts(with: [0xFE, 0xFF]) { guard let s = String(data: data, encoding: .utf16) else { return false }; d = Array(s.utf8) }
        if d.starts(with: [0xEF, 0xBB, 0xBF]) { d.removeFirst(3) }
        var i = 0, open: [String] = [], prefixes: [String: String] = [:], seen = false
        let n = d.count
        func has(_ s: StaticString) -> Bool {
            let c = s.utf8CodeUnitCount
            return i + c <= n && s.withUTF8Buffer { b in (0..<c).allSatisfy { d[i + $0] == b[$0] } }
        }
        func skip(past s: StaticString) -> Bool { while i < n { if has(s) { i += s.utf8CodeUnitCount; return true }; i += 1 }; return false }
        func space(_ c: UInt8) -> Bool { c == 32 || c == 10 || c == 13 || c == 9 }
        func name() -> String? {
            let a = i
            while i < n, !space(d[i]), !"<>/='\"&".utf8.contains(d[i]) { i += 1 }
            return i > a ? String(decoding: d[a..<i], as: UTF8.self) : nil
        }
        func renamed(_ s: String) -> String {
            if prefixes.isEmpty { return s }
            guard let c = s.firstIndex(of: ":") else { return prefixes[""].map { $0 + ":" + s } ?? s }
            return prefixes[String(s[..<c])].map { $0 + s[c...] } ?? s
        }
        /// Text up to `stop`, with entities read.
        func value(until stop: UInt8) -> String? {
            var o: [UInt8] = []
            while i < n, d[i] != stop {
                let c = d[i]
                if c == 13 { if i + 1 >= n || d[i + 1] != 10 { o.append(10) }; i += 1; continue }
                if c == 60 { return nil }
                guard c == 38 else { o.append(c); i += 1; continue }
                guard let e = d[i..<min(n, i + 12)].firstIndex(of: 59) else { return nil }
                let k = String(decoding: d[(i + 1)..<e], as: UTF8.self); i = e + 1
                switch k {
                case "amp": o.append(38); case "lt": o.append(60); case "gt": o.append(62); case "quot": o.append(34); case "apos": o.append(39)
                default:
                    guard k.hasPrefix("#") else { return nil }
                    let v = k.hasPrefix("#x") ? UInt32(k.dropFirst(2), radix: 16) : UInt32(k.dropFirst())
                    guard let u = v.flatMap(Unicode.Scalar.init), u.value >= 32 || u == "\n" || u == "\t" || u == "\r" else { return nil }
                    o += Array(String(Character(u)).utf8)
                }
            }
            return String(decoding: o, as: UTF8.self)
        }
        while i < n {
            if d[i] != 60 {
                if open.isEmpty { guard space(d[i]) else { return false }; i += 1; continue }
                guard let t = value(until: 60) else { return false }
                text(t); continue
            }
            if has("<!--") { i += 4; guard skip(past: "-->") else { return false }; continue }
            if has("<![CDATA[") {
                i += 9; let a = i
                guard !open.isEmpty, skip(past: "]]>") else { return false }
                text(String(decoding: d[a..<(i - 3)], as: UTF8.self)); continue
            }
            if has("<?") { guard skip(past: "?>") else { return false }; continue }
            if has("<!") {
                guard open.isEmpty, !seen else { return false }
                var depth = 0
                while i < n { let c = d[i]; i += 1; if c == 91 { depth += 1 } else if c == 93 { depth -= 1 } else if c == 62, depth <= 0 { break } }
                continue
            }
            if has("</") {
                i += 2
                guard let e = name(), e == open.last else { return false }
                while i < n, space(d[i]) { i += 1 }
                guard i < n, d[i] == 62 else { return false }
                i += 1; open.removeLast(); end(renamed(e)); continue
            }
            i += 1
            guard let e = name(), !(open.isEmpty && seen), open.count < 512 else { return false }
            var a: [String: String] = [:], closed = false
            while true {
                while i < n, space(d[i]) { i += 1 }
                guard i < n else { return false }
                if d[i] == 62 { i += 1; break }
                if d[i] == 47 { guard i + 1 < n, d[i + 1] == 62 else { return false }; i += 2; closed = true; break }
                guard let k = name() else { return false }
                while i < n, space(d[i]) { i += 1 }
                guard i < n, d[i] == 61 else { return false }
                i += 1
                while i < n, space(d[i]) { i += 1 }
                guard i < n, d[i] == 34 || d[i] == 39 else { return false }
                let q = d[i]; i += 1
                guard let v = value(until: q), i < n, a[k] == nil else { return false }
                i += 1; a[k] = v
                if k.hasPrefix("xmlns"), let w = known.first(where: { v.contains($0.part) }) {
                    let p = String(k.dropFirst(6)); if p != w.prefix { prefixes[p] = w.prefix }
                }
            }
            seen = true
            if !prefixes.isEmpty { a = Dictionary(a.map { (renamed($0.key), $0.value) }, uniquingKeysWith: { x, _ in x }) }
            let m = renamed(e)
            start(m, a)
            if closed { end(m) } else { open.append(e) }
        }
        return seen && open.isEmpty
    }
}
