import AppKit
import SwiftUI
import WaraqCore

/// `MainActor.assumeIsolated` needs a newer Swift than macOS 12 can run. Same promise, checked at run time.
/// `runOnMain` is `runNow` in WaraqCore under a stricter type. Casting the closure instead makes Swift look up MainActor
/// while the app runs, and macOS 10.15 and 11 don't have it: the app would crash there.
func assumeMain(_ body: @MainActor () -> Void) {
    precondition(Thread.isMainThread)
    runOnMain(body)
}
@_silgen_name("waraq_run_now") private func runOnMain(_ body: @MainActor () -> Void)

/// The interface is Arabic first. English is a choice in the View menu.
enum Lang {
    static let isArabic = UserDefaults.standard.string(forKey: "ui.language") != "en"
    static func applyAtLaunch() {
        UserDefaults.standard.set([isArabic ? "ar" : "en"], forKey: "AppleLanguages")
        UserDefaults.standard.set(isArabic, forKey: "AppleTextDirection")
        UserDefaults.standard.set(isArabic, forKey: "NSForceRightToLeftWritingDirection")
    }
    static var direction: LayoutDirection { isArabic ? .rightToLeft : .leftToRight }
}
func L(_ ar: String, _ en: String) -> String { Lang.isArabic ? ar : en }
func uiNumber(_ n: Int) -> String { localizedDigits("\(n)", Lang.isArabic ? .arabic : .latin) }

/// Black is the writer's. Blue ink is the app's. Everything Waraq adds to the page (caret, lane, labels, numbers on
/// screen) is blue; everything the writer wrote is black. Red appears only when something breaks the standard.
enum Theme {
    static func dynamic(_ light: UInt32, _ dark: UInt32) -> NSColor {
        func c(_ h: UInt32) -> NSColor {
            NSColor(srgbRed: CGFloat(h >> 16 & 255) / 255, green: CGFloat(h >> 8 & 255) / 255, blue: CGFloat(h & 255) / 255, alpha: 1)
        }
        return NSColor(name: nil) { $0.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua ? c(dark) : c(light) }
    }
    static let desk = dynamic(0xDDE1E6, 0x0F1114)
    static let darkDesk = NSColor(srgbRed: 15 / 255, green: 17 / 255, blue: 20 / 255, alpha: 1)
    static let panel = dynamic(0xF3F5F7, 0x1C1F24)
    static let page = dynamic(0xFFFFFF, 0x2B2F36)
    static let text = dynamic(0x14161A, 0xF1F2F4)
    static let muted = dynamic(0x5F6773, 0x969EAA)
    static let line = dynamic(0xCDD2D9, 0x363B43)
    static let ink = dynamic(0x2142C7, 0x93A8FF)
    static let red = dynamic(0xC22F1D, 0xFF8A78)
    static let amber = dynamic(0x8F5A00, 0xF0B75A)

    /// Card colours a writer can use to mark a storyline.
    static let cards: [NSColor] = [line, dynamic(0x2142C7, 0x93A8FF), dynamic(0x0F7B6C, 0x5CCDB9), dynamic(0xB7791F, 0xF0B75A), dynamic(0xC22F1D, 0xFF8A78), dynamic(0x7A3E9D, 0xCB97EA)]
    static func font(_ name: String, bold: Bool, _ size: CGFloat) -> NSFont {
        let ps = [Standard.bodyFont: "Amiri", Standard.headingFont: "ReemKufi", Standard.titleFont: "ArefRuqaa"][name] ?? name
        return NSFont(name: ps + (bold ? "-Bold" : "-Regular"), size: size) ?? .systemFont(ofSize: size, weight: bold ? .bold : .regular)
    }
    /// The interface speaks in the Mac's own typeface, which is SF Arabic for Arabic. The screenplay fonts stay on the page.
    static func ui(_ size: CGFloat, _ w: Font.Weight = .semibold) -> Font { .system(size: size, weight: w) }
}

/// Paragraph and character attributes for each element.
enum Style {
    static let kind = NSAttributedString.Key("waraq.kind")
    static let id = NSAttributedString.Key("waraq.id")
    static let bold = NSAttributedString.Key("waraq.bold")
    static let underline = NSAttributedString.Key("waraq.underline")
    static let strike = NSAttributedString.Key("waraq.strike")
    static let bookmark = NSAttributedString.Key("waraq.bookmark")

    static func marks(_ k: ElementKind, bold b: Bool, underline u: Bool, strike s: Bool) -> [NSAttributedString.Key: Any] {
        let e = Standard.element(k)
        var a: [NSAttributedString.Key: Any] = [:]
        if b { a[bold] = true; a[.font] = Theme.font(e.font, bold: true, e.size) }
        if u { a[underline] = true; a[.underlineStyle] = NSUnderlineStyle.single.rawValue }
        if s { a[strike] = true; a[.strikethroughStyle] = NSUnderlineStyle.single.rawValue }
        return a
    }
    static func apply(_ e: [Emphasis]?, _ k: ElementKind, to s: NSMutableAttributedString, at origin: Int) {
        guard k.takesEmphasis else { return }
        for x in e ?? [] where origin + x.end <= s.length { s.addAttributes(marks(k, bold: x.bold, underline: x.underline, strike: x.strike), range: NSRange(location: origin + x.start, length: x.length)) }
    }
    static func emphasis(in s: NSAttributedString, _ r: NSRange) -> [Emphasis]? {
        var o: [Emphasis] = []
        s.enumerateAttributes(in: r, options: []) { a, x, _ in
            let b = a[bold] != nil, u = a[underline] != nil, k = a[strike] != nil
            if b || u || k { o.append(Emphasis(start: x.location - r.location, length: x.length, bold: b, underline: u, strike: k)) }
        }
        return Emphasis.tidy(o, length: r.length)
    }

    static func paragraph(_ k: ElementKind, align: Standard.Align, start: Double, end: Double, spaceBefore: Double) -> NSParagraphStyle {
        let e = Standard.element(k), p = NSMutableParagraphStyle()
        p.baseWritingDirection = .rightToLeft
        // Indents follow the writing direction: "head" is the right edge here.
        p.firstLineHeadIndent = start + e.indentStart; p.headIndent = start + e.indentStart
        p.tailIndent = -(end + e.indentEnd)
        p.minimumLineHeight = Standard.lineHeight; p.maximumLineHeight = Standard.lineHeight
        p.paragraphSpacingBefore = spaceBefore
        p.alignment = align == .center ? .center : align == .end ? .left : .right
        p.lineBreakMode = .byWordWrapping
        return p
    }
    static func editor(_ k: ElementKind, text: String, paper: Paper, id uuid: UUID? = nil) -> [NSAttributedString.Key: Any] {
        let e = Standard.element(k), g = Standard.page(paper)
        var a: [NSAttributedString.Key: Any] = [
            kind: k.rawValue, .foregroundColor: Theme.text, .font: Theme.font(e.font, bold: e.bold, e.size),
            .paragraphStyle: paragraph(k, align: Standard.alignment(of: Block(k, text)), start: g.binding, end: g.outer, spaceBefore: e.spaceBefore),
        ]
        if let u = uuid { a[Style.id] = u.uuidString }
        return a
    }
    static func printed(_ b: Block, color: NSColor) -> NSAttributedString {
        let e = Standard.element(b.kind)
        let s = NSMutableAttributedString(string: b.text.replacingOccurrences(of: "\n", with: "\u{2028}"), attributes: [
            .foregroundColor: color, .font: Theme.font(e.font, bold: e.bold, e.size),
            .paragraphStyle: paragraph(b.kind, align: Standard.alignment(of: b), start: 0, end: 0, spaceBefore: 0),
        ])
        apply(b.emphasis, b.kind, to: s, at: 0)
        return s
    }
}
