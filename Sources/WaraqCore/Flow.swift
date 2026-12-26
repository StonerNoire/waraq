import Foundation

/// What Return and Tab do. This is how the writer moves between lanes without touching the mouse.
public enum Flow {
    public enum Step: Equatable { case newBlock(ElementKind), convert(ElementKind) }

    public static func onReturn(_ kind: ElementKind, isEmpty: Bool) -> Step {
        if isEmpty {
            // Return on an empty line steps back out: speech → action → new scene.
            switch kind {
            case .character, .parenthetical, .dialogue, .transition, .shot, .centered: return .convert(.action)
            case .action: return .convert(.scene)
            case .scene: return .convert(.action)
            }
        }
        switch kind {
        case .scene, .shot, .action, .dialogue: return .newBlock(.action)
        case .character, .parenthetical: return .newBlock(.dialogue)
        case .transition: return .newBlock(.scene)
        case .centered: return .newBlock(.action)
        }
    }

    public static func onTab(_ kind: ElementKind, isEmpty: Bool) -> Step {
        guard isEmpty else {
            switch kind {
            case .character: return .newBlock(.parenthetical)
            case .dialogue: return .newBlock(.parenthetical)
            case .parenthetical: return .newBlock(.dialogue)
            default: return .newBlock(.character)
            }
        }
        switch kind {
        case .action: return .convert(.character)
        case .character: return .convert(.transition)
        case .transition: return .convert(.scene)
        case .scene: return .convert(.action)
        case .dialogue: return .convert(.parenthetical)
        case .parenthetical: return .convert(.dialogue)
        case .shot, .centered: return .convert(.action)
        }
    }

    /// Recognises an element from what is being typed into an action line.
    public static func detect(_ text: String, in kind: ElementKind) -> ElementKind? {
        guard kind == .action else { return kind == .dialogue && text == "(" ? .parenthetical : nil }
        for p in ["داخلي", "خارجي", "داخلى", "خارجى"] where text == p + "." || text == p + "/" { return .scene }
        return nil
    }
}

public enum Continuity {
    /// Whether the cue at `i` needs «(تابع)»: the same character spoke last in this scene, with only action in between.
    public static func shouldContinue(_ blocks: [Block], at i: Int) -> Bool {
        guard blocks[i].kind == .character else { return false }
        let me = ArabicText.key(Cue(blocks[i].text).name)
        var j = i - 1
        while j >= 0 {
            switch blocks[j].kind {
            case .scene, .transition, .centered: return false
            case .character: return ArabicText.key(Cue(blocks[j].text).name) == me && !me.isEmpty
            default: j -= 1
            }
        }
        return false
    }
}
