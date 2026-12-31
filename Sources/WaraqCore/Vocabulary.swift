import Foundation

/// The controlled vocabulary of the standard. One spelling for each idea.
public enum Vocabulary {
    public static let interior = "داخلي"
    public static let exterior = "خارجي"
    public static let prefixes = ["داخلي", "خارجي", "داخلي/خارجي", "خارجي/داخلي"]
    public static let times = ["نهار", "ليل", "فجر", "صباح", "ظهر", "عصر", "غروب", "مساء", "مستمر", "بعد قليل", "في الوقت نفسه"]
    public static let contd = "تابع"
    public static let more = "يتبع"
    /// voice-over, off-screen, on the phone, continued
    public static let extensions = ["تعليق صوتي", "خارج الكادر", "عبر الهاتف", "تابع"]
    public static let transitions = [
        "ظهور تدريجي:", "قطع إلى:", "قطع مفاجئ إلى:", "قطع متطابق إلى:", "مزج إلى:",
        "مسح إلى:", "تلاشي إلى أسود.", "اختفاء تدريجي.",
    ]
    public static let shots = ["لقطة قريبة", "لقطة واسعة", "لقطة تأسيسية", "من وجهة نظر", "إدراج", "مونتاج", "فلاش باك", "تداخل بين", "عودة إلى المشهد"]
    public static let theEnd = "النهاية"

    static let transitionWords = [
        "ظهور تدريجي", "اختفاء تدريجي", "قطع", "قطع إلى", "قطع مباشر", "قطع مفاجئ", "قطع مفاجئ إلى", "قطع متطابق",
        "قطع متطابق إلى", "قطع قافز", "مزج", "مزج إلى", "مسح", "مسح إلى", "تلاشي", "تلاشي إلى أسود", "تلاشي إلى أبيض",
        "ذوبان", "fade in", "fade out", "cut to", "dissolve to", "smash cut to", "match cut to",
    ].map(ArabicText.key)

    /// Synonyms writers bring from Word files, mapped to the standard term.
    static let extensionSynonyms: [String: String] = [
        "صوت من خارج المشهد": "تعليق صوتي", "ص.خ": "تعليق صوتي", "voice over": "تعليق صوتي", "v.o.": "تعليق صوتي", "vo": "تعليق صوتي",
        "خارج الشاشة": "خارج الكادر", "خ.ش": "خارج الكادر", "o.s.": "خارج الكادر", "os": "خارج الكادر", "o.c.": "خارج الكادر",
        "cont'd": "تابع", "cont’d": "تابع", "مستمر": "تابع", "يتابع": "تابع", "تتابع": "تابع",
    ]
    public static func standardExtension(_ s: String) -> String {
        let t = s.trimmingCharacters(in: .whitespaces)
        return extensionSynonyms[t.lowercased()] ?? t
    }

    public static func isTransition(_ s: String) -> Bool {
        let t = s.trimmingCharacters(in: CharacterSet(charactersIn: " \t-–—:.>"))
        return transitionWords.contains(ArabicText.key(t))
    }
    static func isClosing(_ s: String) -> Bool {
        let k = ArabicText.key(s)
        return k.hasPrefix(ArabicText.key("اختفاء")) || k.hasPrefix(ArabicText.key("تلاشي")) || k.hasPrefix("fade out")
    }
    public static func isShot(_ s: String) -> Bool {
        let k = ArabicText.key(s)
        guard k.count < 60, !k.hasSuffix(".") else { return false }
        return shots.contains { let w = ArabicText.key($0); return k == w || k.hasPrefix(w + " ") || k.hasPrefix(w + ":") }
    }
    public static func isEnd(_ s: String) -> Bool {
        ["النهايه", "تمت", "the end"].contains(ArabicText.key(s).trimmingCharacters(in: CharacterSet(charactersIn: " .-*")))
    }
}

public enum ArabicText {
    /// Folds the spellings Arabic writers mix freely (أ/ا, ى/ي, ة/ه, tashkeel, tatweel) so two names can be compared.
    public static func key(_ s: String) -> String {
        var out = String.UnicodeScalarView()
        for u in s.unicodeScalars {
            switch u.value {
            case 0x0610...0x061A, 0x064B...0x065F, 0x0670, 0x0640, 0x200C...0x200F, 0x202A...0x202E, 0x2066...0x2069: continue
            case 0x0622, 0x0623, 0x0625, 0x0671: out.append("\u{0627}")
            case 0x0649: out.append("\u{064A}")
            case 0x0629: out.append("\u{0647}")
            default: out.append(u)
            }
        }
        return String(out).lowercased().split(whereSeparator: { $0 == " " || $0 == "\t" || $0 == "\u{00A0}" }).joined(separator: " ")
    }
    public static func hasArabic(_ s: String) -> Bool {
        s.unicodeScalars.contains { (0x0600...0x06FF).contains($0.value) }
    }
    public static func words(_ s: String) -> Int {
        s.split(whereSeparator: { $0.isWhitespace }).filter { $0.contains(where: { $0.isLetter || $0.isNumber }) }.count
    }
}

/// «داخلي. مكتب سامي - نهار»
public struct SceneHeading: Equatable {
    public var prefix: String
    public var location: String
    public var time: String
    public init(prefix: String, location: String, time: String) { self.prefix = prefix; self.location = location; self.time = time }

    public var standard: String {
        prefix + "." + (location.isEmpty ? "" : " " + location) + (time.isEmpty ? "" : " - " + time)
    }
    public var hasStandardTime: Bool { Vocabulary.times.contains(time) }

    /// Understands the standard form and the usual variants: «مشهد 3 - ليل داخلي / شقة أحمد», «INT. HOUSE - DAY».
    public static func parse(_ raw: String) -> SceneHeading? {
        var s = raw.trimmingCharacters(in: .whitespaces)
        if let r = s.range(of: #"^(ال)?مشهد\s*[\(\[]?\s*[0-9٠-٩]+\s*[\)\]]?\s*[:.\-–—/،]*\s*"#, options: .regularExpression) { s.removeSubrange(r) }
        else if let r = s.range(of: #"^[0-9٠-٩]+\s*[:.\-–—/)]+\s*"#, options: .regularExpression) { s.removeSubrange(r) }
        let sep = #"\s*[.\-–—/|،:]*\s*"#
        let place = #"(داخلي\s*/\s*خارجي|خارجي\s*/\s*داخلي|داخلى|داخلي|خارجى|خارجي|int\.?\s*/\s*ext|i/e|int|ext)"#
        let timeWords = #"(نهارا|نهار|ليلا|ليل|فجر|صباحا|صباح|ظهر|عصر|غروب|مساء)"#
        var prefix = "", time = ""
        func take(_ pattern: String) -> String? {
            guard let r = s.range(of: "^" + pattern + #"(?=$|[\s.\-–—/|،:])"#, options: [.regularExpression, .caseInsensitive]) else { return nil }
            let t = String(s[r]); s.removeSubrange(r)
            if let q = s.range(of: "^" + sep, options: .regularExpression) { s.removeSubrange(q) }
            return t
        }
        if let p = take(place) {
            prefix = p
            if let t = take(timeWords) { time = t }
        } else {
            let saved = s
            guard let t = take(timeWords), let p = take(place) else { s = saved; return nil }
            time = t; prefix = p
        }
        prefix = prefix.lowercased().replacingOccurrences(of: " ", with: "").replacingOccurrences(of: ".", with: "").replacingOccurrences(of: "ى", with: "ي")
        switch prefix {
        case "int": prefix = "داخلي"
        case "ext": prefix = "خارجي"
        case "int/ext", "i/e": prefix = "داخلي/خارجي"
        default: break
        }
        var location = s
        if time.isEmpty {
            // The time is whatever follows the last spaced dash, or a known time word after any separator.
            if let r = s.range(of: #"\s+[-–—]+\s+(?!.*\s[-–—]+\s)"#, options: .regularExpression) {
                location = String(s[..<r.lowerBound]); time = String(s[r.upperBound...])
            } else if let r = s.range(of: #"\s*[/\-–—،]\s*"# + timeWords + #"\s*\.?$"#, options: .regularExpression) {
                location = String(s[..<r.lowerBound])
                time = String(s[r]).trimmingCharacters(in: CharacterSet(charactersIn: " /-–—،."))
            }
        }
        let trim = CharacterSet(charactersIn: " \t.-–—/،")
        time = time.trimmingCharacters(in: trim)
        let en = ["day": "نهار", "night": "ليل", "dawn": "فجر", "morning": "صباح", "evening": "مساء", "sunset": "غروب", "dusk": "غروب",
                  "noon": "ظهر", "afternoon": "عصر", "continuous": "مستمر", "later": "بعد قليل", "نهارا": "نهار", "ليلا": "ليل", "صباحا": "صباح"]
        time = en[time.lowercased()] ?? time
        return SceneHeading(prefix: prefix, location: location.trimmingCharacters(in: trim), time: time)
    }
}

/// «منال (تعليق صوتي) (تابع)»
public struct Cue: Equatable {
    public var name: String
    public var extensions: [String]
    public init(name: String, extensions: [String] = []) { self.name = name; self.extensions = extensions }
    public init(_ raw: String) {
        var s = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        var ext: [String] = []
        while let r = s.range(of: #"\s*\(([^()]*)\)\s*$"#, options: .regularExpression) {
            let inner = String(s[r]).trimmingCharacters(in: CharacterSet(charactersIn: "()").union(.whitespacesAndNewlines))
            ext.insert(contentsOf: inner.split(separator: "،").map { Vocabulary.standardExtension(String($0)) }, at: 0)
            s.removeSubrange(r)
        }
        name = s; extensions = ext.filter { !$0.isEmpty }
    }
    public var isContinued: Bool { extensions.contains(Vocabulary.contd) }
    public var text: String {
        // «تابع» always comes last.
        let e = extensions.filter { $0 != Vocabulary.contd } + (isContinued ? [Vocabulary.contd] : [])
        return ([name] + e.map { "(\($0))" }).joined(separator: " ")
    }
    public func continued(_ on: Bool) -> Cue {
        var c = self; c.extensions.removeAll { $0 == Vocabulary.contd }
        if on { c.extensions.append(Vocabulary.contd) }
        return c
    }
}

/// The light a scene is shot in, for icons and schedules.
public enum DayPart {
    case day, night, edge, unknown
    public init(_ time: String) {
        switch time {
        case "نهار", "صباح", "ظهر", "عصر": self = .day
        case "ليل", "مساء": self = .night
        case "فجر", "غروب": self = .edge
        default: self = .unknown
        }
    }
}
