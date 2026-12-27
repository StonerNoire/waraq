import Foundation

/// A bold, underlined or struck-out stretch of one block. Offsets count UTF-16 units, as text views and browsers do.
public struct Emphasis: Codable, Equatable {
    public var start: Int, length: Int
    public var bold: Bool, underline: Bool, strike: Bool
    public var end: Int { start &+ length }
    public init(start: Int, length: Int, bold: Bool = false, underline: Bool = false, strike: Bool = false) {
        self.start = start; self.length = length; self.bold = bold; self.underline = underline; self.strike = strike
    }

    /// In order, inside the text, without overlaps or neighbours that say the same thing. nil when nothing is left.
    public static func tidy(_ e: [Emphasis]?, length n: Int) -> [Emphasis]? {
        guard let e = e, !e.isEmpty, n > 0 else { return nil }
        var cuts = Set([0, n])
        for x in e { cuts.insert(min(max(0, x.start), n)); cuts.insert(min(max(0, x.end), n)) }
        let c = cuts.sorted()
        var out: [Emphasis] = []
        for (a, b) in zip(c, c.dropFirst()) {
            let over = e.filter { $0.start <= a && $0.end >= b }
            let bold = over.contains { $0.bold }, line = over.contains { $0.underline }, strike = over.contains { $0.strike }
            guard bold || line || strike else { continue }
            if let l = out.last, l.end == a, l.bold == bold, l.underline == line, l.strike == strike { out[out.count - 1].length += b - a } else { out.append(Emphasis(start: a, length: b - a, bold: bold, underline: line, strike: strike)) }
        }
        return out.isEmpty ? nil : out
    }
}

public extension Block {
    /// The text cut wherever its emphasis changes, covering all of it in order.
    var runs: [(text: String, bold: Bool, underline: Bool, strike: Bool)] {
        let u = Array(text.utf16)
        guard let e = Emphasis.tidy(emphasis, length: u.count) else { return [(text, false, false, false)] }
        var o: [(String, Bool, Bool, Bool)] = [], at = 0
        func add(_ end: Int, _ b: Bool, _ l: Bool, _ s: Bool) {
            // Never between the two halves of one character, such as an emoji.
            let end = end < u.count && UTF16.isTrailSurrogate(u[end]) ? end + 1 : end
            if end > at { o.append((String(decoding: u[at..<end], as: UTF16.self), b, l, s)); at = end }
        }
        for x in e { add(x.start, false, false, false); add(x.end, x.bold, x.underline, x.strike) }
        add(u.count, false, false, false)
        return o
    }
}

/// Carries emphasis through text clean-up as private-use marks, which are taken out again at the end.
enum Marked {
    static let boldOn: Character = "\u{E100}", boldOff: Character = "\u{E101}", lineOn: Character = "\u{E102}", lineOff: Character = "\u{E103}", strikeOn: Character = "\u{E104}", strikeOff: Character = "\u{E105}"
    static func wrap(_ t: String, bold: Bool, underline: Bool, strike: Bool = false) -> String {
        guard bold || underline || strike, !t.isEmpty else { return t }
        return (bold ? String(boldOn) : "") + (underline ? String(lineOn) : "") + (strike ? String(strikeOn) : "") + t + (strike ? String(strikeOff) : "") + (underline ? String(lineOff) : "") + (bold ? String(boldOff) : "")
    }
    static func strip(_ t: String) -> String { String(String.UnicodeScalarView(t.unicodeScalars.filter { !(0xE100...0xE105).contains($0.value) })) }
    static func read(_ t: String) -> (text: String, emphasis: [Emphasis]?) {
        var out = String.UnicodeScalarView(), at = 0, bold = false, line = false, strike = false, e: [Emphasis] = []
        for c in t.unicodeScalars {
            switch c.value {
            case 0xE100: bold = true
            case 0xE101: bold = false
            case 0xE102: line = true
            case 0xE103: line = false
            case 0xE104: strike = true
            case 0xE105: strike = false
            default:
                let n = c.value > 0xFFFF ? 2 : 1
                if bold || line || strike { e.append(Emphasis(start: at, length: n, bold: bold, underline: line, strike: strike)) }
                out.append(c); at += n
            }
        }
        return (String(out), Emphasis.tidy(e, length: at))
    }
}
