import Foundation

public struct Suggestion: Equatable {
    /// What the list shows.
    public let label: String
    /// The full text of the block once accepted.
    public let text: String
    /// Whether accepting it finishes the block, so Return can move on.
    public let finishes: Bool
}

/// Completes from the standard vocabulary and from what the writer has already used in this script.
public enum SmartType {
    public static func suggest(_ blocks: [Block], at index: Int, limit: Int = 7) -> [Suggestion] {
        guard blocks.indices.contains(index) else { return [] }
        let b = blocks[index], raw = b.text
        func match(_ options: [String], _ typed: String) -> [String] {
            let k = ArabicText.key(typed); var seen = Set<String>()
            let u = options.filter { !$0.isEmpty && seen.insert(ArabicText.key($0)).inserted }
            if k.isEmpty { return u }
            return u.filter { ArabicText.key($0).hasPrefix(k) } + u.filter { x in let y = ArabicText.key(x); return !y.hasPrefix(k) && y.contains(" " + k) }
        }
        var out: [Suggestion]
        switch b.kind {
        case .scene:
            if let dot = raw.range(of: ".") {
                let head = String(raw[..<dot.lowerBound]), rest = String(raw[dot.upperBound...])
                if let dash = rest.range(of: " - ", options: .backwards) {
                    let base = head + "." + rest[..<dash.lowerBound] + " - "
                    out = match(Vocabulary.times, String(rest[dash.upperBound...]).trimmingCharacters(in: .whitespaces)).map { Suggestion(label: $0, text: base + $0, finishes: true) }
                } else {
                    var used = blocks; used.remove(at: index)
                    let places = Report.locations(Script(blocks: used))
                    out = match(places, rest.trimmingCharacters(in: .whitespaces)).map { Suggestion(label: $0, text: head + ". " + $0 + " - ", finishes: false) }
                }
            } else {
                out = match(Vocabulary.prefixes, raw).map { Suggestion(label: $0, text: $0 + ". ", finishes: false) }
            }
        case .character:
            if let open = raw.lastIndex(of: "("), !raw[open...].contains(")") {
                let base = raw[..<open].trimmingCharacters(in: .whitespaces)
                out = match(Vocabulary.extensions, String(raw[raw.index(after: open)...])).map { Suggestion(label: $0, text: base + " (" + $0 + ")", finishes: true) }
            } else if raw.contains("(") { out = [] } else {
                out = match(names(blocks, before: index), raw).map { Suggestion(label: $0, text: $0, finishes: true) }
            }
        case .transition: out = match(Vocabulary.transitions, raw).map { Suggestion(label: $0, text: $0, finishes: true) }
        case .shot: out = match(Vocabulary.shots, raw).map { Suggestion(label: $0, text: $0, finishes: true) }
        default: out = []
        }
        out.removeAll { $0.text == raw || $0.text.trimmingCharacters(in: .whitespaces) == raw }
        return Array(out.prefix(limit))
    }

    /// The person most likely to speak next comes first: whoever spoke before the last speaker in this scene.
    static func names(_ blocks: [Block], before index: Int) -> [String] {
        var recent: [String] = [], i = index - 1
        while i >= 0, blocks[i].kind != .scene {
            if blocks[i].kind == .character { let n = Cue(blocks[i].text).name; if !recent.contains(n) { recent.append(n) } }
            i -= 1
        }
        if recent.count > 1 { recent.swapAt(0, 1) }
        var others = blocks; others.remove(at: index)
        return recent + Report.characters(Script(blocks: others)).map(\.name)
    }
}
