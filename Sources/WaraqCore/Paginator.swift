import Foundation

/// Breaks measured blocks into pages by screenplay rules rather than word-processor rules:
/// a heading never ends a page, a name is never separated from its speech, and a speech that crosses
/// a page says so on both sides — «(يتبع)» below, «منال (تابع)» above.
public struct Paginator {
    public struct Fragment: Equatable {
        public let block: Int
        public let lines: Range<Int>
        /// Distance from the top of the text column to the top of the first line.
        public let y: Double
    }
    public struct Page: Equatable {
        public var fragments: [Fragment] = []
        /// Where to draw «(يتبع)», if the speech goes on overleaf.
        public var moreY: Double?
        /// The repeated cue at the top of the page.
        public var continuedCue: String?
        public init() {}
    }

    static let lh = Standard.lineHeight
    static let height = Standard.bodyHeight

    /// `lineCounts[i]` is how many lines block `i` occupies at its own width.
    public static func paginate(_ blocks: [Block], lineCounts: [Int], marks: Bool = true) -> [Page] {
        precondition(blocks.count == lineCounts.count)
        var pages = [Page()], y = 0.0, cue = ""
        let eps = 0.01

        func space(_ i: Int) -> Double { Standard.element(blocks[i].kind).spaceBefore }
        func canSplit(_ i: Int) -> Bool {
            // Short action paragraphs stay whole, as in the reference script.
            switch blocks[i].kind {
            case .dialogue: return lineCounts[i] >= 4
            case .action: return lineCounts[i] >= 5
            default: return false
            }
        }
        func keepsWithNext(_ i: Int) -> Bool {
            guard i + 1 < blocks.count else { return false }
            switch blocks[i].kind {
            case .scene, .shot: return true
            case .character, .parenthetical: return blocks[i + 1].kind == .dialogue || blocks[i + 1].kind == .parenthetical
            case .transition: return false
            default: return blocks[i + 1].kind == .transition && lineCounts[i] <= 3
            }
        }
        /// The least height that must be available for block `i` to start here.
        func need(_ i: Int) -> Double {
            var h = 0.0, j = i
            while true {
                if canSplit(j) && !keepsWithNext(j) { return h + Double(blocks[j].kind == .dialogue && marks ? 3 : 2) * lh }
                h += Double(max(1, lineCounts[j])) * lh
                guard keepsWithNext(j), h < height else { return h }
                j += 1; h += space(j)
            }
        }
        func newPage(speechContinues speech: Bool) {
            let speechContinues = speech && marks
            if speechContinues { pages[pages.count - 1].moreY = y }
            pages.append(Page()); y = 0
            if speechContinues {
                pages[pages.count - 1].continuedCue = Cue(cue).continued(true).text
                y = lh
            }
        }

        for i in blocks.indices {
            let kind = blocks[i].kind, n = max(1, lineCounts[i])
            if kind == .character { cue = blocks[i].text }
            let midSpeech = (kind == .dialogue || kind == .parenthetical) && i > 0 && blocks[i - 1].kind.isSpeech && blocks[i - 1].kind != .character
            var start = 0
            var top = y == 0 ? 0 : y + space(i)
            if top + need(i) > height + eps, y > 0 {
                // Something precedes this block on the page, so moving it is allowed.
                newPage(speechContinues: midSpeech)
                top = y
            }
            while true {
                let left = n - start
                let fit = Int((height - top + eps) / lh)
                if left <= fit {
                    pages[pages.count - 1].fragments.append(Fragment(block: i, lines: start..<n, y: top))
                    y = top + Double(left) * lh
                    break
                }
                let speech = kind == .dialogue && (i > 0 && blocks[i - 1].kind.isSpeech)
                // At least two lines on each side of the break.
                let take = max(1, min(fit - (speech && marks ? 1 : 0), left - (left > 3 ? 2 : 1)))
                pages[pages.count - 1].fragments.append(Fragment(block: i, lines: start..<(start + take), y: top))
                start += take
                y = top + Double(take) * lh
                newPage(speechContinues: speech)
                top = y
            }
        }
        return pages
    }

    /// Where each scene starts and how long it is, in pages: 2.5 is halfway down the third page.
    public static func spans(_ script: Script, pages: [Page]) -> [(start: Double, length: Double)] {
        var at = [Int: Double](), end = 0.0
        for (p, page) in pages.enumerated() { for f in page.fragments {
            if f.lines.lowerBound == 0 { at[f.block] = Double(p) + f.y / height }
            end = Double(p) + (f.y + Double(f.lines.count) * lh) / height
        } }
        return script.sceneRanges.map { r in
            let a = at[r.lowerBound] ?? 0
            return (a, max(0, (r.upperBound < script.blocks.count ? at[r.upperBound] ?? end : end) - a))
        }
    }
    /// Scene length in eighths of a page, the unit production schedules use.
    public static func eighths(_ script: Script, pages: [Page], lineCounts: [Int]) -> [Int] {
        var start = [Int: Double]()
        for (p, page) in pages.enumerated() {
            for f in page.fragments where f.lines.lowerBound == 0 { start[f.block] = Double(p) * height + f.y }
        }
        var end = 0.0
        if let p = pages.indices.last, let f = pages[p].fragments.last { end = Double(p) * height + f.y + Double(f.lines.count) * lh }
        return script.sceneRanges.map { r in
            let a = start[r.lowerBound] ?? 0, b = r.upperBound < script.blocks.count ? (start[r.upperBound] ?? end) : end
            return max(1, Int(((b - a) / height * 8).rounded()))
        }
    }
    public static func eighthsLabel(_ e: Int, _ d: DigitStyle) -> String {
        let whole = e / 8, part = e % 8
        let s = part == 0 ? "\(whole)" : (whole == 0 ? "\(part)/8" : "\(whole) \(part)/8")
        return localizedDigits(s, d)
    }
}
