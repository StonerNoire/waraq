import Foundation

/// The eight elements a screenplay page is made of. Nothing else may appear on the page.
public enum ElementKind: String, Codable, CaseIterable {
    case scene, action, character, parenthetical, dialogue, transition, shot, centered

    /// Headings, names and transitions have one fixed look. Emphasis belongs to the writing itself.
    public var takesEmphasis: Bool { self == .action || self == .dialogue || self == .parenthetical || self == .centered }

    public var arabicName: String {
        switch self {
        case .scene: return "عنوان مشهد"
        case .action: return "وصف"
        case .character: return "شخصية"
        case .parenthetical: return "إشارة أداء"
        case .dialogue: return "حوار"
        case .transition: return "انتقال"
        case .shot: return "لقطة"
        case .centered: return "نص في الوسط"
        }
    }

    public var englishName: String {
        switch self {
        case .scene: return "Scene Heading"
        case .action: return "Action"
        case .character: return "Character"
        case .parenthetical: return "Parenthetical"
        case .dialogue: return "Dialogue"
        case .transition: return "Transition"
        case .shot: return "Shot"
        case .centered: return "Centered"
        }
    }

    public var isSpeech: Bool { self == .character || self == .parenthetical || self == .dialogue }
    /// Scene headings and shots share a look, but only a scene heading starts a scene.
    public var isHeading: Bool { self == .scene || self == .shot }
}

/// Writer-only information shown on a scene's card. Never printed.
public struct SceneMeta: Codable, Equatable {
    public var synopsis: String
    public var color: Int
    public init(synopsis: String = "", color: Int = 0) { self.synopsis = synopsis; self.color = color }
    public var isEmpty: Bool { synopsis.isEmpty && color == 0 }
}

public struct Block: Codable, Equatable {
    public var kind: ElementKind
    /// Lines inside one element (verse, for example) are separated by "\n".
    public var text: String
    public var id: UUID?
    public var meta: SceneMeta?
    /// Bold, underlined and struck-out stretches. nil when there are none.
    public var emphasis: [Emphasis]?
    /// true where the writer left a bookmark. Never printed.
    public var bookmark: Bool?

    public init(_ kind: ElementKind, _ text: String, id: UUID? = nil, meta: SceneMeta? = nil, emphasis: [Emphasis]? = nil, bookmark: Bool? = nil) {
        self.kind = kind; self.text = text; self.id = id; self.meta = meta; self.bookmark = bookmark; self.emphasis = Emphasis.tidy(emphasis, length: text.utf16.count)
    }
}

public struct TitlePage: Codable, Equatable {
    public var title = ""
    /// For example «سيناريو فيلم قصير».
    public var format = ""
    /// For example «تأليف» or «سيناريو وحوار».
    public var credit = "تأليف"
    public var writers: [String] = []
    /// true: the writers worked as one team, joined with «&». false: separately, joined with «و».
    public var writersAreTeam = false
    public var basedOn = ""
    public var draft = ""
    public var date = ""
    public var contact = ""
    public init() {}

    public var writersLine: String {
        writersAreTeam ? writers.joined(separator: " & ") : writers.joined(separator: " و")
    }
    public var isEmpty: Bool {
        title.isEmpty && format.isEmpty && writers.isEmpty && basedOn.isEmpty && draft.isEmpty && date.isEmpty && contact.isEmpty
    }
}

public enum Paper: String, Codable, CaseIterable { case letter, a4 }
public enum DigitStyle: String, Codable, CaseIterable { case arabic, latin }

public struct ScriptSettings: Codable, Equatable {
    public var paper: Paper = .letter
    public var digits: DigitStyle = .arabic
    public var sceneNumbers = false
    /// «(يتبع)» and «(تابع)» where a speech crosses a page. Off for Word scripts that never used them, so their pages stay put.
    public var pageMarks = true
    public init() {}
    /// Settings added after a file was saved take their defaults, so older scripts keep opening.
    public init(from d: Decoder) throws {
        let c = try d.container(keyedBy: CodingKeys.self)
        paper = try c.decodeIfPresent(Paper.self, forKey: .paper) ?? .letter
        digits = try c.decodeIfPresent(DigitStyle.self, forKey: .digits) ?? .arabic
        sceneNumbers = try c.decodeIfPresent(Bool.self, forKey: .sceneNumbers) ?? false
        pageMarks = try c.decodeIfPresent(Bool.self, forKey: .pageMarks) ?? true
    }
}

public struct Script: Codable, Equatable {
    public var version = 1
    public var titlePage = TitlePage()
    public var settings = ScriptSettings()
    public var blocks: [Block] = []
    public init(titlePage: TitlePage = TitlePage(), blocks: [Block] = []) {
        self.titlePage = titlePage; self.blocks = blocks
    }

    public func encoded() throws -> Data {
        let e = JSONEncoder()
        e.outputFormatting = [.prettyPrinted, .sortedKeys]
        return try e.encode(self)
    }
    public static func decode(_ data: Data) throws -> Script { try JSONDecoder().decode(Script.self, from: data).tidied() }
    /// One kind of line end and no invisible control characters, which text copied from other programs can carry.
    func tidied() -> Script {
        var s = self
        for (i, b) in blocks.enumerated() { let t = Script.plainLines(b.text); if t.utf16.count != b.text.utf16.count || t != b.text { s.blocks[i].text = t; s.blocks[i].emphasis = Emphasis.tidy(b.emphasis, length: t.utf16.count) } }
        return s
    }
    public static func plainLines(_ t: String) -> String {
        guard t.unicodeScalars.contains(where: { $0.value < 32 && $0 != "\n" && $0 != "\t" || [0x7F, 0x85, 0x2028, 0x2029, 0xFFFE, 0xFFFF].contains($0.value) }) else { return t }
        var o = String.UnicodeScalarView(), last: UInt32 = 0
        for c in t.unicodeScalars {
            switch c.value {
            case 10: if last != 13 { o.append(c) }
            case 11, 12, 13, 0x85, 0x2028, 0x2029: o.append("\n")
            case 0..<9, 14..<32, 0x7F, 0xFFFE, 0xFFFF: break
            default: o.append(c)
            }
            last = c.value
        }
        return String(o)
    }

    /// Index ranges of scenes. A range starts at its heading; material before the first heading is not in any scene.
    public var sceneRanges: [Range<Int>] {
        let starts = blocks.indices.filter { blocks[$0].kind == .scene }
        return starts.enumerated().map { i, s in s..<(i + 1 < starts.count ? starts[i + 1] : blocks.count) }
    }

    /// Moves a whole scene. `destination` is the scene index it will be inserted before, in the original numbering.
    public mutating func moveScene(from source: Int, to destination: Int) {
        let r = sceneRanges
        guard r.indices.contains(source), (0...r.count).contains(destination),
              destination != source, destination != source + 1 else { return }
        var chunks = r.map { Array(blocks[$0]) }
        let head = Array(blocks[..<r[0].lowerBound])
        // A closing transition and «النهاية» belong to the end of the film, not to the last scene.
        var tail: [Block] = []
        if var last = chunks.last {
            while let b = last.last, b.kind == .centered || (b.kind == .transition && Vocabulary.isClosing(b.text)) {
                tail.insert(last.removeLast(), at: 0)
            }
            chunks[chunks.count - 1] = last
        }
        let moved = chunks.remove(at: source)
        chunks.insert(moved, at: destination > source ? destination - 1 : destination)
        blocks = head + chunks.flatMap { $0 } + tail
    }
}

public func localizedDigits(_ s: String, _ style: DigitStyle) -> String {
    guard style == .arabic else { return s }
    return String(s.map { c in
        guard let v = c.asciiValue, v >= 48, v <= 57 else { return c }
        return Character(UnicodeScalar(0x0660 + UInt32(v) - 48)!)
    })
}
