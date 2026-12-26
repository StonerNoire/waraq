import Foundation

/// معيار الورق — page geometry, in points (72 = 1 inch).
/// Every number was measured from the reference script. They are Hollywood's margins mirrored for a
/// page that is bound on the right.
public enum Standard {
    public static let bodyFont = "Amiri"
    public static let headingFont = "Reem Kufi"
    public static let titleFont = "Aref Ruqaa"

    public static let lineHeight: Double = 23
    /// The text column has one width and one height on every paper size, so Letter and A4 give the same page count.
    public static let bodyWidth: Double = 432
    public static let bodyHeight: Double = 648
    public static let linesPerPage = 28

    public struct Element {
        public let font: String, size: Double, bold: Bool
        /// Measured from the right (binding) edge of the text column.
        public let indentStart: Double
        /// Measured from the left edge of the text column.
        public let indentEnd: Double
        public let spaceBefore: Double
        public let align: Align
        public var width: Double { Standard.bodyWidth - indentStart - indentEnd }
    }
    public enum Align { case start, center, end }

    public static func element(_ k: ElementKind) -> Element {
        switch k {
        case .scene, .shot: return Element(font: headingFont, size: 17, bold: false, indentStart: 0, indentEnd: 0, spaceBefore: 20, align: .start)
        case .action: return Element(font: bodyFont, size: 15, bold: false, indentStart: 0, indentEnd: 0, spaceBefore: 10, align: .start)
        case .character: return Element(font: bodyFont, size: 15, bold: true, indentStart: 158.4, indentEnd: 0, spaceBefore: 10, align: .start)
        case .parenthetical: return Element(font: bodyFont, size: 15, bold: false, indentStart: 122.4, indentEnd: 64.8, spaceBefore: 0, align: .start)
        case .dialogue: return Element(font: bodyFont, size: 15, bold: false, indentStart: 72, indentEnd: 43.2, spaceBefore: 0, align: .start)
        case .transition: return Element(font: bodyFont, size: 15, bold: false, indentStart: 0, indentEnd: 0, spaceBefore: 14, align: .end)
        case .centered: return Element(font: bodyFont, size: 15, bold: false, indentStart: 0, indentEnd: 0, spaceBefore: 14, align: .center)
        }
    }

    /// An opening «ظهور تدريجي:» sits at the start of the line. Every other transition sits at the end.
    public static func alignment(of b: Block) -> Align {
        if b.kind == .transition, ArabicText.key(b.text).hasPrefix(ArabicText.key("ظهور تدريجي")) { return .start }
        return element(b.kind).align
    }

    public struct Page {
        public let width, height, top, binding, outer: Double
        public var bottom: Double { height - top - Standard.bodyHeight }
    }
    public static func page(_ p: Paper) -> Page {
        switch p {
        case .letter: return Page(width: 612, height: 792, top: 72, binding: 108, outer: 72)
        case .a4: return Page(width: 595, height: 842, top: 90, binding: 98, outer: 65)
        }
    }
}
