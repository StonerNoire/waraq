import AppKit
import SwiftUI
import UniformTypeIdentifiers

// Everything macOS 10.15 lacks lives here, so the rest of the app is written once.

/// Apple's symbols arrived with macOS 11, and some later. Where one is missing, the same name leads to a drawing in Resources/Icons.
enum Symbol {
    static func image(_ name: String, _ label: String? = nil) -> NSImage? {
        if #available(macOS 11, *), let i = NSImage(systemSymbolName: name, accessibilityDescription: label) { return i }
        guard let u = Bundle.main.url(forResource: name, withExtension: "pdf", subdirectory: "Icons"), let i = NSImage(contentsOf: u) else { return nil }
        i.isTemplate = true; i.size = NSSize(width: 17, height: 17); i.accessibilityDescription = label
        return i
    }
}
struct Icon: View {
    let name: String, size: CGFloat, weight: Font.Weight
    init(_ n: String, _ s: CGFloat = 13, _ w: Font.Weight = .regular) { name = n; size = s; weight = w }
    private var ours: Bool { if #available(macOS 11, *) { return NSImage(systemSymbolName: name, accessibilityDescription: nil) == nil } else { return true } }
    var body: some View {
        if #available(macOS 11, *), !ours {
            Image(systemName: name).font(.system(size: size, weight: weight))
        } else {
            Image(nsImage: Symbol.image(name) ?? NSImage()).renderingMode(.template).resizable().frame(width: size * 1.15, height: size * 1.15)
        }
    }
}

/// A column that builds rows as they scroll into view, where the system can.
struct Rows<Content: View>: View {
    let alignment: HorizontalAlignment, spacing: CGFloat, content: Content
    init(alignment: HorizontalAlignment = .center, spacing: CGFloat, @ViewBuilder _ c: () -> Content) { self.alignment = alignment; self.spacing = spacing; content = c() }
    var body: some View {
        if #available(macOS 11, *) { LazyVStack(alignment: alignment, spacing: spacing) { content } } else { VStack(alignment: alignment, spacing: spacing) { content } }
    }
}

/// As many equal columns as fit.
struct Columns<Item: Identifiable, Cell: View>: View {
    let items: [Item], cell: (Item) -> Cell
    private let least: CGFloat = 230, most: CGFloat = 320, gap: CGFloat = 18
    init(_ i: [Item], @ViewBuilder _ c: @escaping (Item) -> Cell) { items = i; cell = c }
    var body: some View {
        if #available(macOS 11, *) {
            ScrollView { LazyVGrid(columns: [GridItem(.adaptive(minimum: least, maximum: most), spacing: gap)], spacing: gap) { ForEach(items) { cell($0) } }.padding(24) }
        } else {
            GeometryReader { g in
                ScrollView { rows(max(1, Int((g.size.width - 48 + gap) / (least + gap)))).padding(24).frame(width: g.size.width) }
            }
        }
    }
    private func rows(_ n: Int) -> some View {
        VStack(alignment: .leading, spacing: gap) {
            ForEach(Array(stride(from: 0, to: items.count, by: n)), id: \.self) { a in
                HStack(alignment: .top, spacing: gap) {
                    ForEach(items[a..<min(a + n, items.count)]) { cell($0).frame(maxWidth: most) }
                    // Keeps the cards of a short last row as wide as the others.
                    ForEach(0..<max(0, a + n - items.count), id: \.self) { _ in Color.clear.frame(maxWidth: most, maxHeight: 1) }
                }
            }
        }
    }
}

/// Several lines of plain text.
struct TextArea: View {
    @Binding var text: String
    let label: String
    var body: some View {
        if #available(macOS 11, *) { TextEditor(text: $text).font(.system(size: 13)).accessibilityLabel(label) } else { Old(text: $text, label: label) }
    }
    private struct Old: NSViewRepresentable {
        @Binding var text: String
        let label: String
        func makeCoordinator() -> Watcher { Watcher(self) }
        func makeNSView(context: Context) -> NSScrollView {
            let s = NSTextView.scrollableTextView()
            guard let t = s.documentView as? NSTextView else { return s }
            t.font = .systemFont(ofSize: 13); t.isRichText = false; t.allowsUndo = true; t.delegate = context.coordinator; t.setAccessibilityLabel(label)
            s.hasVerticalScroller = false; s.drawsBackground = false
            return s
        }
        func updateNSView(_ s: NSScrollView, context: Context) {
            context.coordinator.view = self
            if let t = s.documentView as? NSTextView, t.string != text { t.string = text }
        }
        final class Watcher: NSObject, NSTextViewDelegate {
            var view: Old
            init(_ v: Old) { view = v }
            func textDidChange(_ n: Notification) { if let t = n.object as? NSTextView { view.text = t.string } }
        }
    }
}

/// Scrolls to the chosen row when it changes. macOS 10.15 can't scroll from SwiftUI, so there the list stays put.
struct Following<ID: Hashable, Content: View>: View {
    let target: ID?, content: Content
    init(_ t: ID?, @ViewBuilder _ c: () -> Content) { target = t; content = c() }
    var body: some View {
        if #available(macOS 11, *) {
            ScrollViewReader { p in ScrollView { content }.onChange(of: target) { t in if let t = t { p.scrollTo(t) } } }
        } else { ScrollView { content } }
    }
}

extension View {
    @ViewBuilder func tip(_ s: String) -> some View { if #available(macOS 11, *) { help(s) } else { self } }
    @ViewBuilder func spoken(_ s: String) -> some View { if #available(macOS 11, *) { accessibilityLabel(s) } else { accessibility(label: Text(s)) } }
    @ViewBuilder func unspoken() -> some View { if #available(macOS 11, *) { accessibilityHidden(true) } else { accessibility(hidden: true) } }
    @ViewBuilder func chosen(_ on: Bool) -> some View { if #available(macOS 11, *) { accessibilityAddTraits(on ? .isSelected : []) } else { accessibility(addTraits: on ? .isSelected : []) } }
    @ViewBuilder func large() -> some View { if #available(macOS 11, *) { controlSize(.large) } else { self } }
}

extension NSSavePanel {
    /// Limits the panel (and the open panel) to files with these endings.
    func only(_ e: [String]) {
        if #available(macOS 11, *) { allowedContentTypes = e.compactMap { UTType(filenameExtension: $0) } } else { allowedFileTypes = e }
    }
}
