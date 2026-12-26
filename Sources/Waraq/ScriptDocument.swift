import AppKit
import SwiftUI
import UniformTypeIdentifiers
import WaraqCore

struct SceneItem: Identifiable, Equatable {
    let id: UUID
    let index: Int, block: Int, page: Int, eighths: Int
    let heading: SceneHeading?
    let text: String
    let color: Int
}

/// What the panels around the page need to know. The text view owns the script; this mirrors it.
@MainActor final class EditorModel: ObservableObject {
    enum Mode { case write, cards }
    enum Panel { case none, checker, characters }

    @Published var scenes: [SceneItem] = []
    @Published var issues: [Issue] = []
    @Published var characters: [CharacterStats] = []
    @Published var kind: ElementKind = .action
    @Published var lineEmpty = true
    @Published var scene = -1
    @Published var page = 1
    @Published var pageCount = 1
    @Published var words = 0
    @Published var mode: Mode = .write
    @Published var showNavigator = true
    @Published var panel: Panel = .none
    @Published var focus = false
    @Published var editingTitlePage = false
    @Published var titlePage = TitlePage()
    @Published var meta: [UUID: SceneMeta] = [:]

    let editor = ScriptTextView.make()
    weak var document: ScriptDocument?
    private var checkWork: DispatchWorkItem?

    init() {
        editor.onEdit = { [weak self] in self?.edited() }
        editor.onMove = { [weak self] in self?.moved() }
    }

    func load(_ s: Script) {
        titlePage = s.titlePage
        meta = [:]
        var blocks = s.blocks
        for i in blocks.indices where blocks[i].kind == .scene {
            let id = blocks[i].id ?? UUID()
            blocks[i].id = id
            if let m = blocks[i].meta { meta[id] = m }
        }
        editor.load(blocks, settings: s.settings)
        edited(); check()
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
        let live = Script(blocks: editor.blocks)
        let lengths = Paginator.eighths(live, pages: editor.pages, lineCounts: editor.lineCounts)
        var pageOf: [Int: Int] = [:]
        for (p, pg) in editor.pages.enumerated() { for f in pg.fragments where f.lines.lowerBound == 0 { pageOf[f.block] = p + 1 } }
        let items: [SceneItem] = live.sceneRanges.enumerated().map { n, r in
            let b = live.blocks[r.lowerBound], id = b.id ?? UUID()
            return SceneItem(id: id, index: n, block: r.lowerBound, page: pageOf[r.lowerBound] ?? 1, eighths: lengths[n],
                             heading: heading(b.text), text: b.text, color: meta[id]?.color ?? 0)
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
    }
    func check() {
        let s = Script(blocks: editor.blocks)
        let i = Linter.check(s).sorted { ($0.severity.rawValue, $0.block) < ($1.severity.rawValue, $1.block) }
        if i != issues { issues = i }
        let c = Report.characters(s)
        if c != characters { characters = c }
        let w = s.blocks.reduce(0) { $0 + ArabicText.words($1.text) }
        if w != words { words = w }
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
        titlePage = t; document?.updateChangeCount(.changeDone)
    }
    func change(_ f: (inout ScriptSettings) -> Void) {
        var s = editor.settings; f(&s)
        guard s != editor.settings else { return }
        editor.apply(settings: s); document?.updateChangeCount(.changeDone); edited()
    }
    func setFocus(_ on: Bool) { focus = on; editor.typewriter = on; editor.window?.toolbar?.isVisible = !on; editor.window?.makeFirstResponder(editor) }
    func open(scene i: Int) {
        guard scenes.indices.contains(i) else { return }
        mode = .write; editor.go(to: scenes[i].block)
    }
}

@objc(ScriptDocument) @MainActor final class ScriptDocument: NSDocument, NSToolbarDelegate {
    static let type = "com.waraq.script"
    let model = EditorModel()
    private var pendingScript: Script?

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
    func start(with s: Script) { pendingScript = s }

    override func makeWindowControllers() {
        model.document = self
        let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1240, height: 820), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        w.minSize = NSSize(width: 760, height: 480)
        w.backgroundColor = Theme.panel; w.titlebarAppearsTransparent = true
        w.toolbarStyle = .unifiedCompact; w.tabbingMode = .preferred
        w.contentView = NSHostingView(rootView: RootView(model: model).environment(\.layoutDirection, Lang.direction))
        let t = NSToolbar(identifier: "waraq.main"); t.delegate = self; t.displayMode = .iconOnly; t.allowsUserCustomization = false
        w.toolbar = t
        let c = NSWindowController(window: w)
        c.shouldCascadeWindows = true
        addWindowController(c)
        w.center(); w.setFrameAutosaveName("waraq.script")
        let fresh = pendingScript == nil
        model.load(pendingScript ?? Self.blank); pendingScript = nil
        w.initialFirstResponder = model.editor
        DispatchQueue.main.async { [model] in if fresh { model.editor.startWriting() } else { w.makeFirstResponder(model.editor) } }
        (NSApp.delegate as? AppDelegate)?.hideWelcome()
    }
    static var blank: Script { Script(blocks: [Block(.transition, "ظهور تدريجي:"), Block(.scene, "")]) }

    // MARK: Toolbar

    private static let nav = NSToolbarItem.Identifier("nav"), mode = NSToolbarItem.Identifier("mode"), check = NSToolbarItem.Identifier("check")
    private static let people = NSToolbarItem.Identifier("people"), cover = NSToolbarItem.Identifier("cover"), share = NSToolbarItem.Identifier("export")
    func toolbarDefaultItemIdentifiers(_ t: NSToolbar) -> [NSToolbarItem.Identifier] { [Self.nav, Self.cover, .flexibleSpace, Self.mode, .flexibleSpace, Self.people, Self.check, Self.share] }
    func toolbarAllowedItemIdentifiers(_ t: NSToolbar) -> [NSToolbarItem.Identifier] { toolbarDefaultItemIdentifiers(t) }
    func toolbar(_ t: NSToolbar, itemForItemIdentifier id: NSToolbarItem.Identifier, willBeInsertedIntoToolbar: Bool) -> NSToolbarItem? {
        func button(_ symbol: String, _ label: String, _ a: Selector) -> NSToolbarItem {
            let i = NSToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: symbol, accessibilityDescription: label); i.label = label; i.toolTip = label
            i.target = self; i.action = a; i.isBordered = true
            return i
        }
        switch id {
        case Self.nav: return button("list.number", L("قائمة المشاهد", "Scene List"), #selector(toggleNavigator))
        case Self.cover: return button("doc.richtext", L("صفحة العنوان", "Title Page"), #selector(editTitlePage))
        case Self.people: return button("person.2", L("الشخصيات", "Characters"), #selector(toggleCharacters))
        case Self.check: return button("checkmark.seal", L("المدقق", "Checker"), #selector(toggleChecker))
        case Self.mode:
            let g = NSToolbarItemGroup(itemIdentifier: id, titles: [L("الكتابة", "Write"), L("البطاقات", "Cards")], selectionMode: .selectOne, labels: nil, target: self, action: #selector(pickMode(_:)))
            g.setSelected(true, at: 0); g.label = L("طريقة العرض", "View")
            return g
        case Self.share:
            let i = NSMenuToolbarItem(itemIdentifier: id)
            i.image = NSImage(systemSymbolName: "square.and.arrow.up", accessibilityDescription: L("تصدير", "Export")); i.label = L("تصدير", "Export"); i.toolTip = i.label
            i.menu = AppDelegate.exportMenu(); i.showsIndicator = true; i.target = self; i.action = #selector(exportPDF)
            return i
        default: return nil
        }
    }
    private func syncModeControl() {
        let g = windowControllers.first?.window?.toolbar?.items.first { $0.itemIdentifier == Self.mode } as? NSToolbarItemGroup
        g?.setSelected(true, at: model.mode == .write ? 0 : 1)
    }

    // MARK: Actions

    @objc func toggleNavigator(_ s: Any?) { model.showNavigator.toggle() }
    @objc func toggleChecker(_ s: Any?) { model.check(); model.panel = model.panel == .checker ? .none : .checker }
    @objc func toggleCharacters(_ s: Any?) { model.check(); model.panel = model.panel == .characters ? .none : .characters }
    @objc func editTitlePage(_ s: Any?) { model.editingTitlePage = true }
    @objc func pickMode(_ g: NSToolbarItemGroup) { model.editor.completion.hide(); model.mode = g.selectedIndex == 1 ? .cards : .write; if model.mode == .write { focusEditor() } }
    @objc func showWriting(_ s: Any?) { model.mode = .write; syncModeControl(); focusEditor() }
    @objc func showCards(_ s: Any?) { model.editor.completion.hide(); model.mode = .cards; syncModeControl() }
    @objc func toggleFocus(_ s: Any?) { showWriting(nil); model.setFocus(!model.focus) }
    @objc func pickElement(_ m: NSMenuItem) { showWriting(nil); model.editor.setKind(ElementKind.allCases[m.tag]) }
    @objc func toggleSceneNumbers(_ s: Any?) { model.change { $0.sceneNumbers.toggle() } }
    @objc func pickPaper(_ m: NSMenuItem) { model.change { $0.paper = Paper.allCases[m.tag] } }
    @objc func pickDigits(_ m: NSMenuItem) { model.change { $0.digits = DigitStyle.allCases[m.tag] } }
    @objc func fixAll(_ s: Any?) { model.fixAll() }
    @objc func zoomIn(_ s: Any?) { zoom(1.15) }
    @objc func zoomOut(_ s: Any?) { zoom(1 / 1.15) }
    @objc func zoomReset(_ s: Any?) { model.editor.enclosingScrollView?.animator().magnification = 1.2 }
    private func zoom(_ f: CGFloat) { if let v = model.editor.enclosingScrollView { v.animator().magnification = min(max(v.magnification * f, 0.5), 3) } }
    func focusEditor() { model.editor.window?.makeFirstResponder(model.editor) }

    override func validateMenuItem(_ m: NSMenuItem) -> Bool {
        let s = model.editor.settings
        switch m.action {
        case #selector(toggleSceneNumbers): m.state = s.sceneNumbers ? .on : .off
        case #selector(pickPaper): m.state = Paper.allCases[m.tag] == s.paper ? .on : .off
        case #selector(pickDigits): m.state = DigitStyle.allCases[m.tag] == s.digits ? .on : .off
        case #selector(pickElement): m.state = ElementKind.allCases[m.tag] == model.kind ? .on : .off
        case #selector(toggleFocus): m.state = model.focus ? .on : .off
        case #selector(toggleNavigator): m.state = model.showNavigator ? .on : .off
        case #selector(showWriting): m.state = model.mode == .write ? .on : .off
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
