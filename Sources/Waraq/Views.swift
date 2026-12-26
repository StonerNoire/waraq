import SwiftUI
import UniformTypeIdentifiers
import WaraqCore

struct EditorHost: NSViewRepresentable {
    let editor: ScriptTextView
    func makeNSView(context: Context) -> NSScrollView {
        let s = NSScrollView(), clip = CentringClipView()
        clip.drawsBackground = false
        s.contentView = clip; s.documentView = editor
        s.hasVerticalScroller = true; s.autohidesScrollers = true; s.scrollerStyle = .overlay
        s.drawsBackground = true; s.backgroundColor = Theme.desk; s.borderType = .noBorder
        s.allowsMagnification = true; s.minMagnification = 0.5; s.maxMagnification = 3; s.magnification = 1.2
        s.automaticallyAdjustsContentInsets = false; s.contentInsets = NSEdgeInsets(top: 20, left: 0, bottom: 0, right: 0)
        return s
    }
    func updateNSView(_ v: NSScrollView, context: Context) {}
}

struct Hairline: View { var body: some View { Color(Theme.line).frame(width: 1) } }

struct RootView: View {
    @ObservedObject var model: EditorModel
    var body: some View {
        HStack(spacing: 0) {
            if model.showNavigator, !model.focus { Navigator(model: model).frame(width: 236); Hairline() }
            VStack(spacing: 0) {
                ZStack {
                    EditorHost(editor: model.editor).environment(\.layoutDirection, .leftToRight)
                        .opacity(model.mode == .write ? 1 : 0).allowsHitTesting(model.mode == .write)
                    if model.mode == .cards { CardsView(model: model) }
                }
                if model.mode == .write, !model.focus { ElementBar(model: model) }
            }
            if model.panel != .none, !model.focus {
                Hairline()
                Group { if model.panel == .checker { CheckerView(model: model) } else { CharactersView(model: model) } }.frame(width: 290)
            }
        }
        .background(Color(Theme.panel))
        .foregroundColor(Color(Theme.text))
        .sheet(isPresented: $model.editingTitlePage) {
            TitlePageSheet(model: model, draft: model.titlePage).environment(\.layoutDirection, Lang.direction)
        }
    }
}

// MARK: Scene list

struct Navigator: View {
    @ObservedObject var model: EditorModel
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            PanelTitle(L("المشاهد", "Scenes"), count: model.scenes.count)
            if model.scenes.isEmpty {
                Text(L("اكتب «داخلي.» أو «خارجي.» في أول السطر ليبدأ مشهد جديد.", "Type داخلي. or خارجي. at the start of a line to begin a scene."))
                    .font(.callout).foregroundColor(Color(Theme.muted)).padding(16)
            }
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(spacing: 1) { ForEach(model.scenes) { s in SceneRow(s: s, active: s.index == model.scene) { model.open(scene: s.index) } } }.padding(8)
                }
                .onChange(of: model.scene) { i in if model.scenes.indices.contains(i) { proxy.scrollTo(model.scenes[i].id) } }
            }
            Spacer(minLength: 0)
        }
    }
}

struct SceneRow: View {
    let s: SceneItem, active: Bool, open: () -> Void
    @State private var hover = false
    var body: some View {
        Button(action: open) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(uiNumber(s.index + 1)).font(.system(size: 11).monospacedDigit()).foregroundColor(Color(active ? Theme.ink : Theme.muted)).frame(width: 20, alignment: .trailing)
                VStack(alignment: .leading, spacing: 1) {
                    Text(title).font(Theme.kufi(14)).lineLimit(1).truncationMode(.tail)
                    Text(detail).font(.system(size: 11)).foregroundColor(Color(Theme.muted)).lineLimit(1)
                }
                Spacer(minLength: 0)
                if s.color > 0 { Circle().fill(Color(Theme.cards[min(s.color, Theme.cards.count - 1)])).frame(width: 7, height: 7) }
            }
            .padding(.vertical, 6).padding(.horizontal, 6).contentShape(Rectangle())
            .background(RoundedRectangle(cornerRadius: 6).fill(active ? Color(Theme.ink).opacity(0.12) : hover ? Color(Theme.text).opacity(0.05) : .clear))
        }
        .buttonStyle(.plain).onHover { hover = $0 }
        .help(s.text)
        .accessibilityLabel(L("مشهد \(s.index + 1)، \(s.text)", "Scene \(s.index + 1), \(s.text)"))
    }
    private var title: String { s.heading?.location.isEmpty == false ? s.heading!.location : (s.text.isEmpty ? L("بلا عنوان", "Untitled") : s.text) }
    private var detail: String {
        let len = Paginator.eighthsLabel(s.eighths, Lang.isArabic ? .arabic : .latin)
        let h = [s.heading?.prefix, s.heading?.time].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: "، ")
        return [h, L("ص \(uiNumber(s.page))", "p. \(s.page)"), L("\(len) صفحة", "\(len) pp")].filter { !$0.isEmpty }.joined(separator: "  ")
    }
}

struct PanelTitle: View {
    let title: String, count: Int
    init(_ t: String, count: Int) { title = t; self.count = count }
    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(title).font(Theme.kufi(16))
            Spacer()
            Text(uiNumber(count)).font(.system(size: 12).monospacedDigit()).foregroundColor(Color(Theme.muted))
        }.padding(.horizontal, 16).padding(.top, 12).padding(.bottom, 6)
    }
}

// MARK: Element bar

/// Always shows which lane the writer is in, and where Return and Tab lead from here.
struct ElementBar: View {
    @ObservedObject var model: EditorModel
    var body: some View {
        VStack(spacing: 0) {
            Color(Theme.line).frame(height: 1)
            HStack(spacing: 2) {
                ScrollView(.horizontal, showsIndicators: false) { HStack(spacing: 2) { ForEach(ElementKind.allCases, id: \.self) { k in
                    let on = k == model.kind, n = ElementKind.allCases.firstIndex(of: k)! + 1
                    Button { model.editor.setKind(k); model.editor.window?.makeFirstResponder(model.editor) } label: {
                        Text(L(k.arabicName, k.englishName)).font(Lang.isArabic ? Theme.kufi(13) : .system(size: 11.5)).fixedSize()
                            .foregroundColor(on ? Color(Theme.page) : Color(Theme.text))
                            .padding(.horizontal, 9).frame(height: 24)
                            .background(RoundedRectangle(cornerRadius: 6).fill(on ? Color(Theme.ink) : .clear))
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain).help("\(L(k.arabicName, k.englishName))  ⌘\(n)")
                    .accessibilityAddTraits(on ? .isSelected : [])
                } } }
                Spacer(minLength: 12)
                HStack(spacing: 14) {
                    hint("⏎", Flow.onReturn(model.kind, isEmpty: model.lineEmpty)); hint("⇥", Flow.onTab(model.kind, isEmpty: model.lineEmpty))
                }
                Text(L("صفحة \(uiNumber(model.page)) من \(uiNumber(model.pageCount))", "Page \(model.page) of \(model.pageCount)"))
                    .font(.system(size: 11.5).monospacedDigit()).foregroundColor(Color(Theme.muted)).fixedSize().padding(.leading, 14)
                    .help(L("\(uiNumber(model.words)) كلمة", "\(model.words) words"))
            }
            .padding(.horizontal, 12).frame(height: 38)
        }
        .background(Color(Theme.panel))
    }
    private func hint(_ key: String, _ s: Flow.Step) -> some View {
        let k: ElementKind
        switch s { case .newBlock(let n), .convert(let n): k = n }
        return HStack(spacing: 5) {
            Text(key).font(.system(size: 12)).foregroundColor(Color(Theme.ink))
            Text(L(k.arabicName, k.englishName)).font(.system(size: 11.5)).foregroundColor(Color(Theme.muted))
        }.fixedSize()
    }
}
// MARK: Checker

struct CheckerView: View {
    @ObservedObject var model: EditorModel
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            PanelTitle(L("المدقق", "Checker"), count: model.issues.count)
            if model.issues.isEmpty {
                Text(L("السيناريو مطابق للمعيار.", "This script follows the standard.")).font(.callout).foregroundColor(Color(Theme.muted)).padding(16)
            } else if model.issues.contains(where: { $0.fix != nil }) {
                Button(L("تصحيح \(uiNumber(model.issues.filter { $0.fix != nil }.count)) تلقائيًا", "Fix \(model.issues.filter { $0.fix != nil }.count) automatically")) { model.fixAll() }
                    .padding(.horizontal, 16).padding(.bottom, 6)
            }
            ScrollView {
                LazyVStack(spacing: 1) { ForEach(Array(model.issues.enumerated()), id: \.offset) { _, i in IssueRow(model: model, issue: i) } }.padding(8)
            }
        }
    }
}
struct IssueRow: View {
    let model: EditorModel, issue: Issue
    @State private var hover = false
    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Image(systemName: symbol).font(.system(size: 11, weight: .semibold)).foregroundColor(color).frame(width: 14).padding(.top, 2)
                .accessibilityLabel(issue.severity == .error ? L("خطأ", "Error") : issue.severity == .warning ? L("تنبيه", "Warning") : L("ملاحظة", "Note"))
            VStack(alignment: .leading, spacing: 3) {
                if model.editor.blocks.indices.contains(issue.block) {
                    Text(model.editor.blocks[issue.block].text).font(Font(Theme.font(Standard.bodyFont, bold: false, 13))).lineLimit(1)
                }
                Text(L(issue.ar, issue.en)).font(.system(size: 11.5)).foregroundColor(Color(Theme.muted)).fixedSize(horizontal: false, vertical: true)
                if issue.fix != nil { Button(L("تصحيح", "Fix")) { model.fix(issue) }.buttonStyle(.link).font(.system(size: 11.5)) }
            }
            Spacer(minLength: 0)
        }
        .padding(8).contentShape(Rectangle())
        .background(RoundedRectangle(cornerRadius: 6).fill(hover ? Color(Theme.text).opacity(0.05) : .clear))
        .onHover { hover = $0 }
        .onTapGesture { model.document?.showWriting(nil); model.editor.go(to: issue.block, select: true) }
    }
    private var symbol: String { issue.severity == .error ? "xmark.octagon.fill" : issue.severity == .warning ? "exclamationmark.triangle.fill" : "info.circle" }
    private var color: Color { Color(issue.severity == .error ? Theme.red : issue.severity == .warning ? Theme.amber : Theme.muted) }
}

// MARK: Characters

struct CharactersView: View {
    @ObservedObject var model: EditorModel
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            PanelTitle(L("الشخصيات", "Characters"), count: model.characters.count)
            if model.characters.isEmpty {
                Text(L("تظهر هنا كل شخصية بمجرد أن تتكلم.", "Each character appears here once they speak.")).font(.callout).foregroundColor(Color(Theme.muted)).padding(16)
            }
            let top = max(1, model.characters.first?.words ?? 1)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    ForEach(model.characters, id: \.name) { c in
                        VStack(alignment: .leading, spacing: 4) {
                            Text(c.name).font(Font(Theme.font(Standard.bodyFont, bold: true, 15)))
                            GeometryReader { g in
                                RoundedRectangle(cornerRadius: 2).fill(Color(Theme.ink)).frame(width: max(3, g.size.width * CGFloat(c.words) / CGFloat(top)))
                            }.frame(height: 4).accessibilityHidden(true)
                            Text(L("\(uiNumber(c.words)) كلمة، \(uiNumber(c.speeches)) مرة كلام، \(uiNumber(c.scenes)) مشهد", "\(c.words) words, \(c.speeches) speeches, \(c.scenes) scenes"))
                                .font(.system(size: 11.5)).foregroundColor(Color(Theme.muted))
                        }
                    }
                }.padding(16)
            }
        }
    }
}

// MARK: Cards

struct CardsView: View {
    @ObservedObject var model: EditorModel
    @State private var dragged: Int?
    @State private var target: Int?
    var body: some View {
        ScrollView {
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 230, maximum: 320), spacing: 18)], spacing: 18) {
                ForEach(model.scenes) { s in
                    Card(model: model, s: s, meta: model.binding(s.id))
                        .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color(Theme.ink), lineWidth: target == s.index && dragged != s.index ? 2 : 0))
                        .onDrag { dragged = s.index; return NSItemProvider(object: "\(s.index)" as NSString) }
                        .onDrop(of: [UTType.text], delegate: CardDrop(index: s.index, dragged: $dragged, target: $target) { from, to in
                            // Dropping on a later card places the scene after it.
                            model.moveScene(from, to: from < to ? to + 1 : to)
                        })
                }
            }.padding(24)
        }
        .background(Color(Theme.desk))
        .overlay { if model.scenes.isEmpty { Text(L("لا توجد مشاهد بعد.", "No scenes yet.")).foregroundColor(Color(Theme.muted)) } }
    }
}
struct CardDrop: DropDelegate {
    let index: Int
    @Binding var dragged: Int?
    @Binding var target: Int?
    let move: (Int, Int) -> Void
    func validateDrop(info: DropInfo) -> Bool { dragged != nil }
    func dropEntered(info: DropInfo) { target = index }
    func dropExited(info: DropInfo) { if target == index { target = nil } }
    func dropUpdated(info: DropInfo) -> DropProposal? { DropProposal(operation: .move) }
    func performDrop(info: DropInfo) -> Bool {
        defer { dragged = nil; target = nil }
        guard let d = dragged, d != index else { return false }
        move(d, index); return true
    }
}
struct Card: View {
    let model: EditorModel, s: SceneItem
    @Binding var meta: SceneMeta
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(uiNumber(s.index + 1)).font(.system(size: 12).monospacedDigit()).foregroundColor(Color(Theme.ink))
                Text(s.heading?.standard ?? s.text).font(Theme.kufi(14)).lineLimit(2)
                Spacer(minLength: 0)
            }
            ZStack(alignment: .topLeading) {
                TextEditor(text: $meta.synopsis).font(.system(size: 13)).frame(height: 84).padding(.horizontal, -5)
                if meta.synopsis.isEmpty { Text(L("ماذا يحدث في هذا المشهد؟", "What happens in this scene?")).font(.system(size: 13)).foregroundColor(Color(Theme.muted)).allowsHitTesting(false) }
            }
            HStack(spacing: 6) {
                ForEach(Theme.cards.indices, id: \.self) { i in
                    Button { meta.color = i } label: {
                        Circle().fill(Color(Theme.cards[i])).frame(width: 11, height: 11)
                            .overlay(Circle().stroke(Color(Theme.text), lineWidth: meta.color == i ? 1.5 : 0).padding(-2.5)).padding(3).contentShape(Rectangle())
                    }.buttonStyle(.plain).accessibilityLabel(L("لون \(i + 1)", "Colour \(i + 1)"))
                }
                Spacer()
                Text(L("\(Paginator.eighthsLabel(s.eighths, .arabic)) صفحة", "\(Paginator.eighthsLabel(s.eighths, .latin)) pp")).font(.system(size: 11)).foregroundColor(Color(Theme.muted))
            }
        }
        .padding(14)
        // Matches the text editor's own background, which macOS 12 does not let SwiftUI clear.
        .background(RoundedRectangle(cornerRadius: 8).fill(Color(NSColor.textBackgroundColor)))
        .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color(meta.color > 0 ? Theme.cards[min(meta.color, Theme.cards.count - 1)] : Theme.line), lineWidth: meta.color > 0 ? 1.5 : 1))
        .contextMenu {
            Button(L("فتح في الكتابة", "Open in Write")) { model.document?.showWriting(nil); model.open(scene: s.index) }
            Divider()
            Button(L("نقل إلى الأمام", "Move Earlier")) { model.moveScene(s.index, to: s.index - 1) }.disabled(s.index == 0)
            Button(L("نقل إلى الخلف", "Move Later")) { model.moveScene(s.index, to: s.index + 2) }.disabled(s.index == model.scenes.count - 1)
        }
    }
}

// MARK: Title page

struct TitlePageSheet: View {
    @ObservedObject var model: EditorModel
    @State var draft: TitlePage
    @State private var writers = ""
    private let credits = ["تأليف", "سيناريو وحوار", "قصة وسيناريو وحوار", "سيناريو", "كتابة"]
    var body: some View {
        HStack(spacing: 0) {
            Form {
                field(L("العنوان", "Title"), $draft.title)
                field(L("النوع", "Kind"), $draft.format, L("سيناريو فيلم قصير", "سيناريو فيلم قصير"))
                Picker(L("الصفة", "Credit"), selection: $draft.credit) { ForEach(credits.contains(draft.credit) ? credits : credits + [draft.credit], id: \.self) { Text($0).tag($0) } }
                field(L("الكتّاب", "Writers"), $writers, L("افصل بين الأسماء بفاصلة", "Separate names with commas"))
                if split.count > 1 {
                    Picker(L("طريقة العمل", "They worked"), selection: $draft.writersAreTeam) {
                        Text(L("فريق واحد (&)", "As a team (&)")).tag(true); Text(L("كلٌّ على حدة (و)", "Separately (و)")).tag(false)
                    }.pickerStyle(.radioGroup)
                }
                field(L("مأخوذ عن", "Based on"), $draft.basedOn)
                field(L("المسودة", "Draft"), $draft.draft, L("المسودة الأولى", "المسودة الأولى"))
                field(L("التاريخ", "Date"), $draft.date)
                field(L("للتواصل", "Contact"), $draft.contact)
                HStack {
                    Button(L("تم", "Done")) { save(); model.editingTitlePage = false }.keyboardShortcut(.defaultAction)
                    Button(L("إلغاء", "Cancel")) { model.editingTitlePage = false }.keyboardShortcut(.cancelAction)
                }.padding(.top, 10)
            }
            .padding(24).frame(width: 370)
            Hairline()
            TitlePreview(page: current, paper: model.editor.settings.paper).frame(width: 306, height: 396).padding(28).background(Color(Theme.desk))
        }
        .fixedSize()
        .onAppear { writers = draft.writers.joined(separator: "، ") }
    }
    private func field(_ l: String, _ b: Binding<String>, _ hint: String = "") -> some View { TextField(l, text: b, prompt: Text(hint)) }
    private var split: [String] { writers.components(separatedBy: CharacterSet(charactersIn: ",،")).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty } }
    private var current: TitlePage { var t = draft; t.writers = split; return t }
    private func save() { model.set(titlePage: current) }
}
struct TitlePreview: NSViewRepresentable {
    let page: TitlePage, paper: Paper
    func makeNSView(context: Context) -> Sheet { Sheet() }
    func updateNSView(_ v: Sheet, context: Context) { v.page = page; v.paper = paper; v.needsDisplay = true }
    final class Sheet: NSView {
        var page = TitlePage(), paper = Paper.letter
        override var isFlipped: Bool { true }
        override func draw(_ r: NSRect) {
            let g = Standard.page(paper), s = min(bounds.width / g.width, bounds.height / g.height)
            let t = NSAffineTransform()
            t.translateX(by: (bounds.width - g.width * s) / 2, yBy: 0); t.scale(by: s); t.concat()
            Theme.page.setFill(); NSRect(x: 0, y: 0, width: g.width, height: g.height).fill()
            PageRenderer.drawTitlePage(page, g, color: Theme.text)
        }
    }
}

// MARK: Welcome

struct WelcomeView: View {
    let app: AppDelegate, recents: [URL]
    @State private var over = false
    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                Text("ورق").font(Font(Theme.font(Standard.titleFont, bold: true, 76))).foregroundColor(Color(Theme.ink)).frame(height: 120)
                Text(L("السيناريو العربي بمعيار واحد.", "Arabic screenplays, one standard.")).font(Theme.kufi(17)).padding(.bottom, 26)
                action("square.and.pencil", L("سيناريو جديد", "New script")) { app.newScript(nil) }
                action("doc.badge.arrow.up", L("استيراد من وورد أو فاينل درافت", "Import from Word or Final Draft")) { app.importScript(nil) }
                action("folder", L("فتح…", "Open…")) { NSDocumentController.shared.openDocument(nil) }
                Spacer()
                Text(L("أو أفلت ملفًا هنا.", "Or drop a file here.")).font(.system(size: 11.5)).foregroundColor(Color(Theme.muted))
            }
            .padding(36).frame(width: 400, alignment: .leading).frame(maxHeight: .infinity)
            VStack(alignment: .leading, spacing: 2) {
                Text(L("الأخيرة", "Recent")).font(Theme.kufi(14)).foregroundColor(Color(Theme.muted)).padding(.bottom, 8).padding(.horizontal, 8)
                if recents.isEmpty { Text(L("لا شيء بعد.", "Nothing yet.")).font(.callout).foregroundColor(Color(Theme.muted)).padding(.horizontal, 8) }
                ForEach(recents.prefix(8), id: \.self) { u in
                    Button { NSDocumentController.shared.openDocument(withContentsOf: u, display: true) { _, _, e in if let e = e { NSApp.presentError(e) } } } label: {
                        Text(u.deletingPathExtension().lastPathComponent).lineLimit(1).padding(8).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                    }.buttonStyle(.plain)
                }
                Spacer()
            }
            .padding(.top, 44).padding(24).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading).background(Color(Theme.desk))
        }
        .frame(width: 720, height: 440)
        .background(Color(Theme.panel)).foregroundColor(Color(Theme.text))
        .overlay(Rectangle().stroke(Color(Theme.ink), lineWidth: over ? 3 : 0))
        .onDrop(of: [UTType.fileURL], isTargeted: $over) { items in
            guard let p = items.first else { return false }
            _ = p.loadObject(ofClass: URL.self) { u, _ in
                guard let u = u else { return }
                DispatchQueue.main.async {
                    if u.pathExtension == "waraq" { NSDocumentController.shared.openDocument(withContentsOf: u, display: true) { _, _, _ in } } else { app.importFile(u) }
                }
            }
            return true
        }
        .ignoresSafeArea()
    }
    private func action(_ icon: String, _ t: String, _ f: @escaping () -> Void) -> some View {
        Button(action: f) {
            HStack(spacing: 12) { Image(systemName: icon).foregroundColor(Color(Theme.ink)).frame(width: 20); Text(t).font(.system(size: 14)) }.padding(.vertical, 8).contentShape(Rectangle())
        }.buttonStyle(.plain)
    }
}
