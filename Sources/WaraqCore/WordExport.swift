import Foundation

/// Writes a .docx laid out exactly like the reference script, with real named styles so the file stays editable.
public enum WordExport {
    static let styleIDs: [ElementKind: String] = [
        .scene: "WScene", .action: "WAction", .character: "WCharacter", .parenthetical: "WParenthetical",
        .dialogue: "WDialogue", .transition: "WTransition", .shot: "WShot", .centered: "WCentered",
    ]

    public static func write(_ s: Script) -> Data {
        let page = Standard.page(s.settings.paper)
        func tw(_ v: Double) -> Int { Int((v * 20).rounded()) }
        func fonts(_ f: String) -> String { "<w:rFonts w:ascii=\"\(f)\" w:hAnsi=\"\(f)\" w:cs=\"\(f)\" w:eastAsia=\"\(f)\"/>" }
        func size(_ p: Double) -> String { let v = Int(p * 2); return "<w:sz w:val=\"\(v)\"/><w:szCs w:val=\"\(v)\"/>" }
        func runs(_ t: String, _ rpr: String = "") -> String {
            "<w:r><w:rPr>\(rpr)<w:rtl/></w:rPr>" + t.components(separatedBy: "\n")
                .map { "<w:t xml:space=\"preserve\">\(xmlEscape($0))</w:t>" }.joined(separator: "<w:br/>") + "</w:r>"
        }
        let lh = tw(Standard.lineHeight)

        var styles = "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:pPr><w:widowControl/><w:bidi/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"\(lh)\" w:lineRule=\"exact\"/><w:jc w:val=\"left\"/></w:pPr><w:rPr>\(fonts(Standard.bodyFont))\(size(15))</w:rPr></w:style>"
        for k in ElementKind.allCases {
            let e = Standard.element(k)
            let jc = e.align == .center ? "center" : e.align == .end ? "right" : "left"
            let next = [.dialogue, .action].contains(k) ? "" : "<w:keepNext/>"
            styles += "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"\(styleIDs[k]!)\"><w:name w:val=\"\(k.arabicName)\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr>"
                + (k.isHeading || k == .character || k == .parenthetical ? next : "") + (k == .dialogue ? "" : "<w:keepLines/>")
                + "<w:spacing w:before=\"\(tw(e.spaceBefore))\"/><w:ind w:left=\"\(tw(e.indentStart))\" w:right=\"\(tw(e.indentEnd))\"/><w:jc w:val=\"\(jc)\"/>"
                + (k == .scene ? "<w:outlineLvl w:val=\"0\"/>" : "") + "</w:pPr><w:rPr>\(fonts(e.font))\(e.bold ? "<w:b/><w:bCs/>" : "")\(size(e.size))</w:rPr></w:style>"
        }

        let w = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
        let geometry = "<w:pgSz w:w=\"\(tw(page.width))\" w:h=\"\(tw(page.height))\"/><w:pgMar w:top=\"\(tw(page.top))\" w:right=\"\(tw(page.binding))\" w:bottom=\"\(tw(page.bottom))\" w:left=\"\(tw(page.outer))\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>"
        var body = ""
        for l in TitleLayout.lines(s.titlePage) {
            let jc = l.center ? "center" : "left"
            body += "<w:p><w:pPr><w:bidi/><w:spacing w:before=\"\(tw(l.spaceBefore))\"" + (l.size > 20 ? " w:line=\"240\" w:lineRule=\"auto\"" : "") + "/><w:jc w:val=\"\(jc)\"/></w:pPr>"
                + runs(l.text, fonts(l.font) + (l.bold ? "<w:b/><w:bCs/>" : "") + size(l.size)) + "</w:p>"
        }
        if !body.isEmpty { body += "<w:p><w:pPr><w:sectPr>\(geometry)</w:sectPr></w:pPr></w:p>" }
        var n = 0
        for (i, b) in s.blocks.enumerated() {
            var text = b.text
            let styled = b.kind.takesEmphasis && b.emphasis != nil
            if b.kind == .scene { n += 1; if s.settings.sceneNumbers { text = localizedDigits("\(n)", s.settings.digits) + ". " + text } }
            let over = b.kind == .transition && Standard.alignment(of: b) == .start ? "<w:jc w:val=\"left\"/>" : ""
            body += "<w:p><w:pPr><w:pStyle w:val=\"\(styleIDs[b.kind]!)\"/><w:bidi/>\(i == 0 ? "<w:spacing w:before=\"0\"/>" : "")\(over)</w:pPr>\(styled ? b.runs.map { runs($0.text, ($0.bold ? "<w:b/><w:bCs/>" : "") + ($0.strike ? "<w:strike/>" : "") + ($0.underline ? "<w:u w:val=\"single\"/>" : "")) }.joined() : runs(text))</w:p>"
        }
        body += "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId2\"/>\(geometry)<w:pgNumType w:start=\"1\"/><w:titlePg/></w:sectPr>"

        let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n"
        let ct = "application/vnd.openxmlformats-officedocument.wordprocessingml."
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/"
        func rels(_ r: [(String, String)]) -> String {
            head + "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
                + r.enumerated().map { "<Relationship Id=\"rId\($0 + 1)\" Type=\"\(rel)\($1.0)\" Target=\"\($1.1)\"/>" }.joined() + "</Relationships>"
        }
        let files: [(String, String)] = [
            ("[Content_Types].xml", head + "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"\(ct)document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"\(ct)styles+xml\"/><Override PartName=\"/word/header1.xml\" ContentType=\"\(ct)header+xml\"/></Types>"),
            ("_rels/.rels", rels([("officeDocument", "word/document.xml")])),
            ("word/_rels/document.xml.rels", rels([("styles", "styles.xml"), ("header", "header1.xml")])),
            ("word/styles.xml", head + "<w:styles \(w)>\(styles)</w:styles>"),
            ("word/header1.xml", head + "<w:hdr \(w)><w:p><w:pPr><w:bidi/><w:jc w:val=\"right\"/></w:pPr><w:r><w:rPr><w:rtl/></w:rPr><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:rPr><w:rtl/></w:rPr><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r><w:rPr><w:rtl/></w:rPr><w:fldChar w:fldCharType=\"end\"/></w:r><w:r><w:rPr><w:rtl/></w:rPr><w:t>.</w:t></w:r></w:p></w:hdr>"),
            ("word/document.xml", head + "<w:document \(w)><w:body>\(body)</w:body></w:document>"),
        ]
        return Zip.write(files.map { ($0.0, Data($0.1.utf8)) })
    }
}

/// The title page as a list of positioned lines, shared by the PDF, the Word export and the editor preview.
public enum TitleLayout {
    public struct Line { public let text: String, font: String, size: Double, bold: Bool, center: Bool, spaceBefore: Double }
    public static func lines(_ t: TitlePage) -> [Line] {
        guard !t.isEmpty else { return [] }
        let body = Standard.bodyFont
        var o = [Line(text: t.title, font: Standard.titleFont, size: t.title.count > 14 ? 42 : 60, bold: true, center: true, spaceBefore: 150)]
        if !t.format.isEmpty { o.append(Line(text: t.format, font: Standard.headingFont, size: 16, bold: false, center: true, spaceBefore: 10)) }
        if !t.writers.isEmpty {
            o.append(Line(text: t.credit, font: body, size: 15, bold: false, center: true, spaceBefore: 50))
            o.append(Line(text: t.writersLine, font: body, size: 15, bold: false, center: true, spaceBefore: 6))
        }
        if !t.basedOn.isEmpty { o.append(Line(text: t.basedOn, font: body, size: 15, bold: false, center: true, spaceBefore: 30)) }
        var gap = 120.0
        for x in [t.draft, t.date] + t.contact.components(separatedBy: "\n") where !x.isEmpty {
            o.append(Line(text: x, font: body, size: 15, bold: false, center: false, spaceBefore: gap)); gap = 0
        }
        return o
    }
}
