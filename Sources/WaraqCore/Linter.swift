import Foundation

public struct Issue: Equatable {
    public enum Severity: Int { case error, warning, note }
    public enum Rule: String, CaseIterable {
        case headingPrefix, headingLocation, headingTime, headingForm, unknownTime
        case emptyCue, orphanSpeech, unusedHeading, parenthesisForm, longParenthetical
        case missingContinued, staleContinued, extensionTerm, nameSpelling, notIntroduced
        case longAction, latinPunctuation, doubleSpace, opening, ending
    }
    public let rule: Rule
    public let severity: Severity
    public let block: Int
    public let ar: String
    public let en: String
    /// The corrected text for the block, when the fix is certain.
    public let fix: String?
}

/// Checks a script against the standard. Never edits; it proposes.
public enum Linter {
    public static func check(_ script: Script) -> [Issue] {
        let b = script.blocks
        var out: [Issue] = []
        func add(_ r: Issue.Rule, _ s: Issue.Severity, _ i: Int, _ ar: String, _ en: String, fix: String? = nil) {
            out.append(Issue(rule: r, severity: s, block: i, ar: ar, en: en, fix: fix))
        }

        // The most common spelling of each name wins.
        var spellings: [String: [String: Int]] = [:]
        for x in b where x.kind == .character {
            let n = Cue(x.text).name
            if !n.isEmpty { spellings[ArabicText.key(n), default: [:]][n, default: 0] += 1 }
        }
        func preferred(_ name: String) -> String {
            guard let s = spellings[ArabicText.key(name)] else { return name }
            return s.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.first!.key
        }

        var described = "", met = Set<String>()
        for (i, x) in b.enumerated() {
            let t = x.text.trimmingCharacters(in: .whitespacesAndNewlines)
            if t.isEmpty { continue }
            switch x.kind {
            case .scene:
                if let h = SceneHeading.parse(t) {
                    if h.location.isEmpty { add(.headingLocation, .error, i, "عنوان المشهد بلا مكان", "Scene heading has no location") }
                    if h.time.isEmpty { add(.headingTime, .error, i, "عنوان المشهد بلا وقت: أضف «- نهار» أو «- ليل»", "Scene heading has no time of day") }
                    else if !h.hasStandardTime {
                        add(.unknownTime, .note, i, "«\(h.time)» ليس وقتًا معياريًا. فريق الإنتاج يحتاج نهارًا أو ليلًا للجدولة", "“\(h.time)” isn't a standard time. Production schedules by day or night")
                    }
                    if !h.location.isEmpty, !h.time.isEmpty, h.standard != t {
                        add(.headingForm, .warning, i, "الصيغة المعيارية: \(h.standard)", "Standard form: \(h.standard)", fix: h.standard)
                    }
                } else {
                    add(.headingPrefix, .error, i, "يبدأ عنوان المشهد بكلمة «داخلي» أو «خارجي»", "A scene heading starts with داخلي or خارجي")
                }
                if i + 1 >= b.count || b[i + 1].kind == .scene {
                    add(.unusedHeading, .warning, i, "مشهد بلا محتوى", "Scene has nothing in it")
                }
            case .character:
                let c = Cue(t), name = preferred(c.name)
                if i + 1 >= b.count || !(b[i + 1].kind == .dialogue || b[i + 1].kind == .parenthetical) {
                    add(.emptyCue, .error, i, "اسم شخصية بلا حوار بعده", "Character cue with no dialogue after it")
                }
                if name != c.name {
                    add(.nameSpelling, .warning, i, "كُتب الاسم «\(name)» في مواضع أخرى", "This name is spelled “\(name)” elsewhere",
                        fix: Cue(name: name, extensions: c.extensions).text)
                } else {
                    let want = Continuity.shouldContinue(b, at: i)
                    if want && !c.isContinued {
                        add(.missingContinued, .warning, i, "الشخصية نفسها تواصل الكلام: أضف «(تابع)»", "Same character keeps speaking: add (تابع)", fix: c.continued(true).text)
                    } else if !want && c.isContinued {
                        add(.staleContinued, .warning, i, "«(تابع)» زائدة: المتكلم السابق في المشهد شخصية أخرى", "(تابع) isn't needed: someone else spoke last in this scene", fix: c.continued(false).text)
                    } else if c.text != t {
                        add(.extensionTerm, .warning, i, "الصيغة المعيارية: \(c.text)", "Standard form: \(c.text)", fix: c.text)
                    }
                }
                let k = ArabicText.key(c.name)
                if !k.isEmpty, met.insert(k).inserted, !described.contains(k), !c.extensions.contains("تعليق صوتي"), !c.extensions.contains("خارج الكادر") {
                    add(.notIntroduced, .note, i, "تتكلم «\(c.name)» قبل أن يقدّمها الوصف. قدّمها باسمها وعمرها عند ظهورها", "“\(c.name)” speaks before the action introduces them by name and age")
                }
            case .dialogue, .parenthetical:
                if i == 0 || !b[i - 1].kind.isSpeech {
                    add(.orphanSpeech, .error, i, "حوار بلا اسم شخصية فوقه", "Dialogue with no character cue above it")
                }
                if x.kind == .parenthetical {
                    if !(t.hasPrefix("(") && t.hasSuffix(")")) {
                        add(.parenthesisForm, .warning, i, "توضع إشارة الأداء بين قوسين", "A parenthetical goes in parentheses",
                            fix: "(" + t.trimmingCharacters(in: CharacterSet(charactersIn: "() ")) + ")")
                    }
                    if ArabicText.words(t) > 6 {
                        add(.longParenthetical, .note, i, "إشارة أداء طويلة. انقلها إلى الوصف", "Long parenthetical. Move it to action")
                    }
                }
            case .action:
                described += " " + ArabicText.key(t)
                // About four lines at the standard width.
                if t.count > 330 { add(.longAction, .note, i, "فقرة وصف أطول من أربعة أسطر. قسّمها", "Action runs past four lines. Split it") }
            default: break
            }
            if let f = punctuation(t) {
                add(.latinPunctuation, .warning, i, "علامات ترقيم لاتينية في نص عربي", "Latin punctuation in Arabic text", fix: f)
            } else if t.contains("  ") {
                add(.doubleSpace, .note, i, "مسافات متكررة", "Repeated spaces", fix: t.replacingOccurrences(of: " {2,}", with: " ", options: .regularExpression))
            }
        }
        let real = b.indices.filter { !b[$0].text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        if let f = real.first, script.sceneRanges.count > 1 {
            if b[f].kind != .transition { add(.opening, .note, f, "يُفتتح السيناريو عادة بـ«ظهور تدريجي:»", "Scripts usually open with ظهور تدريجي:") }
            if let l = real.last, !(b[l].kind == .centered && Vocabulary.isEnd(b[l].text)) {
                add(.ending, .note, l, "يُختتم السيناريو بكلمة «النهاية» في الوسط", "Scripts end with النهاية, centred")
            }
        }
        return out
    }

    /// Arabic comma, semicolon and question mark, but only next to Arabic letters.
    static func punctuation(_ s: String) -> String? {
        let map: [Character: Character] = [",": "،", ";": "؛", "?": "؟"]
        var a = Array(s), changed = false
        for i in a.indices {
            guard let m = map[a[i]] else { continue }
            let before = a[..<i].last(where: { !$0.isWhitespace && !$0.isPunctuation })
            if let c = before, ArabicText.hasArabic(String(c)), !c.isNumber { a[i] = m; changed = true }
        }
        return changed ? String(a) : nil
    }

    /// Applies every certain fix. Fixes can reveal others (a corrected name may need «(تابع)»), so it repeats.
    public static func applyFixes(_ script: Script) -> (script: Script, count: Int) {
        var s = script, count = 0
        for _ in 0..<5 {
            var done = Set<Int>()
            for i in check(s) { if let f = i.fix, done.insert(i.block).inserted { s.blocks[i.block].text = f; count += 1 } }
            if done.isEmpty { break }
        }
        return (s, count)
    }
}

public struct CharacterStats: Equatable {
    public let name: String
    public let speeches: Int, words: Int, scenes: Int
}
/// What the script is made of, for the statistics panel.
public struct Overview: Equatable {
    public var scenes = 0, interior = 0, exterior = 0, day = 0, night = 0, otherTime = 0
    public var words = 0, dialogueWords = 0, actionWords = 0
    public init() {}
}
public enum Report {
    public static func overview(_ s: Script) -> Overview {
        var o = Overview()
        for b in s.blocks {
            let n = ArabicText.words(b.text); o.words += n
            switch b.kind {
            case .dialogue: o.dialogueWords += n
            case .action: o.actionWords += n
            case .scene:
                o.scenes += 1
                guard let h = SceneHeading.parse(b.text) else { continue }
                if h.prefix.hasPrefix(Vocabulary.interior) { o.interior += 1 } else { o.exterior += 1 }
                switch DayPart(h.time) { case .day: o.day += 1; case .night: o.night += 1; default: o.otherTime += 1 }
            default: break
            }
        }
        return o
    }
    public static func characters(_ s: Script) -> [CharacterStats] {
        var speeches: [String: Int] = [:], words: [String: Int] = [:], scenes: [String: Set<Int>] = [:], names: [String: String] = [:]
        var who = "", scene = 0
        for b in s.blocks {
            switch b.kind {
            case .scene: scene += 1; who = ""
            case .character:
                let n = Cue(b.text).name; who = ArabicText.key(n)
                guard !who.isEmpty else { continue }
                if names[who] == nil { names[who] = n }
                speeches[who, default: 0] += 1; scenes[who, default: []].insert(scene)
            case .dialogue: if !who.isEmpty { words[who, default: 0] += ArabicText.words(b.text) }
            default: break
            }
        }
        return names.map { CharacterStats(name: $1, speeches: speeches[$0] ?? 0, words: words[$0] ?? 0, scenes: scenes[$0]?.count ?? 0) }
            .sorted { $0.words != $1.words ? $0.words > $1.words : $0.name < $1.name }
    }
    public static func locations(_ s: Script) -> [String] {
        var seen = Set<String>()
        return s.blocks.compactMap { $0.kind == .scene ? SceneHeading.parse($0.text)?.location : nil }
            .filter { !$0.isEmpty && seen.insert(ArabicText.key($0)).inserted }
    }
}
