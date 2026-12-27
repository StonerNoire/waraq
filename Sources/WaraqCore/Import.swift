import Foundation

/// Opens any file Waraq can bring in. The contents decide, so a wrongly named file still opens or says what is wrong with it.
public enum Import {
    public static let extensions = ["docx", "pdf", "fdx", "fountain", "hekaya", "txt"]

    public static func read(_ d: Data, ext: String) throws -> Script {
        let ext = ext.lowercased(), head = [UInt8](d.prefix(1024))
        func starts(_ s: String) -> Bool { head.starts(with: Array(s.utf8)) }
        if d.isEmpty { throw ImportError.empty }
        if head.starts(with: [0xD0, 0xCF, 0x11, 0xE0]) { throw locked(d) ? ImportError.locked : ImportError.oldWord }
        let script: Script
        if ext == "pdf" || Data(head).range(of: Data("%PDF-".utf8)) != nil { script = try PDFImport.read(d) }
        else if ext == "docx" || starts("PK\u{3}\u{4}") { script = try WordImport.read(d) }
        else if ext == "fdx" { script = try FDX.read(d) }
        else if starts("{\\rtf") || ext == "doc" || ext == "rtf" { throw ImportError.oldWord }
        else {
            let t = text(d)
            guard !t.unicodeScalars.prefix(4000).contains(where: { $0.value == 0 }) else { throw ImportError.unreadable }
            script = ext == "fountain" || ext == "hekaya" ? Fountain.parse(t) : WordImport.readPlainText(t)
        }
        guard script.blocks.contains(where: { !$0.text.isEmpty }) else { throw ImportError.empty }
        return script.tidied()
    }

    /// Word keeps a document with a password in the old kind of container, under this name.
    private static func locked(_ d: Data) -> Bool { d.range(of: Data("EncryptedPackage".utf8.flatMap { [$0, 0] })) != nil }

    /// Text in the encodings Arabic files come in: UTF-8, UTF-16, and Windows Arabic from older programs.
    static func text(_ d: Data) -> String {
        if let s = String(data: d, encoding: .utf8), !s.utf8.contains(0) { return s.hasPrefix("\u{FEFF}") ? String(s.dropFirst()) : s }
        let b = [UInt8](d)
        if b.starts(with: [0xFF, 0xFE]) || b.starts(with: [0xFE, 0xFF]) { return units(Array(b.dropFirst(2)), big: b[0] == 0xFE) }
        // Without a mark: Arabic letters are 06xx, and spaces and Latin 00xx.
        let sample = b.prefix(4000), half = max(1, sample.count / 2)
        for big in [false, true] where sample.enumerated().filter({ ($0.offset % 2 == 0) == big && ($0.element == 6 || $0.element == 0) }).count * 10 > half * 8 { return units(b, big: big) }
        // A few broken bytes in a UTF-8 file, as against a file that never was one.
        let loose = String(decoding: d, as: UTF8.self)
        if loose.unicodeScalars.filter({ $0 == "\u{FFFD}" }).count * 20 < loose.unicodeScalars.count { return loose }
        return String(String.UnicodeScalarView(b.map { $0 < 128 ? Unicode.Scalar($0) : windowsArabic[Int($0) - 128] }))
    }
    private static func units(_ b: [UInt8], big: Bool) -> String {
        String(decoding: stride(from: 0, to: b.count - 1, by: 2).map { big ? UInt16(b[$0]) << 8 | UInt16(b[$0 + 1]) : UInt16(b[$0 + 1]) << 8 | UInt16(b[$0]) }, as: UTF16.self)
    }
    private static let windowsArabic = Array("\u{20AC}\u{67E}\u{201A}\u{192}\u{201E}\u{2026}\u{2020}\u{2021}\u{2C6}\u{2030}\u{679}\u{2039}\u{152}\u{686}\u{698}\u{688}\u{6AF}\u{2018}\u{2019}\u{201C}\u{201D}\u{2022}\u{2013}\u{2014}\u{6A9}\u{2122}\u{691}\u{203A}\u{153}\u{200C}\u{200D}\u{6BA}\u{A0}\u{60C}\u{A2}\u{A3}\u{A4}\u{A5}\u{A6}\u{A7}\u{A8}\u{A9}\u{6BE}\u{AB}\u{AC}\u{AD}\u{AE}\u{AF}\u{B0}\u{B1}\u{B2}\u{B3}\u{B4}\u{B5}\u{B6}\u{B7}\u{B8}\u{B9}\u{61B}\u{BB}\u{BC}\u{BD}\u{BE}\u{61F}\u{6C1}\u{621}\u{622}\u{623}\u{624}\u{625}\u{626}\u{627}\u{628}\u{629}\u{62A}\u{62B}\u{62C}\u{62D}\u{62E}\u{62F}\u{630}\u{631}\u{632}\u{633}\u{634}\u{635}\u{636}\u{D7}\u{637}\u{638}\u{639}\u{63A}\u{640}\u{641}\u{642}\u{643}\u{E0}\u{644}\u{E2}\u{645}\u{646}\u{647}\u{648}\u{E7}\u{E8}\u{E9}\u{EA}\u{EB}\u{649}\u{64A}\u{EE}\u{EF}\u{64B}\u{64C}\u{64D}\u{64E}\u{F4}\u{64F}\u{650}\u{F7}\u{651}\u{F9}\u{652}\u{FB}\u{FC}\u{200E}\u{200F}\u{6D2}".unicodeScalars)
}
