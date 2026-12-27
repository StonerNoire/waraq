import Foundation

/// Maps the paginator's result onto one tall scrolling column, so an ordinary text view can show real pages.
/// The text container asks `place` where each line may go, and lines jump over the space between pages.
public struct PageMap: Equatable {
    public let pageHeight: Double, gap: Double, top: Double
    /// Sheets before the first script page: 1 when there is a title page to show.
    public let lead: Int
    /// First and last usable y of each page, relative to the top of the text column.
    public private(set) var starts: [Double]
    public private(set) var ends: [Double]
    public var stride: Double { pageHeight + gap }
    public var count: Int { starts.count }
    public var totalHeight: Double { Double(count + lead) * stride - gap }

    public init(pages: [Paginator.Page], paper: Paper, gap: Double, lead: Int = 0) {
        self.lead = lead
        let g = Standard.page(paper)
        pageHeight = g.height; top = g.top; self.gap = gap
        starts = pages.map { $0.continuedCue == nil ? 0 : Standard.lineHeight }
        ends = pages.enumerated().map { i, p in
            guard i + 1 < pages.count, let f = p.fragments.last else { return Standard.bodyHeight }
            return f.y + Double(f.lines.count) * Standard.lineHeight
        }
        if starts.isEmpty { starts = [0]; ends = [Standard.bodyHeight] }
    }

    public func pageTop(_ p: Int) -> Double { Double(p + lead) * stride }
    public func bodyTop(_ p: Int) -> Double { pageTop(p) + top }
    func first(_ p: Int) -> Double { bodyTop(p) + (p < count ? starts[p] : 0) }
    func last(_ p: Int) -> Double { bodyTop(p) + (p < count ? ends[p] : Standard.bodyHeight) }
    public func page(at y: Double) -> Int { max(0, Int((y / stride).rounded(.down)) - lead) }

    /// Where a line of `height` proposed at `y` is allowed to start.
    public func place(_ y: Double, height: Double) -> Double {
        var p = page(at: y), y = y
        for _ in 0..<3 {
            if y < first(p) { y = first(p) }
            if y + height <= last(p) + 0.5 { return y }
            p += 1; y = first(p)
        }
        return y
    }
}
