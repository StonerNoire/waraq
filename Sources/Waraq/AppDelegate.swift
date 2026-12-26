import AppKit
import CoreText
import PDFKit
import SwiftUI
import UniformTypeIdentifiers
import WaraqCore

enum PDFPrinter {
    static func operation(_ d: Data, _ info: NSPrintInfo) -> NSPrintOperation? {
        PDFDocument(data: d)?.printOperation(for: info, scalingMode: .pageScaleNone, autoRotate: false)
    }
}

@MainActor final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuItemValidation {
    private var welcome: NSWindow?

    func applicationWillFinishLaunching(_ n: Notification) {
        registerFonts()
        applyAppearance()
        NSApp.mainMenu = mainMenu()
    }
    func applicationDidFinishLaunching(_ n: Notification) {
        NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.main.async { if NSDocumentController.shared.documents.isEmpty { self.showWelcome(nil) } }
    }
    func applicationShouldOpenUntitledFile(_ a: NSApplication) -> Bool { false }
    func applicationShouldHandleReopen(_ a: NSApplication, hasVisibleWindows v: Bool) -> Bool { if !v { showWelcome(nil) }; return true }
    func applicationSupportsSecureRestorableState(_ a: NSApplication) -> Bool { true }

    private func registerFonts() {
        // Info.plist registers them too; this covers running the bare executable from Terminal.
        guard let u = Bundle.main.resourceURL?.appendingPathComponent("Fonts"),
              let f = try? FileManager.default.contentsOfDirectory(at: u, includingPropertiesForKeys: nil) else { return }
        for x in f where x.pathExtension == "ttf" { CTFontManagerRegisterFontsForURL(x as CFURL, .process, nil) }
    }

    // MARK: Welcome window

    @objc func showWelcome(_ s: Any?) {
        if welcome == nil {
            let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 720, height: 440), styleMask: [.titled, .closable, .fullSizeContentView], backing: .buffered, defer: false)
            w.titlebarAppearsTransparent = true; w.titleVisibility = .hidden; w.isMovableByWindowBackground = true; w.isReleasedWhenClosed = false
            w.title = L("ورق", "Waraq"); w.isRestorable = false
            w.standardWindowButton(.miniaturizeButton)?.isHidden = true; w.standardWindowButton(.zoomButton)?.isHidden = true
            welcome = w
        }
        welcome!.contentView = NSHostingView(rootView: WelcomeView(app: self, recents: NSDocumentController.shared.recentDocumentURLs).environment(\.layoutDirection, Lang.direction))
        welcome!.center(); welcome!.makeKeyAndOrderFront(nil)
    }
    func hideWelcome() { welcome?.orderOut(nil) }

    // MARK: Opening

    @objc func newScript(_ s: Any?) { NSDocumentController.shared.newDocument(s) }
    @objc func importScript(_ s: Any?) {
        let p = NSOpenPanel()
        p.allowedContentTypes = ["docx", "fdx", "fountain", "hekaya", "txt"].compactMap { UTType(filenameExtension: $0) }
        p.message = L("اختر ملف وورد أو فاينل درافت أو فاونتن أو حكاية أو نصًا عاديًا", "Choose a Word, Final Draft, Fountain, Hekaya or plain text file")
        p.prompt = L("استيراد", "Import")
        guard p.runModal() == .OK, let u = p.url else { return }
        importFile(u)
    }
    func importFile(_ u: URL) {
        do {
            let d = try Data(contentsOf: u), script: Script
            switch u.pathExtension.lowercased() {
            case "docx": script = try WordImport.read(d)
            case "fdx": script = try FDX.read(d)
            case "fountain", "hekaya": script = Fountain.parse(String(decoding: d, as: UTF8.self))
            default: script = WordImport.readPlainText(String(data: d, encoding: .utf8) ?? String(data: d, encoding: .utf16) ?? String(decoding: d, as: UTF8.self))
            }
            guard !script.blocks.isEmpty else { throw ImportError.unreadable }
            let doc = try ScriptDocument(type: ScriptDocument.type)
            doc.start(with: script)
            NSDocumentController.shared.addDocument(doc)
            doc.makeWindowControllers(); doc.showWindows(); doc.updateChangeCount(.changeDone)
            // Show straight away what the imported script needs.
            if doc.model.issues.contains(where: { $0.severity != .note }) { doc.model.panel = .checker }
        } catch {
            let a = NSAlert()
            a.messageText = L("تعذّر استيراد «\(u.lastPathComponent)»", "“\(u.lastPathComponent)” can't be imported")
            a.informativeText = L("لم يُعثر على نص سيناريو في الملف. إن كان ملف وورد قديمًا (doc) فاحفظه بصيغة docx ثم أعد المحاولة.", "No script text was found in it. If it is an old Word .doc file, save it as .docx and try again.")
            a.runModal()
        }
    }

    // MARK: Appearance and language

    @objc func pickAppearance(_ m: NSMenuItem) { UserDefaults.standard.set(m.tag, forKey: "ui.appearance"); applyAppearance() }
    private func applyAppearance() {
        let t = UserDefaults.standard.integer(forKey: "ui.appearance")
        NSApp.appearance = t == 1 ? NSAppearance(named: .aqua) : t == 2 ? NSAppearance(named: .darkAqua) : nil
    }
    @objc func pickLanguage(_ m: NSMenuItem) {
        let ar = m.tag == 0
        guard ar != Lang.isArabic else { return }
        UserDefaults.standard.set(ar ? "ar" : "en", forKey: "ui.language")
        let a = NSAlert()
        a.messageText = ar ? "أغلق ورق ثم افتحه لتظهر الواجهة بالعربية" : "Quit and reopen Waraq to see it in English"
        a.runModal()
    }
    func validateMenuItem(_ m: NSMenuItem) -> Bool {
        if m.action == #selector(pickAppearance) { m.state = m.tag == UserDefaults.standard.integer(forKey: "ui.appearance") ? .on : .off }
        if m.action == #selector(pickLanguage) { m.state = (m.tag == 0) == (UserDefaults.standard.string(forKey: "ui.language") != "en") ? .on : .off }
        return true
    }

    // MARK: Menus

    static func exportMenu() -> NSMenu {
        let m = NSMenu(title: L("تصدير", "Export"))
        for (t, a) in [(L("PDF…", "PDF…"), #selector(ScriptDocument.exportPDF)), (L("وورد (docx)…", "Word (docx)…"), #selector(ScriptDocument.exportWord)),
                       (L("فاينل درافت (fdx)…", "Final Draft (fdx)…"), #selector(ScriptDocument.exportFDX)), (L("فاونتن (fountain)…", "Fountain…"), #selector(ScriptDocument.exportFountain))] {
            m.addItem(withTitle: t, action: a, keyEquivalent: "")
        }
        return m
    }

    private func mainMenu() -> NSMenu {
        let main = NSMenu()
        func menu(_ title: String, _ build: (NSMenu) -> Void) -> NSMenu {
            let i = NSMenuItem(title: title, action: nil, keyEquivalent: ""), m = NSMenu(title: title)
            build(m); i.submenu = m; main.addItem(i); return m
        }
        @discardableResult func add(_ m: NSMenu, _ t: String, _ a: Selector?, _ k: String = "", _ mods: NSEvent.ModifierFlags = .command, tag: Int = 0) -> NSMenuItem {
            let i = NSMenuItem(title: t, action: a, keyEquivalent: k); i.keyEquivalentModifierMask = mods; i.tag = tag; m.addItem(i); return i
        }
        func sub(_ m: NSMenu, _ t: String, _ build: (NSMenu) -> Void) { let s = NSMenu(title: t); build(s); add(m, t, nil).submenu = s }
        let sep = { NSMenuItem.separator() }

        _ = menu(L("ورق", "Waraq")) { m in
            add(m, L("حول ورق", "About Waraq"), #selector(NSApplication.orderFrontStandardAboutPanel(_:)))
            m.addItem(sep())
            add(m, L("إخفاء ورق", "Hide Waraq"), #selector(NSApplication.hide(_:)), "h")
            add(m, L("إخفاء الآخرين", "Hide Others"), #selector(NSApplication.hideOtherApplications(_:)), "h", [.command, .option])
            m.addItem(sep())
            add(m, L("إنهاء ورق", "Quit Waraq"), #selector(NSApplication.terminate(_:)), "q")
        }
        _ = menu(L("ملف", "File")) { m in
            add(m, L("سيناريو جديد", "New Script"), #selector(NSDocumentController.newDocument(_:)), "n")
            add(m, L("فتح…", "Open…"), #selector(NSDocumentController.openDocument(_:)), "o")
            add(m, L("استيراد…", "Import…"), #selector(importScript), "i", [.command, .shift])
            add(m, L("شاشة البداية", "Welcome Window"), #selector(showWelcome), "0", [.command, .shift])
            m.addItem(sep())
            add(m, L("إغلاق", "Close"), #selector(NSWindow.performClose(_:)), "w")
            add(m, L("حفظ", "Save"), #selector(NSDocument.save(_:)), "s")
            add(m, L("نسخة مكررة", "Duplicate"), #selector(NSDocument.duplicate(_:)), "s", [.command, .shift])
            add(m, L("إعادة التسمية…", "Rename…"), #selector(NSDocument.rename(_:)))
            add(m, L("استعراض كل النسخ السابقة…", "Browse All Versions…"), #selector(NSDocument.browseVersions(_:)))
            m.addItem(sep())
            add(m, L("تصدير", "Export"), nil).submenu = Self.exportMenu()
            add(m, L("تصدير PDF…", "Export PDF…"), #selector(ScriptDocument.exportPDF), "e")
            add(m, L("طباعة…", "Print…"), #selector(NSDocument.printDocument(_:)), "p")
        }
        _ = menu(L("تحرير", "Edit")) { m in
            add(m, L("تراجع", "Undo"), Selector(("undo:")), "z")
            add(m, L("إعادة", "Redo"), Selector(("redo:")), "z", [.command, .shift])
            m.addItem(sep())
            add(m, L("قص", "Cut"), #selector(NSText.cut(_:)), "x")
            add(m, L("نسخ", "Copy"), #selector(NSText.copy(_:)), "c")
            add(m, L("لصق", "Paste"), #selector(NSText.paste(_:)), "v")
            add(m, L("تحديد الكل", "Select All"), #selector(NSText.selectAll(_:)), "a")
            m.addItem(sep())
            let f = #selector(NSResponder.performTextFinderAction(_:))
            add(m, L("بحث…", "Find…"), f, "f", tag: NSTextFinder.Action.showFindInterface.rawValue)
            add(m, L("بحث واستبدال…", "Find and Replace…"), f, "f", [.command, .option], tag: NSTextFinder.Action.showReplaceInterface.rawValue)
            add(m, L("النتيجة التالية", "Find Next"), f, "g", tag: NSTextFinder.Action.nextMatch.rawValue)
            add(m, L("النتيجة السابقة", "Find Previous"), f, "g", [.command, .shift], tag: NSTextFinder.Action.previousMatch.rawValue)
        }
        _ = menu(L("السيناريو", "Script")) { m in
            for (i, k) in ElementKind.allCases.enumerated() { add(m, L(k.arabicName, k.englishName), #selector(ScriptDocument.pickElement), "\(i + 1)", tag: i) }
            m.addItem(sep())
            add(m, L("صفحة العنوان…", "Title Page…"), #selector(ScriptDocument.editTitlePage), "t")
            add(m, L("ترقيم المشاهد", "Scene Numbers"), #selector(ScriptDocument.toggleSceneNumbers))
            sub(m, L("حجم الورق", "Paper Size")) { s in
                add(s, L("ليتر", "US Letter"), #selector(ScriptDocument.pickPaper), tag: 0); add(s, "A4", #selector(ScriptDocument.pickPaper), tag: 1)
            }
            sub(m, L("أرقام الصفحات والمشاهد", "Page and Scene Numerals")) { s in
                add(s, "١ ٢ ٣", #selector(ScriptDocument.pickDigits), tag: 0); add(s, "1 2 3", #selector(ScriptDocument.pickDigits), tag: 1)
            }
            m.addItem(sep())
            add(m, L("المدقق", "Checker"), #selector(ScriptDocument.toggleChecker), "k")
            add(m, L("تصحيح الكل", "Fix All"), #selector(ScriptDocument.fixAll), "k", [.command, .shift])
            add(m, L("الشخصيات", "Characters"), #selector(ScriptDocument.toggleCharacters), "u")
        }
        _ = menu(L("عرض", "View")) { m in
            add(m, L("الكتابة", "Write"), #selector(ScriptDocument.showWriting), "1", [.command, .option])
            add(m, L("البطاقات", "Cards"), #selector(ScriptDocument.showCards), "2", [.command, .option])
            m.addItem(sep())
            add(m, L("قائمة المشاهد", "Scene List"), #selector(ScriptDocument.toggleNavigator), "l")
            add(m, L("وضع التركيز", "Focus Mode"), #selector(ScriptDocument.toggleFocus), "d", [.command, .shift])
            m.addItem(sep())
            add(m, L("تكبير", "Zoom In"), #selector(ScriptDocument.zoomIn), "+")
            add(m, L("تصغير", "Zoom Out"), #selector(ScriptDocument.zoomOut), "-")
            add(m, L("الحجم المعتاد", "Normal Size"), #selector(ScriptDocument.zoomReset), "0")
            m.addItem(sep())
            sub(m, L("المظهر", "Appearance")) { s in
                for (i, t) in [L("حسب النظام", "Match System"), L("فاتح", "Light"), L("داكن", "Dark")].enumerated() { add(s, t, #selector(pickAppearance), tag: i) }
            }
            sub(m, L("اللغة", "Language")) { s in add(s, "العربية", #selector(pickLanguage), tag: 0); add(s, "English", #selector(pickLanguage), tag: 1) }
            add(m, L("ملء الشاشة", "Enter Full Screen"), #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control])
        }
        NSApp.windowsMenu = menu(L("نافذة", "Window")) { m in
            add(m, L("تصغير إلى الشريط", "Minimize"), #selector(NSWindow.performMiniaturize(_:)), "m")
            add(m, L("تكبير النافذة", "Zoom"), #selector(NSWindow.performZoom(_:)))
        }
        return main
    }
}
