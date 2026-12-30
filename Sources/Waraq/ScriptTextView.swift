import AppKit
import WaraqCore

/// Sends every line to where the page map allows it.
final class PagedContainer: NSTextContainer {
    var map: PageMap
    init(map: PageMap, width: CGFloat) {
        self.map = map
        super.init(size: NSSize(width: width, height: 1e7))
        lineFragmentPadding = 0; widthTracksTextView = false; heightTracksTextView = false
    }
    required init(coder: NSCoder) { fatalError("not archived") }
    override var isSimpleRectangularTextContainer: Bool { false }
    override func lineFragmentRect(forProposedRect r: NSRect, at i: Int, writingDirection d: NSWritingDirection, remaining: UnsafeMutablePointer<NSRect>?) -> NSRect {
        var q = r
        q.origin.y = map.place(r.minY, height: r.height)
        return super.lineFragmentRect(forProposedRect: q, at: i, writingDirection: d, remaining: remaining)
    }
}

/// The writing surface. Each paragraph is one element; the element is stored as an attribute on its characters.
@MainActor final class ScriptTextView: NSTextView, NSLayoutManagerDelegate {
    static let pageGap = 28.0

    private(set) var settings = ScriptSettings()
    private(set) var pages: [Paginator.Page] = [Paginator.Page()]
    private(set) var blocks: [Block] = []
    /// Character offset of each block.
    private(set) var offsets: [Int] = []
    private(set) var lineCounts: [Int] = []
    private var pageStarts = Set<Int>()
    private let measurer = Measurer()
    private var container: PagedContainer!
    /// The element of a last, empty paragraph, which has no characters to hold an attribute.
    private var trailingKind: ElementKind = .action
    private var pending: (location: Int, kind: ElementKind)?
    private var busy = false

    /// Called after the script changes, and after the insertion point moves.
    var onEdit: (() -> Void)?
    var onMove: (() -> Void)?
    let completion = CompletionPanel()
    var typewriter = false { didSet { if typewriter { centreCaret() } } }
    /// Escape leaves focus mode only while it is on.
    var inFocus = false
    /// Shown as a sheet before page 1. It is edited in its own view, which a click opens.
    var titlePage = TitlePage() {
        didSet {
            guard titlePage != oldValue else { return }
            if titlePage.isEmpty != oldValue.isEmpty, !blocks.isEmpty { repaginate(force: true) } else { needsDisplay = true }
        }
    }
    var onTitlePage: (() -> Void)?
    private var lead: Int { titlePage.isEmpty ? 0 : 1 }
    /// White paper on a dark desk, whatever the system appearance.
    var whitePaper = false { didSet { appearance = whitePaper ? NSAppearance(named: .aqua) : nil; needsDisplay = true } }
    private var desk: NSColor {
        let dark = superview?.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
        return whitePaper && dark ? Theme.darkDesk : Theme.desk
    }
    /// AppKit otherwise moves the text up so its first line touches the top of the view, which erased the top margin.
    override var textContainerOrigin: NSPoint { .zero }

    static func make() -> ScriptTextView {
        let map = PageMap(pages: [Paginator.Page()], paper: .letter, gap: pageGap)
        let c = PagedContainer(map: map, width: Standard.page(.letter).width)
        let storage = NSTextStorage(), lm = NSLayoutManager()
        lm.usesFontLeading = false; lm.allowsNonContiguousLayout = false
        storage.addLayoutManager(lm); lm.addTextContainer(c)
        let v = ScriptTextView(frame: NSRect(x: 0, y: 0, width: c.size.width, height: map.totalHeight), textContainer: c)
        // The text view does not keep its storage alive when it is created from a container.
        v.ownedStorage = storage
        v.container = c; lm.delegate = v
        v.configure()
        return v
    }
    private var ownedStorage: NSTextStorage?

    private func configure() {
        isRichText = true; importsGraphics = false; allowsUndo = true; usesFontPanel = false; usesRuler = false; usesFindBar = true
        isIncrementalSearchingEnabled = true
        isVerticallyResizable = true; isHorizontallyResizable = false; autoresizingMask = []
        textContainerInset = .zero; drawsBackground = true; backgroundColor = Theme.desk
        isAutomaticQuoteSubstitutionEnabled = false; isAutomaticDashSubstitutionEnabled = false; isAutomaticTextReplacementEnabled = false
        isAutomaticSpellingCorrectionEnabled = false; isContinuousSpellCheckingEnabled = false; isAutomaticLinkDetectionEnabled = false
        isAutomaticDataDetectionEnabled = false; isGrammarCheckingEnabled = false; smartInsertDeleteEnabled = false
        baseWritingDirection = .rightToLeft
        insertionPointColor = Theme.ink
        selectedTextAttributes = [.backgroundColor: Theme.ink.withAlphaComponent(0.2)]
        setAccessibilityLabel(L("نص السيناريو", "Screenplay text"))
        completion.onPick = { [weak self] in self?.accept($0) }
    }

    // MARK: Loading and reading

    private func attributed(_ bs: [Block]) -> NSAttributedString {
        let o = NSMutableAttributedString()
        for (i, b) in bs.enumerated() {
            let t = b.text.replacingOccurrences(of: "\n", with: "\u{2028}") + (i + 1 < bs.count ? "\n" : "")
            let at = o.length
            o.append(NSAttributedString(string: t, attributes: Style.editor(b.kind, text: b.text, paper: settings.paper, id: b.id)))
            Style.apply(b.emphasis, b.kind, to: o, at: at)
            if b.bookmark == true, o.length > at { o.addAttribute(Style.bookmark, value: true, range: NSRange(location: at, length: o.length - at)) }
        }
        return o
    }
    func load(_ bs: [Block], settings s: ScriptSettings) {
        settings = s
        let bs = bs.isEmpty ? [Block(.action, "")] : bs
        container.size.width = Standard.page(s.paper).width
        trailingKind = bs.last!.kind
        busy = true
        textStorage!.setAttributedString(attributed(bs))
        busy = false
        undoManager?.removeAllActions()
        setSelectedRange(NSRange(location: 0, length: 0))
        repaginate(force: true); syncTyping()
    }
    /// Replaces the whole script as one undoable edit.
    func replaceAll(_ bs: [Block], actionName: String) {
        let new = attributed(bs.isEmpty ? [Block(.action, "")] : bs), all = NSRange(location: 0, length: textStorage!.length)
        completion.hide()
        busy = true
        let ok = shouldChangeText(in: all, replacementString: new.string)
        if ok {
            textStorage!.replaceCharacters(in: all, with: new)
            trailingKind = bs.last?.kind ?? .action
            didChangeText()
        }
        busy = false
        if ok { undoManager?.setActionName(actionName); setSelectedRange(NSRange(location: min(selectedRange().location, new.length), length: 0)); changed() }
    }
    func apply(settings s: ScriptSettings) { let r = selectedRange(), b = blocks; let old = settings
        settings = s
        if old.pageMarks != s.pageMarks { repaginate(force: true) }
        if old.paper != s.paper { load(b, settings: s); setSelectedRange(NSRange(location: min(r.location, textStorage!.length), length: 0)) } else { needsDisplay = true }
    }

    private var ns: NSString { textStorage!.string as NSString }
    private func paragraph(at i: Int) -> NSRange { ns.paragraphRange(for: NSRange(location: min(i, ns.length), length: 0)) }
    private func content(_ p: NSRange) -> NSRange {
        // Dropped or dictated text can bring other paragraph ends than ours.
        var c = p
        while c.length > 0, [10, 13, 0x2029].contains(ns.character(at: NSMaxRange(c) - 1)) { c.length -= 1 }
        return c
    }
    func kind(at i: Int) -> ElementKind {
        let p = paragraph(at: i)
        guard p.length > 0 else { return trailingKind }
        return (textStorage!.attribute(Style.kind, at: p.location, effectiveRange: nil) as? String).flatMap(ElementKind.init) ?? .action
    }
    var currentKind: ElementKind { kind(at: selectedRange().location) }
    var currentBlock: Int { index(of: selectedRange().location) }
    func index(of location: Int) -> Int {
        var lo = 0, hi = offsets.count
        while lo < hi { let m = (lo + hi) / 2; if offsets[m] <= location { lo = m + 1 } else { hi = m } }
        return max(0, lo - 1)
    }

    private func readBlocks() {
        blocks.removeAll(keepingCapacity: true); offsets.removeAll(keepingCapacity: true)
        var i = 0, seen = Set<UUID>()
        let s = ns, storage = textStorage!
        while true {
            let p = s.paragraphRange(for: NSRange(location: i, length: 0)), c = content(p)
            if p.length > 0, storage.attribute(Style.kind, at: p.location, effectiveRange: nil) == nil {
                // Text that arrived some other way (dragging, dictation, Services) becomes action until told otherwise.
                restyle(p, .action)
            }
            let k = kind(at: i)
            var b = Block(k, s.substring(with: c).replacingOccurrences(of: "\u{2028}", with: "\n"))
            if k.takesEmphasis, c.length > 0 { b.emphasis = Style.emphasis(in: storage, c) }
            if bookmarked(p) { b.bookmark = true }
            if k == .scene, p.length > 0 {
                // Splitting or pasting a heading copies its identity; every scene needs its own.
                var u = (storage.attribute(Style.id, at: p.location, effectiveRange: nil) as? String).flatMap(UUID.init)
                if u == nil || !seen.insert(u!).inserted {
                    u = UUID(); seen.insert(u!)
                    storage.addAttribute(Style.id, value: u!.uuidString, range: p)
                }
                b.id = u
            }
            blocks.append(b); offsets.append(p.location)
            i = NSMaxRange(p)
            if i >= s.length {
                if s.length > 0, [10, 13, 0x2029].contains(s.character(at: s.length - 1)), p.length > 0 { blocks.append(Block(trailingKind, "")); offsets.append(s.length) }
                break
            }
        }
    }

    // MARK: Pagination

    func repaginate(force: Bool = false) {
        readBlocks()
        lineCounts = measurer.counts(blocks)
        pages = Paginator.paginate(blocks, lineCounts: lineCounts, marks: settings.pageMarks)
        let map = PageMap(pages: pages, paper: settings.paper, gap: Self.pageGap, lead: lead)
        var starts = Set<Int>()
        for p in pages { if let f = p.fragments.first, f.lines.lowerBound == 0 { starts.insert(offsets[f.block]) } }
        if force || map != container.map || starts != pageStarts {
            var from = 0
            if !force {
                // Everything before the first page that changed can stay.
                let old = container.map
                var p = 0
                while p < min(old.count, map.count) - 1, old.starts[p] == map.starts[p], old.ends[p] == map.ends[p] { p += 1 }
                if p > 0, let f = pages[p - 1].fragments.first { from = offsets[f.block] }
                if let d = starts.symmetricDifference(pageStarts).min() { from = min(from, paragraph(at: d).location) }
            }
            container.map = map; pageStarts = starts
            let len = textStorage!.length
            if from < len { layoutManager!.invalidateLayout(forCharacterRange: NSRange(location: from, length: len - from), actualCharacterRange: nil) }
        }
        let h = CGFloat(map.totalHeight) + Self.pageGap
        minSize = NSSize(width: container.size.width, height: h); maxSize = NSSize(width: container.size.width, height: 1e7)
        if abs(frame.height - h) > 0.5 || frame.width != container.size.width { setFrameSize(NSSize(width: container.size.width, height: h)) }
        needsDisplay = true
    }

    nonisolated func layoutManager(_ lm: NSLayoutManager, paragraphSpacingBeforeGlyphAt g: Int, withProposedLineFragmentRect r: NSRect) -> CGFloat {
        var space: CGFloat = 0
        assumeMain {
            guard let s = textStorage, s.length > 0 else { return }
            let c = min(lm.characterIndexForGlyph(at: g), s.length - 1)
            // Nothing is pushed down at the top of a page.
            if c > 0, !pageStarts.contains(c) { space = CGFloat(Standard.element(kind(at: c)).spaceBefore) }
        }
        return space
    }

    // MARK: Keeping every paragraph a single element

    override func shouldChangeText(in r: NSRange, replacementString s: String?) -> Bool {
        let undoing = undoManager?.isUndoing == true || undoManager?.isRedoing == true
        if !busy, !undoing, let s = s, r.location != NSNotFound {
            let c = content(paragraph(at: r.location))
            // Deleting an empty line keeps the element of the text that moves up into it.
            if s.isEmpty, c.length == 0, r.length > 0 { pending = nil } else { pending = (r.location, kind(at: r.location)) }
        }
        return super.shouldChangeText(in: r, replacementString: s)
    }
    override func didChangeText() {
        if !busy { normalise(); }
        super.didChangeText()
        if !busy { changed() }
    }
    private func normalise() {
        let s = textStorage!
        if let p = pending {
            pending = nil
            let r = paragraph(at: min(p.location, s.length))
            if r.length == 0 { trailingKind = p.kind } else { restyle(r, p.kind) }
        }
        // Undo and paste can leave a paragraph with mixed attributes near the caret.
        let here = paragraph(at: min(selectedRange().location, s.length))
        if here.length > 0 { restyle(here, kind(at: here.location)) }
    }
    /// A paragraph is bookmarked when its first letter is. Return and splitting then never copy a bookmark to an empty line.
    private func bookmarked(_ p: NSRange) -> Bool { content(p).length > 0 && textStorage!.attribute(Style.bookmark, at: p.location, effectiveRange: nil) != nil }
    private func restyle(_ r: NSRange, _ k: ElementKind) {
        let flag = bookmarked(r)
        let id = k == .scene ? (textStorage!.attribute(Style.id, at: r.location, effectiveRange: nil) as? String).flatMap(UUID.init) : nil
        let c = content(r), text = ns.substring(with: c), e = k.takesEmphasis && c.length > 0 ? Style.emphasis(in: textStorage!, c) : nil
        textStorage!.setAttributes(Style.editor(k, text: text, paper: settings.paper, id: id), range: r)
        Style.apply(e, k, to: textStorage!, at: c.location)
        if flag { textStorage!.addAttribute(Style.bookmark, value: true, range: r) }
        textStorage!.fixAttributes(in: r)
    }
    private func changed() {
        repaginate(); syncTyping(); onEdit?()
        if typewriter { centreCaret() }
    }
    private func syncTyping() {
        let i = selectedRange().location, p = paragraph(at: i)
        let k = kind(at: i)
        var a = Style.editor(k, text: ns.substring(with: content(p)), paper: settings.paper)
        // New letters carry on the emphasis of the one before them.
        if i > p.location, k.takesEmphasis, let s = textStorage, i <= s.length {
            let was = s.attributes(at: i - 1, effectiveRange: nil)
            a.merge(Style.marks(k, bold: was[Style.bold] != nil, underline: was[Style.underline] != nil, strike: was[Style.strike] != nil)) { $1 }
        }
        if p.length > 0, bookmarked(p) { a[Style.bookmark] = true }
        typingAttributes = a
    }
    override func setSelectedRanges(_ ranges: [NSValue], affinity: NSSelectionAffinity, stillSelecting: Bool) {
        super.setSelectedRanges(ranges, affinity: affinity, stillSelecting: stillSelecting)
        guard !busy, !stillSelecting, container != nil, !offsets.isEmpty else { return }
        syncTyping(); needsDisplay = true
        onMove?()
    }

    @objc func toggleBold(_ sender: Any?) { toggle(Style.bold, L("أسود عريض", "Bold")) }
    @objc func toggleStrike(_ sender: Any?) { toggle(Style.strike, L("يتوسطه خط", "Strikethrough")) }
    @objc func toggleBookmark(_ sender: Any?) {
        let p = paragraph(at: selectedRange().location), sel = selectedRange()
        guard content(p).length > 0 else { NSSound.beep(); return }
        guard shouldChangeText(in: p, replacementString: nil) else { return }
        pending = nil
        if bookmarked(p) { textStorage!.removeAttribute(Style.bookmark, range: p) } else { textStorage!.addAttribute(Style.bookmark, value: true, range: p) }
        didChangeText()
        undoManager?.setActionName(L("علامة", "Bookmark"))
        setSelectedRange(sel)
    }
    @objc func nextBookmark(_ sender: Any?) { goToBookmark(1) }
    @objc func previousBookmark(_ sender: Any?) { goToBookmark(-1) }
    /// Goes round to the other end after the last one.
    private func goToBookmark(_ d: Int) {
        let all = blocks.indices.filter { blocks[$0].bookmark == true }, at = currentBlock
        guard let i = d > 0 ? all.first(where: { $0 > at }) ?? all.first : all.last(where: { $0 < at }) ?? all.last else { NSSound.beep(); return }
        go(to: i)
    }
    override func underline(_ sender: Any?) { toggle(Style.underline, L("تحته خط", "Underline")) }
    private func toggle(_ key: NSAttributedString.Key, _ name: String) {
        let sel = selectedRange()
        if sel.length == 0 {
            let k = kind(at: sel.location)
            guard k.takesEmphasis else { NSSound.beep(); return }
            var b = typingAttributes[Style.bold] != nil, u = typingAttributes[Style.underline] != nil, x = typingAttributes[Style.strike] != nil
            if key == Style.bold { b.toggle() } else if key == Style.strike { x.toggle() } else { u.toggle() }
            var a = Style.editor(k, text: ns.substring(with: content(paragraph(at: sel.location))), paper: settings.paper)
            a.merge(Style.marks(k, bold: b, underline: u, strike: x)) { $1 }
            typingAttributes = a; return
        }
        let parts = (index(of: sel.location)...index(of: NSMaxRange(sel) - 1)).filter { blocks[$0].kind.takesEmphasis }
            .map { NSIntersectionRange(content(paragraph(at: offsets[$0])), sel) }.filter { $0.length > 0 }
        guard !parts.isEmpty else { NSSound.beep(); return }
        var all = true
        for r in parts { textStorage!.enumerateAttribute(key, in: r, options: []) { v, _, _ in if v == nil { all = false } } }
        guard shouldChangeText(in: sel, replacementString: nil) else { return }
        pending = nil
        for r in parts { if all { textStorage!.removeAttribute(key, range: r) } else { textStorage!.addAttribute(key, value: true, range: r) } }
        // Restyling turns the marks into the right font and line.
        for r in parts { restyle(paragraph(at: r.location), kind(at: r.location)) }
        didChangeText()
        undoManager?.setActionName(name)
        setSelectedRange(sel)
    }

    /// Changes the element of every selected paragraph.
    func setKind(_ k: ElementKind) {
        let sel = selectedRange(), r = ns.paragraphRange(for: sel)
        completion.hide()
        if r.length == 0 { trailingKind = k; syncTyping(); changed(); showCompletions(); return }
        guard shouldChangeText(in: r, replacementString: nil) else { return }
        pending = nil
        var i = r.location
        while i < NSMaxRange(r) { let p = paragraph(at: i); restyle(p, k); i = NSMaxRange(p) }
        didChangeText()
        undoManager?.setActionName(k.arabicName)
        setSelectedRange(sel); syncTyping()
        if content(paragraph(at: sel.location)).length == 0 { if k == .parenthetical { fillParentheses() }; showCompletions() }
    }
    private func fillParentheses() {
        insertText("()", replacementRange: selectedRange())
        setSelectedRange(NSRange(location: selectedRange().location - 1, length: 0))
    }

    // MARK: Typing

    override func insertText(_ s: Any, replacementRange r: NSRange) {
        super.insertText(s, replacementRange: r)
        guard !busy, !hasMarkedText() else { return }
        let i = selectedRange().location, p = content(paragraph(at: i))
        if NSMaxRange(p) == i, let k = Flow.detect(ns.substring(with: p), in: currentKind) {
            if k == .parenthetical { insertText(")", replacementRange: selectedRange()); setSelectedRange(NSRange(location: i, length: 0)) }
            setKind(k)
        }
        showCompletions()
    }

    override func keyDown(with e: NSEvent) {
        let plain = e.modifierFlags.intersection([.command, .option, .control, .shift])
        if !hasMarkedText() {
            if completion.isVisible, plain.isEmpty {
                switch e.keyCode {
                case 125: completion.move(1); return
                case 126: completion.move(-1); return
                case 53: completion.hide(); return
                case 36, 76, 48: if let s = completion.selected { accept(s); return }
                default: break
                }
            }
            if e.keyCode == 53, inFocus { NSApp.sendAction(#selector(ScriptDocument.toggleFocus), to: nil, from: self); return }
            // Shift-Return starts a new line inside the same element: verse, or a list in one speech.
            if e.keyCode == 36, plain == .shift { completion.hide(); super.insertText("\u{2028}", replacementRange: selectedRange()); return }
        }
        super.keyDown(with: e)
    }

    override func insertNewline(_ sender: Any?) { step(Flow.onReturn) }
    override func insertTab(_ sender: Any?) { step(Flow.onTab) }
    override func insertBacktab(_ sender: Any?) { setKind(.action) }
    override func complete(_ sender: Any?) { showCompletions(evenIfFinished: true) }

    private func step(_ rule: (ElementKind, Bool) -> Flow.Step) {
        completion.hide()
        var sel = selectedRange()
        let k = kind(at: sel.location)
        if k == .parenthetical {
            var c = content(paragraph(at: sel.location))
            if ns.substring(with: c).trimmingCharacters(in: CharacterSet(charactersIn: "() ")).isEmpty {
                if c.length > 0 { insertText("", replacementRange: c); c.length = 0 }
            }
            setSelectedRange(NSRange(location: NSMaxRange(c), length: 0)); sel = selectedRange()
        }
        let c = content(paragraph(at: sel.location))
        switch rule(k, c.length == 0) {
        case .convert(let n): setKind(n)
        case .newBlock(let n):
            if k == .character { finishCue(c); sel = selectedRange() }
            if k == .scene {
                let t = ns.substring(with: c).trimmingCharacters(in: .whitespaces)
                if let h = SceneHeading.parse(t), !h.location.isEmpty, h.time.isEmpty, !t.hasSuffix("-") {
                    // A heading needs a time of day. Ask for it once, but never trap the writer.
                    replace(c, h.standard + " - "); showCompletions(); return
                }
                finishHeading(c); sel = selectedRange()
            }
            let now = content(paragraph(at: sel.location)), end = NSMaxRange(now)
            if sel.length == 0, sel.location < end, k == .action || k == .dialogue {
                // Splitting a paragraph keeps its element on both sides.
                super.insertText("\n", replacementRange: sel)
                let rest = paragraph(at: selectedRange().location)
                if bookmarked(rest) { textStorage!.removeAttribute(Style.bookmark, range: rest); changed() }
                return
            }
            if sel.length == 0 { setSelectedRange(NSRange(location: end, length: 0)) }
            super.insertText("\n", replacementRange: selectedRange())
            setKind(n)
        }
        scrollRangeToVisible(selectedRange())
    }
    /// Adds «(تابع)» when the same character goes on speaking.
    private func finishCue(_ c: NSRange) {
        let i = index(of: c.location)
        guard blocks.indices.contains(i), c.length > 0 else { return }
        let cue = Cue(blocks[i].text), t = cue.continued(cue.isContinued || Continuity.shouldContinue(blocks, at: i)).text
        replace(c, t)
    }
    private func finishHeading(_ c: NSRange) {
        guard let h = SceneHeading.parse(ns.substring(with: c)), !h.location.isEmpty, !h.time.isEmpty else { return }
        replace(c, h.standard)
    }
    private func replace(_ c: NSRange, _ t: String) {
        guard ns.substring(with: c) != t else { return }
        // A correction of the same length, such as a comma, keeps the block's bold and underline.
        let e = c.length == (t as NSString).length && c.length > 0 ? Style.emphasis(in: textStorage!, c) : nil
        let flag = bookmarked(paragraph(at: c.location))
        super.insertText(t, replacementRange: c)
        if flag, !t.isEmpty { textStorage!.addAttribute(Style.bookmark, value: true, range: paragraph(at: c.location)); if e == nil { changed() } }
        if let e = e {
            let k = kind(at: c.location)
            for a in [Style.bold, Style.underline, Style.strike] { textStorage!.removeAttribute(a, range: c) }
            Style.apply(e, k, to: textStorage!, at: c.location); restyle(paragraph(at: c.location), k); changed()
        }
        setSelectedRange(NSRange(location: c.location + (t as NSString).length, length: 0))
    }
    /// Sets one block's text as a single undoable edit. The checker's fixes use this.
    func setText(_ t: String, block i: Int) {
        guard offsets.indices.contains(i) else { return }
        replace(content(paragraph(at: offsets[i])), t.replacingOccurrences(of: "\n", with: "\u{2028}"))
    }

    // MARK: Completion

    private func showCompletions(evenIfFinished: Bool = false) {
        let i = selectedRange().location, p = content(paragraph(at: i))
        guard selectedRange().length == 0, i == NSMaxRange(p), window != nil, let lm = layoutManager else { completion.hide(); return }
        let s = SmartType.suggest(blocks, at: currentBlock)
        guard !s.isEmpty else { completion.hide(); return }
        lm.ensureLayout(for: container)
        completion.show(s, selectFirst: p.length > 0, below: firstRect(forCharacterRange: NSRange(location: i, length: 0), actualRange: nil), parent: window!)
    }
    private func accept(_ s: Suggestion) {
        completion.hide()
        replace(content(paragraph(at: selectedRange().location)), s.text)
        if s.finishes { step(Flow.onReturn) } else { showCompletions() }
    }
    override func resignFirstResponder() -> Bool { completion.hide(); return super.resignFirstResponder() }
    override func mouseDown(with e: NSEvent) {
        completion.hide()
        if lead == 1, convert(e.locationInWindow, from: nil).y < container.map.pageTop(0) - Self.pageGap { onTitlePage?(); return }
        super.mouseDown(with: e)
    }

    // MARK: Pasteboard

    private static let blockType = NSPasteboard.PasteboardType("com.waraq.blocks")
    private func selectedBlocks() -> [Block] {
        let sel = selectedRange()
        guard sel.length > 0 else { return [] }
        return (index(of: sel.location)...index(of: NSMaxRange(sel) - 1)).compactMap { i in
            let c = content(paragraph(at: offsets[i])), r = NSIntersectionRange(c, sel)
            return Block(blocks[i].kind, ns.substring(with: r).replacingOccurrences(of: "\u{2028}", with: "\n"), emphasis: blocks[i].kind.takesEmphasis && r.length > 0 ? Style.emphasis(in: textStorage!, r) : nil)
        }
    }
    override func copy(_ sender: Any?) {
        let b = selectedBlocks()
        guard !b.isEmpty else { return }
        let pb = NSPasteboard.general
        pb.clearContents()
        pb.setString(b.map(\.text).joined(separator: "\n"), forType: .string)
        if let d = try? JSONEncoder().encode(b) { pb.setData(d, forType: Self.blockType) }
    }
    override func cut(_ sender: Any?) { copy(sender); if selectedRange().length > 0 { insertText("", replacementRange: selectedRange()) } }
    override func pasteAsPlainText(_ sender: Any?) { paste(sender) }
    override func pasteAsRichText(_ sender: Any?) { paste(sender) }
    /// Pasted text joins the standard: Word and web formatting is dropped and each line is given its element.
    override func paste(_ sender: Any?) {
        let pb = NSPasteboard.general
        var b: [Block] = []
        if let d = pb.data(forType: Self.blockType) { b = (try? JSONDecoder().decode([Block].self, from: d)) ?? [] }
        if b.isEmpty, let s = pb.string(forType: .string) {
            // Swift counts the two characters that end a Windows line as one, so they have to be made plain first.
            let t = Script.plainLines(s).trimmingCharacters(in: .newlines)
            if !t.contains("\n") { insertText(t, replacementRange: selectedRange()); return }
            b = WordImport.readPlainText(t).blocks
        }
        paste(blocks: b)
    }
    private func paste(blocks b: [Block]) {
        guard let f = b.first else { return }
        if b.count == 1 { insertText(f.text.replacingOccurrences(of: "\n", with: "\u{2028}"), replacementRange: selectedRange()); return }
        let sel = selectedRange(), c = content(paragraph(at: sel.location))
        let m = NSMutableAttributedString()
        let before = sel.location > c.location, after = NSMaxRange(sel) < NSMaxRange(content(paragraph(at: NSMaxRange(sel))))
        if before { m.append(NSAttributedString(string: "\n", attributes: Style.editor(kind(at: sel.location), text: "", paper: settings.paper))) }
        m.append(attributed(b))
        if after { m.append(NSAttributedString(string: "\n", attributes: Style.editor(b.last!.kind, text: "", paper: settings.paper))) }
        guard shouldChangeText(in: sel, replacementString: m.string) else { return }
        // Pasting into an empty line takes the pasted element, not the empty line's.
        if !before { pending = (sel.location, f.kind) }
        textStorage!.replaceCharacters(in: sel, with: m)
        setSelectedRange(NSRange(location: sel.location + m.length, length: 0))
        // The last pasted paragraph now owns the old line ending.
        let tail = paragraph(at: sel.location + m.length - (after ? 1 : 0))
        if tail.length > 0 { restyle(tail, b.last!.kind) }
        didChangeText()
        scrollRangeToVisible(selectedRange())
    }
    override var readablePasteboardTypes: [NSPasteboard.PasteboardType] { [.string] }
    override var writablePasteboardTypes: [NSPasteboard.PasteboardType] { [.string] }

    // MARK: Moving around

    func startWriting() {
        setSelectedRange(NSRange(location: textStorage!.length, length: 0))
        window?.makeFirstResponder(self)
        showCompletions()
    }

    func go(to block: Int, select: Bool = false) {
        guard offsets.indices.contains(block) else { return }
        let c = content(paragraph(at: offsets[block]))
        setSelectedRange(select ? c : NSRange(location: NSMaxRange(c), length: 0))
        window?.makeFirstResponder(self)
        guard let r = rect(ofParagraphAt: offsets[block]), let sv = enclosingScrollView else { return }
        // Leave some of the page visible above the target.
        scroll(NSPoint(x: sv.documentVisibleRect.minX, y: max(0, r.minY - sv.documentVisibleRect.height * 0.2)))
    }
    private func rect(ofParagraphAt i: Int) -> NSRect? {
        guard let lm = layoutManager else { return nil }
        lm.ensureLayout(for: container)
        let p = paragraph(at: i)
        if p.length == 0 { return lm.extraLineFragmentRect.isEmpty ? nil : lm.extraLineFragmentRect }
        let g = lm.glyphRange(forCharacterRange: p, actualCharacterRange: nil)
        var out = NSRect.null
        lm.enumerateLineFragments(forGlyphRange: g) { r, _, _, _, _ in
            // Spacing above a paragraph is part of its first line's rectangle; keep only the line itself.
            out = out.union(NSRect(x: r.minX, y: r.maxY - Standard.lineHeight, width: r.width, height: Standard.lineHeight))
        }
        return out.isNull ? nil : out
    }
    private func centreCaret() {
        guard let r = rect(ofParagraphAt: selectedRange().location), let sv = enclosingScrollView else { return }
        scroll(NSPoint(x: sv.documentVisibleRect.minX, y: max(0, r.maxY - sv.documentVisibleRect.height * 0.5)))
    }

    // MARK: Drawing

    override func drawBackground(in dirty: NSRect) {
        desk.setFill(); dirty.fill()
        guard let map = container?.map else { return }
        let g = Standard.page(settings.paper)
        var numbers: [Int: Int] = [:], n = 0
        if settings.sceneNumbers { for (i, b) in blocks.enumerated() where b.kind == .scene { n += 1; numbers[i] = n } }
        func paper(_ sheet: NSRect) {
            NSGraphicsContext.saveGraphicsState()
            let s = NSShadow(); s.shadowColor = NSColor.black.withAlphaComponent(0.28); s.shadowBlurRadius = 9; s.shadowOffset = NSSize(width: 0, height: -2); s.set()
            Theme.page.setFill(); sheet.fill()
            NSGraphicsContext.restoreGraphicsState()
        }
        if lead == 1, dirty.minY < g.height + Self.pageGap {
            paper(NSRect(x: 0, y: 0, width: g.width, height: g.height))
            PageRenderer.drawTitlePage(titlePage, g, color: Theme.text)
        }
        let caret = selectedRange().location, k = kind(at: caret), here = rect(ofParagraphAt: caret)

        for p in map.page(at: dirty.minY)...max(map.page(at: dirty.minY), min(map.count - 1, map.page(at: dirty.maxY))) where p < map.count {
            let sheet = NSRect(x: 0, y: map.pageTop(p), width: g.width, height: g.height)
            paper(sheet)
            // Blue, because the app adds these and the writer did not.
            PageRenderer.drawFurniture(pages[p], number: p + 1, geometry: g, origin: sheet.origin, settings: settings, color: Theme.ink)
            for f in pages[p].fragments where f.lines.lowerBound == 0 {
                if let s = numbers[f.block] { PageRenderer.drawSceneNumber(s, geometry: g, y: map.bodyTop(p) + f.y, x: 0, settings: settings, color: Theme.ink) }
                if blocks.indices.contains(f.block), blocks[f.block].bookmark == true { PageRenderer.drawBookmark(at: NSPoint(x: 20, y: map.bodyTop(p) + f.y + 3)) }
            }
        }

        // The lane: where the current element lives on the page.
        guard let r = here else { return }
        let e = Standard.element(k), right = g.width - g.binding - e.indentStart, left = g.outer + e.indentEnd
        Theme.ink.setFill()
        NSRect(x: right + 4.5, y: r.minY + 2, width: 2.5, height: r.height - 4).fill()
        // The far edge, and tab-stop ticks above the column. Full-height guides would cut through other lanes' text.
        Theme.ink.withAlphaComponent(0.35).setFill()
        NSRect(x: left - 6, y: r.minY + 2, width: 1, height: r.height - 4).fill()
        let tick = map.bodyTop(map.page(at: r.minY)) - 18
        for x in [right + 5, left - 6] { NSRect(x: x, y: tick, width: 1.5, height: 8).fill() }
        guard !(k == .scene && settings.sceneNumbers) else { return }
        let label = NSAttributedString(string: Lang.isArabic ? k.arabicName : k.englishName, attributes: [
            .font: NSFont.systemFont(ofSize: 10.5, weight: .medium), .foregroundColor: Theme.ink])
        label.draw(at: NSPoint(x: g.width - g.binding + 18, y: r.minY + 4))
    }
    override func viewDidChangeEffectiveAppearance() { super.viewDidChangeEffectiveAppearance(); needsDisplay = true }
}

/// Keeps the page in the middle when the window is wider than it.
final class CentringClipView: NSClipView {
    override func constrainBoundsRect(_ b: NSRect) -> NSRect {
        var r = super.constrainBoundsRect(b)
        if let d = documentView, r.width > d.frame.width { r.origin.x = (d.frame.width - r.width) / 2 }
        return r
    }
}
