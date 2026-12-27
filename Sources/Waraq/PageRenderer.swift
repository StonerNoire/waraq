import AppKit
import WaraqCore

/// One block laid out at the standard column width. The editor's page breaks and the PDF both come from this,
/// so what is on screen is what prints.
@MainActor final class BlockLayout {
    private let storage: NSTextStorage, manager = NSLayoutManager(), container: NSTextContainer
    /// Character ranges of each line.
    private(set) var lines: [NSRange] = []
    private var glyphs: [NSRange] = []

    init(_ s: NSAttributedString) {
        storage = NSTextStorage(attributedString: s.length == 0 ? NSAttributedString(string: " ") : s)
        container = NSTextContainer(size: NSSize(width: Standard.bodyWidth, height: 1e6))
        container.lineFragmentPadding = 0
        manager.usesFontLeading = false
        manager.addTextContainer(container); storage.addLayoutManager(manager)
        manager.ensureLayout(for: container)
        manager.enumerateLineFragments(forGlyphRange: manager.glyphRange(for: container)) { _, _, _, g, _ in
            self.glyphs.append(g); self.lines.append(self.manager.characterRange(forGlyphRange: g, actualGlyphRange: nil))
        }
    }
    func draw(_ range: Range<Int>, at p: NSPoint) {
        let r = range.clamped(to: 0..<glyphs.count)
        guard !r.isEmpty else { return }
        let g = NSUnionRange(glyphs[r.lowerBound], glyphs[r.upperBound - 1])
        manager.drawGlyphs(forGlyphRange: g, at: NSPoint(x: p.x, y: p.y - CGFloat(r.lowerBound) * Standard.lineHeight))
    }
}

/// Remembers line breaks, so a keystroke only measures the paragraph it changed.
@MainActor final class Measurer {
    private var cache: [String: [Int]] = [:]
    /// Start offset of every line of the block.
    func lineStarts(_ b: Block) -> [Int] {
        var k = b.kind.rawValue + "|" + b.text
        // Bold letters are wider, so they can move a line break.
        for e in b.emphasis ?? [] where e.bold { k += "|\(e.start)+\(e.length)" }
        if let c = cache[k] { return c }
        if cache.count > 20_000 { cache.removeAll() }
        let v = BlockLayout(Style.printed(b, color: .black)).lines.map(\.location)
        cache[k] = v.isEmpty ? [0] : v
        return cache[k]!
    }
    func counts(_ blocks: [Block]) -> [Int] { blocks.map { lineStarts($0).count } }
}

@MainActor enum PageRenderer {
    static func pdf(_ script: Script) -> Data {
        let g = Standard.page(script.settings.paper), measurer = Measurer()
        let pages = Paginator.paginate(script.blocks, lineCounts: measurer.counts(script.blocks), marks: script.settings.pageMarks)
        let data = NSMutableData()
        var box = CGRect(x: 0, y: 0, width: g.width, height: g.height)
        let info = [kCGPDFContextTitle: script.titlePage.title, kCGPDFContextAuthor: script.titlePage.writersLine, kCGPDFContextCreator: "Waraq"] as CFDictionary
        guard let consumer = CGDataConsumer(data: data), let ctx = CGContext(consumer: consumer, mediaBox: &box, info) else { return Data() }
        func page(_ draw: () -> Void) {
            ctx.beginPDFPage(nil)
            ctx.translateBy(x: 0, y: g.height); ctx.scaleBy(x: 1, y: -1)
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
            draw()
            NSGraphicsContext.restoreGraphicsState()
            ctx.endPDFPage()
        }
        if !script.titlePage.isEmpty { page { drawTitlePage(script.titlePage, g, color: .black) } }
        var number = 0, sceneNo: [Int: Int] = [:]
        for (i, b) in script.blocks.enumerated() where b.kind == .scene { number += 1; sceneNo[i] = number }
        for (n, p) in pages.enumerated() {
            page {
                let x = g.outer
                drawFurniture(p, number: n + 1, geometry: g, origin: .zero, settings: script.settings, color: .black)
                for f in p.fragments {
                    let b = script.blocks[f.block], y = g.top + f.y
                    BlockLayout(Style.printed(b, color: .black)).draw(f.lines, at: NSPoint(x: x, y: y))
                    if script.settings.sceneNumbers, f.lines.lowerBound == 0, let s = sceneNo[f.block] {
                        drawSceneNumber(s, geometry: g, y: y, x: 0, settings: script.settings, color: .black)
                    }
                }
            }
        }
        ctx.closePDF()
        return data as Data
    }

    /// A small ribbon in the outer margin. On screen only.
    static func drawBookmark(at p: NSPoint) {
        let b = NSBezierPath()
        b.move(to: p); b.line(to: NSPoint(x: p.x + 9, y: p.y)); b.line(to: NSPoint(x: p.x + 9, y: p.y + 15)); b.line(to: NSPoint(x: p.x + 4.5, y: p.y + 11)); b.line(to: NSPoint(x: p.x, y: p.y + 15)); b.close()
        Theme.ink.setFill(); b.fill()
    }

    /// The page number, «(يتبع)», and the repeated cue: everything on a page the writer did not type.
    static func drawFurniture(_ p: Paginator.Page, number: Int, geometry g: Standard.Page, origin: NSPoint, settings: ScriptSettings, color: NSColor) {
        // The first page carries no number.
        if number > 1 {
            let s = NSAttributedString(string: localizedDigits("\(number).", settings.digits), attributes: [.font: Theme.font(Standard.bodyFont, bold: false, 15), .foregroundColor: color])
            s.draw(at: NSPoint(x: origin.x + g.outer, y: origin.y + 32))
        }
        let column = NSPoint(x: origin.x + g.outer, y: origin.y + g.top)
        if let y = p.moreY { BlockLayout(Style.printed(Block(.character, "(\(Vocabulary.more))"), color: color)).draw(0..<1, at: NSPoint(x: column.x, y: column.y + y)) }
        if let c = p.continuedCue { BlockLayout(Style.printed(Block(.character, c), color: color)).draw(0..<1, at: column) }
    }
    static func drawSceneNumber(_ n: Int, geometry g: Standard.Page, y: Double, x: Double, settings: ScriptSettings, color: NSColor) {
        let s = NSAttributedString(string: localizedDigits("\(n)", settings.digits), attributes: [.font: Theme.font(Standard.headingFont, bold: false, 15), .foregroundColor: color])
        s.draw(at: NSPoint(x: x + g.width - g.binding + 22, y: y + 1))
        s.draw(at: NSPoint(x: x + g.outer - 22 - s.size().width, y: y + 1))
    }
    static func drawTitlePage(_ t: TitlePage, _ g: Standard.Page, color: NSColor) {
        var y = g.top
        for l in TitleLayout.lines(t) {
            y += l.spaceBefore
            let p = NSMutableParagraphStyle()
            p.baseWritingDirection = .rightToLeft; p.alignment = l.center ? .center : .right
            let big = l.size > 20
            if !big { p.minimumLineHeight = Standard.lineHeight; p.maximumLineHeight = Standard.lineHeight }
            let s = NSAttributedString(string: l.text, attributes: [.font: Theme.font(l.font, bold: l.bold, l.size), .foregroundColor: color, .paragraphStyle: p])
            let h = ceil(s.boundingRect(with: NSSize(width: Standard.bodyWidth, height: 1e4), options: [.usesLineFragmentOrigin]).height)
            s.draw(with: NSRect(x: g.outer, y: y, width: Standard.bodyWidth, height: h), options: [.usesLineFragmentOrigin])
            y += h
        }
    }
}
