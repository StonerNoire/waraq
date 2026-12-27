import AppKit
import Combine
import SwiftUI
import UniformTypeIdentifiers
import WaraqCore

struct SceneItem: Identifiable, Equatable {
    let id: UUID
    let index: Int, block: Int, page: Int, eighths: Int
    /// In pages: 2.5 is halfway down the third page.
    let start: Double, length: Double
    let heading: SceneHeading?
    let text: String
    let color: Int
}

/// What the panels around the page need to know. The text view owns the script; this mirrors it.
@MainActor final class EditorModel: ObservableObject {
    enum Mode: Int { case title, write, cards }
    enum Panel { case none, checker, characters }

    @Published var scenes: [SceneItem] = []
    @Published var issues: [Issue] = []
    @Published var characters: [CharacterStats] = []
    @Published var kind: ElementKind = .action
    @Published var lineEmpty = true
    @Published var scene = -1
    @Published var page = 1
    @Published var pageCount = 1
    @Published var overview = Overview()
    /// Words when the script was opened, to show what this sitting added.
    @Published var openingWords = 0
    /// Where the insertion point is, in pages.
    @Published var position = 0.0
    @Published var zoom = 1.2
    @Published var showTimeline = UserDefaults.standard.object(forKey: "ui.timeline") as? Bool ?? true { didSet { UserDefaults.standard.set(showTimeline, forKey: "ui.timeline") } }
    @Published var typewriter = UserDefaults.standard.bool(forKey: "ui.typewriter") { didSet { UserDefaults.standard.set(typewriter, forKey: "ui.typewriter"); editor.typewriter = typewriter || focus } }
    @Published var whitePaper = UserDefaults.standard.bool(forKey: "ui.whitePaper") { didSet { UserDefaults.standard.set(whitePaper, forKey: "ui.whitePaper"); editor.whitePaper = whitePaper } }
    @Published var mode: Mode = .write
    @Published var showNavigator = true
    @Published var panel: Panel = .none
    @Published var focus = false
    /// The second pane beside the page, for reading one part of the script while writing another.
    @Published var split = false
    /// Goes up with every change to the script.
    @Published var revision = 0
    private var zoomBeforeSplit = 1.2
    @Published var titlePage = TitlePage()
    @Published var meta: [UUID: SceneMeta] = [:]

    let editor = ScriptTextView.make()
    weak var document: ScriptDocument?
    private var checkWork: DispatchWorkItem?

    init() {
        editor.onEdit = { [weak self] in self?.edited() }
        editor.onMove = { [weak self] in self?.moved() }
        editor.onTitlePage = { [weak self] in self?.document?.showTitlePage(nil) }
        editor.typewriter = typewriter; editor.whitePaper = whitePaper
    }

    func load(_ s: Script) {
        titlePage = s.titlePage; editor.titlePage = s.titlePage
        meta = [:]
        var blocks = s.blocks
        for i in blocks.indices where blocks[i].kind == .scene {
            let id = blocks[i].id ?? UUID()
            blocks[i].id = id
            if let m = blocks[i].meta { meta[id] = m }
        }
        editor.load(blocks, settings: s.settings)
        edited(); check(); openingWords = overview.words
    }
    /// The script as it is saved and exported: blank lines left by editing are not part of it.
    var script: Script {
        var s = Script(titlePage: titlePage)
        s.settings = editor.settings
        s.blocks = blocksWithMeta.filter { !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        return s
    }
    private var blocksWithMeta: [Block] {
        editor.blocks.map { b in
            guard let id = b.id, let m = meta[id], !m.isEmpty else { return b }
            var c = b; c.meta = m; return c
        }
    }

    private func edited() {
        revision += 1
        let live = Script(blocks: editor.blocks)
        let lengths = Paginator.eighths(live, pages: editor.pages, lineCounts: editor.lineCounts)
        let spans = Paginator.spans(live, pages: editor.pages)
        var pageOf: [Int: Int] = [:]
        for (p, pg) in editor.pages.enumerated() { for f in pg.fragments where f.lines.lowerBound == 0 { pageOf[f.block] = p + 1 } }
        let items: [SceneItem] = live.sceneRanges.enumerated().map { n, r in
            let b = live.blocks[r.lowerBound], id = b.id ?? UUID()
            return SceneItem(id: id, index: n, block: r.lowerBound, page: pageOf[r.lowerBound] ?? 1, eighths: lengths[n],
                             start: spans[n].start, length: spans[n].length, heading: heading(b.text), text: b.text, color: meta[id]?.color ?? 0)
        }
        // Publishing only real changes keeps typing from redrawing the panels.
        if items != scenes { scenes = items }
        if pageCount != editor.pages.count { pageCount = editor.pages.count }
        moved()
        checkWork?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.check() }
        checkWork = w
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6, execute: w)
    }
    private var headings: [String: SceneHeading?] = [:]
    private func heading(_ t: String) -> SceneHeading? {
        if let h = headings[t] { return h }
        if headings.count > 2000 { headings.removeAll() }
        let h = SceneHeading.parse(t); headings[t] = .some(h)
        return h
    }
    private func moved() {
        let b = editor.currentBlock, k = editor.currentKind
        if kind != k { kind = k }
        let e = !editor.blocks.indices.contains(b) || editor.blocks[b].text.isEmpty
        if lineEmpty != e { lineEmpty = e }
        let s = scenes.last { $0.block <= b }?.index ?? -1
        if scene != s { scene = s }
        let p = (editor.pages.firstIndex { $0.fragments.last.map { $0.block >= b } ?? false } ?? 0) + 1
        if page != p { page = p }
        var at = 0.0
        if editor.pages.indices.contains(p - 1), let f = editor.pages[p - 1].fragments.last(where: { $0.block <= b }) { at = Double(p - 1) + f.y / Standard.bodyHeight }
        if position != at { position = at }
    }
    func check() {
        let s = Script(blocks: editor.blocks)
        let i = Linter.check(s).sorted { ($0.severity.rawValue, $0.block) < ($1.severity.rawValue, $1.block) }
        if i != issues { issues = i }
        let c = Report.characters(s)
        if c != characters { characters = c }
        let o = Report.overview(s)
        if o != overview { overview = o }
    }

    // MARK: Commands

    func fix(_ i: Issue) {
        // The list may be a moment older than the text.
        guard let f = i.fix, Linter.check(Script(blocks: editor.blocks)).contains(i) else { check(); return }
        editor.setText(f, block: i.block); check()
    }
    func fixAll() {
        let r = Linter.applyFixes(Script(blocks: editor.blocks))
        guard r.count > 0 else { return }
        editor.replaceAll(r.script.blocks, actionName: L("تصحيح الكل", "Fix All")); check()
    }
    func moveScene(_ from: Int, to: Int) {
        var s = Script(blocks: editor.blocks)
        s.moveScene(from: from, to: to)
        guard s.blocks != editor.blocks else { return }
        editor.replaceAll(s.blocks, actionName: L("نقل مشهد", "Move Scene"))
    }
    func binding(_ id: UUID) -> Binding<SceneMeta> {
        Binding(get: { [weak self] in self?.meta[id] ?? SceneMeta() }, set: { [weak self] v in
            guard let self = self, self.meta[id] != v else { return }
            let recolour = self.meta[id]?.color != v.color
            self.meta[id] = v
            self.document?.updateChangeCount(.changeDone)
            if recolour { self.edited() }
        })
    }
    func set(titlePage t: TitlePage) {
        guard t != titlePage else { return }
        titlePage = t; editor.titlePage = t; document?.updateChangeCount(.changeDone)
    }
    func change(_ f: (inout ScriptSettings) -> Void) {
        var s = editor.settings; f(&s)
        guard s != editor.settings else { return }
        editor.apply(settings: s); document?.updateChangeCount(.changeDone); edited()
    }
    func setFocus(_ on: Bool) { focus = on; editor.inFocus = on; editor.typewriter = on || typewriter; editor.window?.toolbar?.isVisible = !on; editor.window?.makeFirstResponder(editor) }
    func open(scene i: Int) {
        guard scenes.indices.contains(i) else { return }
        document?.showWriting(nil); editor.go(to: scenes[i].block)
    }
    /// Moves to the text at a position on the timeline.
    func jump(to pos: Double) {
        let p = min(max(0, Int(pos)), editor.pages.count - 1), y = (pos - Double(p)) * Standard.bodyHeight
        guard editor.pages.indices.contains(p), let f = editor.pages[p].fragments.last(where: { $0.y <= y }) ?? editor.pages[p].fragments.first else { return }
        document?.showWriting(nil); editor.go(to: f.block)
    }
    func setZoom(_ z: Double) {
        let v = min(max(z, 0.5), 3)
        editor.enclosingScrollView?.magnification = CGFloat(v)
        if abs(zoom - v) > 0.001 { zoom = v }
    }
    func toggleSplit() {
        if !split { zoomBeforeSplit = zoom }
        split.toggle()
        // The panes have their new widths on the next pass.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in
            guard let self = self, let s = self.editor.enclosingScrollView else { return }
            if !self.split { self.setZoom(self.zoomBeforeSplit) } else if Double(s.frame.width) < Standard.page(self.editor.settings.paper).width * self.zoom + 40 { self.fitWidth() }
        }
    }
    func fitWidth() {
        guard let s = editor.enclosingScrollView else { return }
        setZoom(Double(s.frame.width - 60) / Standard.page(editor.settings.paper).width)
    }
}

@objc(ScriptDocument) @MainActor final class ScriptDocument: NSDocument, NSToolbarDelegate {
    static let type = "com.waraq.script"
    let model = EditorModel()
    private var pendingScript: Script?
    private var watchers = Set<AnyCancellable>()
    private weak var elementPopup: NSPopUpButton?

    override class var autosavesInPlace: Bool { true }
    override class var readableTypes: [String] { [type] }
    override class var writableTypes: [String] { [type] }
    override func writableTypes(for op: NSDocument.SaveOperationType) -> [String] { [Self.type] }
    override func fileNameExtension(forType t: String, saveOperation: NSDocument.SaveOperationType) -> String? { "waraq" }
    override func defaultDraftName() -> String {
        let t = model.titlePage.title.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "/", with: "-")
        return t.isEmpty ? L("سيناريو جديد", "Untitled Script") : t
    }

    override func data(ofType: String) throws -> Data { try model.script.encoded() }
    override func read(from data: Data, ofType: String) throws {
        let s: Script
        do { s = try Script.decode(data) } catch {
            throw NSError(domain: NSCocoaErrorDomain, code: NSFileReadCorruptFileError, userInfo: [
                NSLocalizedDescriptionKey: L("تعذّر فتح الملف", "This file can't be opened"),
                NSLocalizedRecoverySuggestionErrorKey: L("الملف تالف أو ليس من ملفات ورق.", "It is damaged, or it isn't a Waraq script.")])
        }
        // AppKit reads documents on the main thread unless canConcurrentlyReadDocuments says otherwise.
        assumeMain { if windowControllers.isEmpty { pendingScript = s } else { model.load(s) } }
    }
    func start(with s: Script) { pendingScript = s; model.titlePage = s.titlePage }

    override func makeWindowControllers() {
        model.document = self
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1360, height: 880), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        w.minSize = NSSize(width: 760, height: 480)
        w.backgroundColor = Theme.panel; w.titlebarAppearsTransparent = true
        w.toolbarStyle = .expanded; w.tabbingMode = .preferred
        w.contentView = NSHostingView(rootView: RootView(model: model).environment(\.layoutDirection, Lang.direction))
        let t = NSToolbar(identifier: "waraq.main.4"); t.delegate = self; t.displayMode = .iconAndLabel; t.allowsUserCustomization = true; t.autosavesConfiguration = true
        w.toolbar = t
        let c = NSWindowController(window: w)
        c.shouldCascadeWindows = true
        addWindowController(c)
        w.center(); w.setFrameAutosaveName("waraq.script")
        let fresh = pendingScript == nil
        model.load(pendingScript ?? Self.blank); pendingScript = nil
        w.initialFirstResponder = model.editor
        DispatchQueue.main.async { [model] in if fresh { model.editor.startWriting() } else { w.makeFirstResponder(model.editor) } }
        model.$kind.removeDuplicates().sink { [weak self] k in self?.elementPopup?.selectItem(at: ElementKind.allCases.firstIndex(of: k)!) }.store(in: &watchers)
        model.$mode.removeDuplicates().sink { [weak self] m in self?.syncModeControl(m) }.store(in: &watchers)
        (NSApp.delegate as? AppDelegate)?.hideWelcome()
    }
    static var blank: Script { Script(blocks: [Block(.transition, "ظهور تدريجي:"), Block(.scene, "")]) }

    // MARK: Toolbar

    private static let nav = NSToolbarItem.Identifier("nav"), mode = NSToolbarItem.Identifier("mode"), check = NSToolbarItem.Identifier("check")
    private static let people = NSToolbarItem.Identifier("people"), element = NSToolbarItem.Identifier("element"), share = NSToolbarItem.Identifier("export")
    private static let undoItem = NSToolbarItem.Identifier("undo"), redoItem = NSToolbarItem.Identifier("redo"), typing = NSToolbarItem.Identifier("typewriter")
    private static let sheet = NSToolbarItem.Identifier("paper"), line = NSToolbarItem.Identifier("timeline"), focusItem = NSToolbarItem.Identifier("focus"), styles = NSToolbarItem.Identifier("styles"), splitItem = NSToolbarItem.Identifier("split"), marks = NSToolbarItem.Identifier("bookmarks"), showItem = NSToolbarItem.Identifier("show")
    func toolbarDefaultItemIdentifiers(_ t: NSToolbar) -> [NSToolbarItem.Identifier] {
        [Self.nav, Self.undoItem, Self.redoItem, Self.styles, Self.element, Self.marks, .flexibleSpace, Self.mode, .flexibleSpace, Self.splitItem, Self.showItem, Self.typing, Self.focusItem, Self.people, Self.check, Self.share]
    }
    func toolbarAllowedItemIdentifiers(_ t: NSToolbar) -> [NSToolbarItem.Identifier] {
        var seen = Set<NSToolbarItem.Identifier>()
        return (toolbarDefaultItemIdentifiers(t) + [Self.line, Self.sheet, .space, .flexibleSpace]).filter { seen.insert($0).inserted }
    }
    func toolbar(_ t: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier, willBeInsertedIntoToolbar: Bool) -> NSToolbarItem? {
        func button(_ symbol: String, _ label: String, _ a: Selector) -> NSToolbarItem {
            let i = NSToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: symbol, accessibilityDescription: label); i.label = label; i.toolTip = label
            i.target = self; i.action = a; i.isBordered = true
            return i
        }
        func group(_ symbols: [String], _ labels: [String], _ title: String, _ a: Selector) -> NSToolbarItemGroup {
            let g = NSToolbarItemGroup(itemIdentifier: id, images: zip(symbols, labels).map { NSImage(systemSymbolName: $0, accessibilityDescription: $1) ?? NSImage() }, selectionMode: .momentary, labels: labels, target: self, action: a)
            g.label = title; g.toolTip = title
            return g
        }
        switch id {
        case Self.nav: return button("list.number", L("قائمة المشاهد", "Scene List"), #selector(toggleNavigator))
        case Self.line: return button("timeline.selection", L("الخط الزمني", "Timeline"), #selector(toggleTimeline))
        case Self.typing: return button("keyboard", L("آلة كاتبة", "Typewriter"), #selector(toggleTypewriter))
        case Self.focusItem: return button("viewfinder", L("تركيز", "Focus"), #selector(toggleFocus))
        case Self.sheet: return button("circle.lefthalf.filled", L("ورق أبيض", "White Paper"), #selector(toggleWhitePaper))
        case Self.undoItem, Self.redoItem:
            let undo = id == Self.undoItem
            let i = button(undo ? "arrow.uturn.backward" : "arrow.uturn.forward", undo ? L("تراجع", "Undo") : L("إعادة", "Redo"), Selector((undo ? "undo:" : "redo:")))
            i.target = nil
            return i
        case Self.styles: return group(["bold", "underline", "strikethrough"], [L("عريض", "Bold"), L("تحته خط", "Underline"), L("يتوسطه خط", "Strikethrough")], L("النمط", "Styles"), #selector(pickStyle))
        case Self.marks: return group(["chevron.backward", "bookmark", "chevron.forward"], [L("السابقة", "Previous"), L("ضع علامة", "Add or Remove"), L("التالية", "Next")], L("العلامات", "Bookmarks"), #selector(pickBookmark))
        case Self.splitItem: return button("rectangle.split.2x1", L("تقسيم", "Split"), #selector(toggleSplit))
        case Self.showItem:
            let i = NSMenuToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: "eye", accessibilityDescription: L("إظهار", "Show")); i.label = L("إظهار", "Show/Hide"); i.toolTip = i.label
            i.menu = AppDelegate.showMenu(); i.showsIndicator = true
            return i
        case Self.element:
            let p = NSPopUpButton(frame: NSRect(x: 0, y: 0, width: 150, height: 26), pullsDown: false)
            for (n, k) in ElementKind.allCases.enumerated() {
                let m = NSMenuItem(title: L(k.arabicName, k.englishName), action: #selector(pickElement), keyEquivalent: ""); m.tag = n; m.target = self
                p.menu?.addItem(m)
            }
            p.selectItem(at: ElementKind.allCases.firstIndex(of: model.kind)!)
            p.widthAnchor.constraint(equalToConstant: 150).isActive = true
            elementPopup = p
            let i = NSToolbarItem(itemIdentifier: id); i.view = p; i.label = L("العنصر", "Element"); i.toolTip = i.label
            return i
        case Self.people: return button("chart.bar", L("الإحصاءات", "Stats"), #selector(toggleCharacters))
        case Self.check: return button("checkmark.seal", L("المدقق", "Checker"), #selector(toggleChecker))
        case Self.mode:
            let g = NSToolbarItemGroup(itemIdentifier: id, images: ["doc.richtext", "text.alignright", "rectangle.grid.2x2"].map { NSImage(systemSymbolName: $0, accessibilityDescription: nil) ?? NSImage() },
                selectionMode: .selectOne, labels: [L("صفحة العنوان", "Title Page"), L("الكتابة", "Write"), L("البطاقات", "Cards")], target: self, action: #selector(pickMode(_:)))
            g.setSelected(true, at: model.mode.rawValue); g.label = L("طريقة العرض", "View")
            return g
        case Self.share:
            let i = NSMenuToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: "square.and.arrow.up", accessibilityDescription: L("تصدير", "Export")); i.label = L("تصدير", "Export"); i.toolTip = i.label
            i.menu = AppDelegate.exportMenu(); i.showsIndicator = true; i.target = self; i.action = #selector(exportPDF)
            return i
        default: return nil
        }
    }
    private func syncModeControl(_ m: EditorModel.Mode) {
        let g = windowControllers.first?.window?.toolbar?.items.first { $0.itemIdentifier == Self.mode } as? NSToolbarItemGroup
        g?.setSelected(true, at: m.rawValue)
    }

    // MARK: Actions

    @objc func toggleNavigator(_ s: Any?) { model.showNavigator.toggle() }
    @objc func toggleChecker(_ s: Any?) { model.check(); model.panel = model.panel == .checker ? .none : .checker }
    @objc func toggleCharacters(_ s: Any?) { model.check(); model.panel = model.panel == .characters ? .none : .characters }
    @objc func showTitlePage(_ s: Any?) { show(.title) }
    @objc func toggleTimeline(_ s: Any?) { model.showTimeline.toggle() }
    @objc func toggleTypewriter(_ s: Any?) { model.typewriter.toggle() }
    @objc func toggleWhitePaper(_ s: Any?) { model.whitePaper.toggle() }
    @objc func togglePageMarks(_ s: Any?) { model.change { $0.pageMarks.toggle() } }
    @objc func fitWidth(_ s: Any?) { model.fitWidth() }
    @objc func toggleSplit(_ s: Any?) { if model.focus { model.setFocus(false) }; showWriting(nil); model.toggleSplit() }
    @objc func pickStyle(_ g: NSToolbarItemGroup) {
        showWriting(nil); let e = model.editor
        switch g.selectedIndex { case 0: e.toggleBold(nil); case 1: e.underline(nil); default: e.toggleStrike(nil) }
    }
    @objc func pickBookmark(_ g: NSToolbarItemGroup) {
        showWriting(nil); let e = model.editor
        switch g.selectedIndex { case 0: e.previousBookmark(nil); case 1: e.toggleBookmark(nil); default: e.nextBookmark(nil) }
    }
    private func show(_ m: EditorModel.Mode) {
        model.editor.completion.hide()
        if m != .write, model.focus { model.setFocus(false) }
        if model.mode != m { model.mode = m }
        if m == .write { focusEditor() } else { model.editor.window?.makeFirstResponder(nil) }
    }
    @objc func pickMode(_ g: NSToolbarItemGroup) { show(EditorModel.Mode(rawValue: g.selectedIndex) ?? .write) }
    @objc func showWriting(_ s: Any?) { show(.write) }
    @objc func showCards(_ s: Any?) { show(.cards) }
    @objc func toggleFocus(_ s: Any?) { showWriting(nil); model.setFocus(!model.focus) }
    @objc func pickElement(_ m: NSMenuItem) { showWriting(nil); model.editor.setKind(ElementKind.allCases[m.tag]) }
    @objc func toggleSceneNumbers(_ s: Any?) { model.change { $0.sceneNumbers.toggle() } }
    @objc func pickPaper(_ m: NSMenuItem) { model.change { $0.paper = Paper.allCases[m.tag] } }
    @objc func pickDigits(_ m: NSMenuItem) { model.change { $0.digits = DigitStyle.allCases[m.tag] } }
    @objc func fixAll(_ s: Any?) { model.fixAll() }
    @objc func zoomIn(_ s: Any?) { model.setZoom(model.zoom * 1.15) }
    @objc func zoomOut(_ s: Any?) { model.setZoom(model.zoom / 1.15) }
    @objc func zoomReset(_ s: Any?) { model.setZoom(1.2) }
    func focusEditor() { model.editor.window?.makeFirstResponder(model.editor) }

    override func validateMenuItem(_ m: NSMenuItem) -> Bool {
        let s = model.editor.settings
        switch m.action {
        case #selector(toggleSceneNumbers): m.state = s.sceneNumbers ? .on : .off
        case #selector(pickPaper): m.state = Paper.allCases[m.tag] == s.paper ? .on : .off
        case #selector(pickDigits): m.state = DigitStyle.allCases[m.tag] == s.digits ? .on : .off
        case #selector(pickElement): m.state = ElementKind.allCases[m.tag] == model.kind ? .on : .off
        case #selector(toggleFocus): m.state = model.focus ? .on : .off
        case #selector(toggleSplit): m.state = model.split ? .on : .off
        case #selector(toggleNavigator): m.state = model.showNavigator ? .on : .off
        case #selector(showWriting): m.state = model.mode == .write ? .on : .off
        case #selector(showTitlePage): m.state = model.mode == .title ? .on : .off
        case #selector(toggleTimeline): m.state = model.showTimeline ? .on : .off
        case #selector(toggleTypewriter): m.state = model.typewriter ? .on : .off
        case #selector(toggleWhitePaper): m.state = model.whitePaper ? .on : .off
        case #selector(togglePageMarks): m.state = s.pageMarks ? .on : .off
        case #selector(showCards): m.state = model.mode == .cards ? .on : .off
        case #selector(fixAll): return model.issues.contains { $0.fix != nil }
        default: return super.validateMenuItem(m)
        }
        return true
    }

    // MARK: Export and print

    @objc func exportPDF(_ s: Any?) { export("pdf") { PageRenderer.pdf($0) } }
    @objc func exportWord(_ s: Any?) { export("docx") { WordExport.write($0) } }
    @objc func exportFDX(_ s: Any?) { export("fdx") { FDX.write($0) } }
    @objc func exportFountain(_ s: Any?) { export("fountain") { Data(Fountain.write($0).utf8) } }
    private func export(_ ext: String, _ make: @escaping (Script) -> Data) {
        guard let w = windowControllers.first?.window else { return }
        let p = NSSavePanel()
        p.nameFieldStringValue = (displayName as NSString).deletingPathExtension + "." + ext
        if let t = UTType(filenameExtension: ext) { p.allowedContentTypes = [t] }
        p.canCreateDirectories = true
        p.beginSheetModal(for: w) { [weak self] r in
            guard r == .OK, let u = p.url, let self = self else { return }
            do { try make(self.model.script).write(to: u, options: .atomic) } catch { self.presentError(error) }
        }
    }
    override func printOperation(withSettings s: [NSPrintInfo.AttributeKey: Any]) throws -> NSPrintOperation {
        let info = printInfo.copy() as! NSPrintInfo
        info.dictionary().addEntries(from: s)
        let g = Standard.page(model.editor.settings.paper)
        info.paperSize = NSSize(width: g.width, height: g.height)
        info.topMargin = 0; info.bottomMargin = 0; info.leftMargin = 0; info.rightMargin = 0
        guard let op = PDFPrinter.operation(PageRenderer.pdf(model.script), info) else { throw CocoaError(.featureUnsupported) }
        op.jobTitle = displayName
        return op
    }
}
