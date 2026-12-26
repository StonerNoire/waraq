import AppKit
import SwiftUI
import WaraqCore

/// `MainActor.assumeIsolated` needs a newer Swift than macOS 12 can run. Same promise, checked at run time.
func assumeMain<T>(_ body: @MainActor () throws -> T) rethrows -> T {
    precondition(Thread.isMainThread)
    return try withoutActuallyEscaping(body) { try unsafeBitCast($0, to: (() throws -> T).self)() }
}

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
    static let desk = dynamic(0xE3E6EA, 0x121417)
    static let panel = dynamic(0xF3F5F7, 0x1A1D21)
    static let page = dynamic(0xFFFFFF, 0x212429)
    static let text = dynamic(0x14161A, 0xE9EAEC)
    static let muted = dynamic(0x5F6773, 0x969EAA)
    static let line = dynamic(0xCDD2D9, 0x30353C)
    static let ink = dynamic(0x2142C7, 0x93A8FF)
    static let red = dynamic(0xC22F1D, 0xFF8A78)
    static let amber = dynamic(0x8F5A00, 0xF0B75A)

    /// Card colours a writer can use to mark a storyline.
    static let cards: [NSColor] = [line, dynamic(0x2142C7, 0x93A8FF), dynamic(0x0F7B6C, 0x5CCDB9), dynamic(0xB7791F, 0xF0B75A), dynamic(0xC22F1D, 0xFF8A78), dynamic(0x7A3E9D, 0xCB97EA)]
    static func font(_ name: String, bold: Bool, _ size: CGFloat) -> NSFont {
        let ps = [Standard.bodyFont: "Amiri", Standard.headingFont: "ReemKufi", Standard.titleFont: "ArefRuqaa"][name] ?? name
        return NSFont(name: ps + (bold ? "-Bold" : "-Regular"), size: size) ?? .systemFont(ofSize: size, weight: bold ? .bold : .regular)
    }
    static func kufi(_ size: CGFloat) -> Font { Font(font(Standard.headingFont, bold: false, size)) }
}
extension Color { init(_ c: NSColor) { self.init(nsColor: c) } }

/// Paragraph and character attributes for each element.
enum Style {
    static let kind = NSAttributedString.Key("waraq.kind")
    static let id = NSAttributedString.Key("waraq.id")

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
        return NSAttributedString(string: b.text.replacingOccurrences(of: "\n", with: "\u{2028}"), attributes: [
            .foregroundColor: color, .font: Theme.font(e.font, bold: e.bold, e.size),
            .paragraphStyle: paragraph(b.kind, align: Standard.alignment(of: b), start: 0, end: 0, spaceBefore: 0),
        ])
    }
}
