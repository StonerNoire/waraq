import XCTest
@testable import WaraqCore

final class CoreTests: XCTestCase {
    func B(_ k: ElementKind, _ t: String) -> Block { Block(k, t) }

    func reference() throws -> Script {
        guard let u = Bundle.module.url(forResource: "Fixtures/reference", withExtension: "docx") else { throw XCTSkip("reference.docx not present") }
        return try WordImport.read(Data(contentsOf: u))
    }
    func counts(_ s: Script) -> [ElementKind: Int] { Dictionary(s.blocks.map { ($0.kind, 1) }, uniquingKeysWith: +) }

    // MARK: Reference script

    func testReferenceImportsExactly() throws {
        let s = try reference(), c = counts(s)
        XCTAssertEqual(c[.scene], 11); XCTAssertEqual(c[.shot], 2); XCTAssertEqual(c[.action], 100)
        XCTAssertEqual(c[.character], 45); XCTAssertEqual(c[.parenthetical], 3); XCTAssertEqual(c[.dialogue], 45)
        XCTAssertEqual(c[.transition], 2); XCTAssertEqual(c[.centered], 1)
        // The expected title page sits beside the script, and is git-ignored with it.
        let t = try XCTUnwrap(Bundle.module.url(forResource: "Fixtures/reference-title", withExtension: "json"))
        XCTAssertEqual(s.titlePage, try JSONDecoder().decode(TitlePage.self, from: Data(contentsOf: t)))
    }
    /// The imported script must break its pages where Word does. Line counts were measured with the same fonts.
    func testReferencePagesMatchWord() throws {
        let s = try reference()
        guard let u = Bundle.module.url(forResource: "Fixtures/reference-lines", withExtension: "json") else { throw XCTSkip("no reference") }
        let n = try JSONDecoder().decode([Int].self, from: Data(contentsOf: u))
        XCTAssertEqual(n.count, s.blocks.count); XCTAssertFalse(s.settings.pageMarks)
        let pages = Paginator.paginate(s.blocks, lineCounts: n, marks: s.settings.pageMarks)
        for (i, p) in pages.enumerated() { let f = p.fragments[0]; print("LINT page", i + 1, f.block, f.lines, s.blocks[f.block].text.prefix(30).replacingOccurrences(of: "\n", with: "/")) }
        XCTAssertEqual(pages.count, 18)
        // Block and line at the top of every page, read off the Word file.
        let tops = pages.map { [$0.fragments[0].block, $0.fragments[0].lines.lowerBound] }
        XCTAssertEqual(tops, [[0, 0], [14, 0], [24, 2], [33, 5], [41, 0], [47, 3], [59, 0], [70, 0], [84, 0], [96, 6], [106, 0], [121, 0], [129, 5], [141, 0], [155, 0], [166, 0], [183, 0], [195, 0]])
        let spans = Paginator.spans(s, pages: pages)
        XCTAssertEqual(spans.count, 11)
        for (a, b) in zip(spans, spans.dropFirst()) { XCTAssertEqual(a.start + a.length, b.start, accuracy: 1e-9) }
        let o = Report.overview(s)
        XCTAssertEqual([o.scenes, o.interior + o.exterior, o.day + o.night + o.otherTime], [11, 11, 11]); XCTAssertGreaterThan(o.dialogueWords, 0)
    }
    func testTitleSheetShiftsPages() {
        let p = [Paginator.Page(), Paginator.Page()]
        let a = PageMap(pages: p, paper: .letter, gap: 28), b = PageMap(pages: p, paper: .letter, gap: 28, lead: 1)
        XCTAssertEqual(b.place(0, height: 23), a.place(0, height: 23) + b.stride); XCTAssertEqual(b.totalHeight, a.totalHeight + b.stride)
        XCTAssertEqual(b.page(at: 10), 0); XCTAssertEqual(b.page(at: b.stride + 10), 0); XCTAssertEqual(b.page(at: 2 * b.stride + 10), 1)
    }
    func testEmphasis() throws {
        let t = "قف مكانك الآن\nولا تتحرك", s = Script(blocks: [
            B(.scene, "داخلي. مكتب - ليل"),
            Block(.action, "صوت طرق عنيف على الباب.", emphasis: [Emphasis(start: 4, length: 3, bold: true), Emphasis(start: 8, length: 4, bold: true, underline: true)]),
            B(.character, "منال"), Block(.dialogue, t, emphasis: [Emphasis(start: 3, length: 5, underline: true), Emphasis(start: 14, length: 3, bold: true)]),
            Block(.centered, "النهاية", emphasis: [Emphasis(start: 0, length: 7, bold: true, underline: true)])])
        XCTAssertEqual(s.blocks[3].runs.map(\.text).joined(), t)
        XCTAssertEqual(try WordImport.read(WordExport.write(s)).blocks, s.blocks, "docx")
        XCTAssertEqual(Fountain.parse(Fountain.write(s)).blocks, s.blocks, "fountain")
        XCTAssertEqual(try FDX.read(FDX.write(s)).blocks, s.blocks, "fdx")
        XCTAssertEqual(try Script.decode(s.encoded()), s)
        // Fountain has no strikeout; the others keep it. Bookmarks live only in Waraq's own files.
        var k = s; k.blocks[1].emphasis = [Emphasis(start: 0, length: 3, bold: true, strike: true), Emphasis(start: 4, length: 3, strike: true)]
        XCTAssertEqual(try WordImport.read(WordExport.write(k)).blocks, k.blocks)
        XCTAssertEqual(try FDX.read(FDX.write(k)).blocks, k.blocks)
        XCTAssertNil(Fountain.parse(Fountain.write(k)).blocks[1].emphasis?.first { $0.strike })
        k.blocks[1].bookmark = true
        XCTAssertEqual(try Script.decode(k.encoded()), k)
        let e = Emphasis.tidy([Emphasis(start: 0, length: 5, bold: true), Emphasis(start: 5, length: 90, bold: true), Emphasis(start: 2, length: 0, underline: true)], length: 9)
        XCTAssertEqual(e, [Emphasis(start: 0, length: 9, bold: true)])
        XCTAssertNil(Emphasis.tidy([Emphasis(start: 20, length: 3, bold: true)], length: 9))
    }
    /// Files Waraq wrote come back element for element, even where the wording alone would mislead.
    func testOwnWordFilesAreExact() throws {
        let s = Script(blocks: [B(.action, "داخلي. ليست عنوانًا - ليل"), B(.scene, "سطح"), B(.dialogue, "سطر وحيد"), B(.character, "منال (تابع)"), B(.shot, "يد منال"), B(.character, "عمر")])
        XCTAssertEqual(try WordImport.read(WordExport.write(s)).blocks, s.blocks)
    }
    func testOldSettingsOpen() throws {
        let d = Data(#"{"version":1,"titlePage":{"title":"","format":"","credit":"","writers":[],"writersAreTeam":false,"basedOn":"","draft":"","date":"","contact":""},"settings":{"paper":"a4","digits":"latin","sceneNumbers":true},"blocks":[]}"#.utf8)
        let s = try Script.decode(d)
        XCTAssertEqual(s.settings.paper, .a4); XCTAssertTrue(s.settings.sceneNumbers); XCTAssertTrue(s.settings.pageMarks)
    }
    func testReferenceRoundTrips() throws {
        let s = try reference()
        XCTAssertEqual(try WordImport.read(WordExport.write(s)), s, "docx")
        let f = Fountain.parse(Fountain.write(s))
        XCTAssertEqual(f.blocks, s.blocks, "fountain"); XCTAssertEqual(f.titlePage, s.titlePage, "fountain")
        XCTAssertEqual(try FDX.read(FDX.write(s)).blocks, s.blocks, "fdx")
        XCTAssertEqual(try Script.decode(s.encoded()), s, "native")
        for (n, d) in [("ref.docx", WordExport.write(s)), ("ref.fdx", FDX.write(s)), ("ref.fountain", Data(Fountain.write(s).utf8)), ("ref.json", try s.encoded())] {
            if let dir = ProcessInfo.processInfo.environment["WARAQ_OUT"] { try d.write(to: URL(fileURLWithPath: dir + "/" + n)) }
        }
    }
    func testReferenceLint() throws {
        let s = try reference(), issues = Linter.check(s)
        for i in issues { print("LINT", i.severity, i.rule, "|", s.blocks[i.block].text.prefix(40), "|", i.en) }
        XCTAssertFalse(issues.contains { $0.severity == .error })
        let fixed = Linter.applyFixes(s).script
        XCTAssertFalse(Linter.check(fixed).contains { $0.fix != nil })
        print("CHARS", Report.characters(s).map { "\($0.name) \($0.speeches)/\($0.words)" })
    }

    // MARK: Headings and cues

    func testHeadingVariants() {
        for v in ["داخلي. مكتب سامي - نهار", "داخلي - مكتب سامي - نهار", "داخلي / مكتب سامي / نهار", "نهار داخلي / مكتب سامي", "مشهد 1 - نهار / داخلي - مكتب سامي", "مشهد (١) داخلي - مكتب سامي - نهار", "INT. مكتب سامي - DAY"] {
            XCTAssertEqual(SceneHeading.parse(v)?.standard, "داخلي. مكتب سامي - نهار", v)
        }
        XCTAssertEqual(SceneHeading.parse("داخلي/خارجي. سيارة - ليل")?.prefix, "داخلي/خارجي")
        XCTAssertEqual(SceneHeading.parse("خارجي. شارع - المعادي - ليل")?.location, "شارع - المعادي")
        XCTAssertEqual(SceneHeading.parse("خارجي. محطة القطار - الموعد")?.time, "الموعد")
        XCTAssertNil(SceneHeading.parse("منال تجلس")); XCTAssertNil(SceneHeading.parse("ليل طويل يمر")); XCTAssertNil(SceneHeading.parse("interior of a house"))
    }
    func testCue() {
        XCTAssertEqual(Cue("منال (تابع) (V.O.)").text, "منال (تعليق صوتي) (تابع)")
        XCTAssertEqual(Cue("منال").continued(true).text, "منال (تابع)")
        XCTAssertEqual(ArabicText.key("الضَّابطُ الأوّل"), ArabicText.key("الضابط الاول"))
    }

    // MARK: Linter

    func testLinterFixes() {
        let s = Script(blocks: [
            B(.scene, "داخلي - بيت - ليل"), B(.action, "منال (30) تجلس, وحدها."), B(.character, "منال"), B(.dialogue, "من هناك?"),
            B(.action, "صمت."), B(.character, "منالٌ"), B(.parenthetical, "بخوف"), B(.dialogue, "من؟"), B(.character, "منال (تابع)"), B(.dialogue, "رد!"),
        ])
        let f = Linter.applyFixes(s).script.blocks.map(\.text)
        XCTAssertEqual(f, ["داخلي. بيت - ليل", "منال (30) تجلس، وحدها.", "منال", "من هناك؟", "صمت.", "منال (تابع)", "(بخوف)", "من؟", "منال (تابع)", "رد!"])
        let bad = Script(blocks: [B(.scene, "غرفة"), B(.dialogue, "كلام"), B(.character, "هاني")])
        XCTAssertEqual(Set(Linter.check(bad).filter { $0.severity == .error }.map(\.rule)), [.headingPrefix, .orphanSpeech, .emptyCue])
        XCTAssertNil(Linter.punctuation("Hello, world?")); XCTAssertNil(Linter.punctuation("الساعة 1,500"))
    }

    // MARK: Pagination

    func testHeadingNeverEndsAPage() {
        // 27 one-line paragraphs would leave a heading stranded without the rule.
        for n in 1...40 {
            var b = (0..<n).map { _ in B(.action, "س") }
            b += [B(.scene, "داخلي. بيت - ليل"), B(.action, "ص"), B(.character, "منال"), B(.dialogue, "ق")]
            let pages = Paginator.paginate(b, lineCounts: b.map { _ in 1 })
            for p in pages { let k = b[p.fragments.last!.block].kind; XCTAssertFalse(k == .scene || k == .character, "n=\(n)") }
        }
    }
    func testInvariants() {
        var seed: UInt64 = 7
        func r(_ n: Int) -> Int { seed = seed &* 6364136223846793005 &+ 1442695040888963407; return Int(seed >> 33) % n }
        for _ in 0..<400 {
            var b: [Block] = [], n: [Int] = []
            for _ in 0..<60 {
                switch r(5) {
                case 0: b.append(B(.scene, "داخلي. بيت - ليل")); n.append(1)
                case 1, 2: b.append(B(.action, "س")); n.append(1 + r(9))
                default:
                    b.append(B(.character, "منال")); n.append(1)
                    if r(3) == 0 { b.append(B(.parenthetical, "(x)")); n.append(1) }
                    b.append(B(.dialogue, "ك")); n.append(1 + r(r(9) == 0 ? 70 : 12))
                    if r(4) == 0 { b.append(B(.parenthetical, "(y)")); n.append(1); b.append(B(.dialogue, "ك")); n.append(1 + r(6)) }
                }
            }
            let pages = Paginator.paginate(b, lineCounts: n)
            var seen = [Int](repeating: 0, count: b.count)
            for (pi, p) in pages.enumerated() {
                XCTAssertFalse(p.fragments.isEmpty)
                var y = p.continuedCue == nil ? 0 : Standard.lineHeight
                for f in p.fragments {
                    XCTAssertGreaterThanOrEqual(f.y, y - 0.01)
                    XCTAssertEqual(f.lines.lowerBound, seen[f.block]); seen[f.block] = f.lines.upperBound
                    y = f.y + Double(f.lines.count) * Standard.lineHeight
                }
                XCTAssertLessThanOrEqual(y, Standard.bodyHeight + 0.01)
                XCTAssertEqual(p.moreY != nil, pi + 1 < pages.count && pages[pi + 1].continuedCue != nil)
                if let l = p.fragments.last, pi + 1 < pages.count {
                    XCTAssertFalse([.scene, .character, .parenthetical].contains(b[l.block].kind))
                    if l.lines.upperBound < n[l.block] { XCTAssertGreaterThanOrEqual(l.lines.count, 2); XCTAssertGreaterThanOrEqual(n[l.block] - l.lines.upperBound, 2) }
                }
            }
            XCTAssertEqual(seen, n)
            simulateTextKit(b, n, pages)
        }
    }

    /// Lays lines out one after another the way a text view does, asking PageMap for each position, and checks that
    /// every line lands exactly where the paginator (and so the PDF) puts it.
    func simulateTextKit(_ b: [Block], _ n: [Int], _ pages: [Paginator.Page]) {
        for paper in Paper.allCases {
            let map = PageMap(pages: pages, paper: paper, gap: 28)
            var want: [String: Double] = [:], pageStarts = Set<Int>()
            for (p, pg) in pages.enumerated() {
                for f in pg.fragments { for l in f.lines { want["\(f.block).\(l)"] = map.bodyTop(p) + f.y + Double(l - f.lines.lowerBound) * Standard.lineHeight } }
                if let f = pg.fragments.first, f.lines.lowerBound == 0 { pageStarts.insert(f.block) }
            }
            // Space above a paragraph may be part of the proposed line's height or not. Both must work.
            for included in [true, false] {
                var y = 0.0
                for i in b.indices {
                    let sp = pageStarts.contains(i) ? 0 : Standard.element(b[i].kind).spaceBefore
                    for l in 0..<n[i] {
                        let s = l == 0 ? sp : 0
                        let at = included ? map.place(y, height: s + Standard.lineHeight) + s : map.place(y + s, height: Standard.lineHeight)
                        XCTAssertEqual(at, want["\(i).\(l)"]!, accuracy: 0.01)
                        y = at + Standard.lineHeight
                    }
                }
            }
        }
    }

    // MARK: Import heuristics and editing

    func testPlainWordScript() {
        // The way most Word scripts look: centred names, or «name:» labels, and no styles.
        let s = WordImport.readPlainText("مشهد 1\nمشهد 2 - ليل / داخلي - شقة أحمد\nأحمد يدخل الشقة.\nأحمد: حد هنا؟\nمنى: أنا.\nأحمد: (بغضب) ليه؟\nقطع\nخارجي - الشارع - نهار\nزحمة.\nالنهاية")
        XCTAssertEqual(s.blocks.map(\.kind).filter { $0 == .scene }.count, 2)
        XCTAssertTrue(s.blocks.contains(B(.character, "أحمد"))); XCTAssertTrue(s.blocks.contains(B(.transition, "قطع")))
        XCTAssertEqual(s.blocks.last?.kind, .centered)
        let c = WordImport.classify([.init(text: "داخلي. بيت - ليل"), .init(text: "منى (30) تدخل."), .init(text: "منى", center: true), .init(text: "(بهدوء)", center: true), .init(text: "مساء الخير", center: true), .init(text: "تجلس.")])
        XCTAssertEqual(c.blocks.map(\.kind), [.scene, .action, .character, .parenthetical, .dialogue, .action])
    }
    func testHekayaMarkup() {
        let s = Fountain.parse("العنوان: آخر أيام الصيف\nسيناريو: سمير عبدالحميد\nمسودة: المسودة الأولى\n\nداخلي - قهوة بلدي - نهار #١#\n\n= ملخص\n\nسمير قاعد.\n\n@سمير\n(لنفسه)\nكل يوم.\n\nسمير\nنفس المنظر.\n\n- قطع -\n\n>النهاية<\n")
        XCTAssertEqual(s.titlePage.title, "آخر أيام الصيف"); XCTAssertEqual(s.titlePage.writers, ["سمير عبدالحميد"])
        XCTAssertEqual(s.blocks.map(\.kind), [.scene, .action, .character, .parenthetical, .dialogue, .character, .dialogue, .transition, .centered])
        XCTAssertEqual(s.blocks[0].text, "داخلي. قهوة بلدي - نهار"); XCTAssertEqual(s.blocks[0].meta?.synopsis, "ملخص")
    }
    func testMoveScene() {
        var s = Script(blocks: [B(.transition, "ظهور تدريجي:"), B(.scene, "أ"), B(.action, "1"), B(.scene, "ب"), B(.action, "2"), B(.scene, "ج"), B(.action, "3"), B(.transition, "اختفاء تدريجي."), B(.centered, "النهاية")])
        s.moveScene(from: 2, to: 0)
        XCTAssertEqual(s.blocks.map(\.text), ["ظهور تدريجي:", "ج", "3", "أ", "1", "ب", "2", "اختفاء تدريجي.", "النهاية"])
        s.moveScene(from: 0, to: 3)
        XCTAssertEqual(s.blocks.map(\.text), ["ظهور تدريجي:", "أ", "1", "ب", "2", "ج", "3", "اختفاء تدريجي.", "النهاية"])
    }
    // MARK: PDF, text encodings and damaged files

    private func fixture(_ n: String, _ e: String) throws -> Data {
        guard let u = Bundle.module.url(forResource: "Fixtures/" + n, withExtension: e) else { throw XCTSkip("\(n).\(e) not present") }
        return try Data(contentsOf: u)
    }
    /// The same script printed by Waraq and by a word processor comes back whole.
    func testPDFImport() throws {
        let want = try Script.decode(fixture("sample", "waraq"))
        for n in ["sample", "sample-word"] {
            let got = try Import.read(fixture(n, "pdf"), ext: "pdf")
            XCTAssertEqual(got.blocks.map(\.text), want.blocks.map(\.text), n); XCTAssertEqual(got.blocks.map(\.kind), want.blocks.map(\.kind), n)
            XCTAssertEqual(got.titlePage.title, want.titlePage.title); XCTAssertEqual(got.titlePage.writers, want.titlePage.writers)
        }
    }
    func testReferencePDFMatchesWord() throws {
        let a = try reference(), b = try Import.read(fixture("reference", "pdf"), ext: "pdf")
        func composed(_ s: Script) -> [String] { s.blocks.map { $0.text.precomposedStringWithCanonicalMapping } }
        XCTAssertEqual(composed(a), composed(b)); XCTAssertEqual(a.blocks.map(\.kind), b.blocks.map(\.kind))
    }
    func testEncodings() throws {
        let t = "داخلي. غرفة - ليل\r\n\r\nضوء خافت.\r\n\r\nمنال\r\n(هامسة)\r\nمن هناك؟\r\n\r\nفريد\r\nأنا، يا منال.\r\n", want = WordImport.readPlainText(t).blocks
        XCTAssertEqual(want.map(\.kind), [.scene, .action, .character, .parenthetical, .dialogue, .character, .dialogue])
        func wide(_ big: Bool) -> [UInt8] { t.utf16.flatMap { big ? [UInt8($0 >> 8), UInt8($0 & 255)] : [UInt8($0 & 255), UInt8($0 >> 8)] } }
        for (n, b) in [("UTF-8 mark", [0xEF, 0xBB, 0xBF] + Array(t.utf8)), ("UTF-16", [0xFF, 0xFE] + wide(false)), ("big-endian", [0xFE, 0xFF] + wide(true)), ("no mark", wide(false))] as [(String, [UInt8])] {
            XCTAssertEqual(try Import.read(Data(b), ext: "txt").blocks, want, n)
        }
        // «منال: لا.» twice, in Windows Arabic.
        let old: [UInt8] = [0xE3, 0xE4, 0xC7, 0xE1, 0x3A, 0x20, 0xE1, 0xC7, 0x2E, 0x0A]
        XCTAssertEqual(try Import.read(Data(old + old), ext: "txt").blocks, [B(.character, "منال"), B(.dialogue, "لا."), B(.character, "منال"), B(.dialogue, "لا.")])
    }
    func testWrongFilesSayWhy() throws {
        func reason(_ d: Data, _ e: String) -> ImportError? { do { _ = try Import.read(d, ext: e); return nil } catch { return error as? ImportError } }
        let ole = Data([0xD0, 0xCF, 0x11, 0xE0] + [UInt8](repeating: 0, count: 600)), pdf = try fixture("sample", "pdf")
        XCTAssertEqual(reason(Data(), "docx"), .empty); XCTAssertEqual(reason(Data("  \n".utf8), "txt"), .empty); XCTAssertEqual(reason(ole, "docx"), .oldWord)
        XCTAssertEqual(reason(ole + Data("EncryptedPackage".utf16.flatMap { [UInt8($0), 0] }), "docx"), .locked); XCTAssertEqual(reason(Data("{\\rtf1}".utf8), "rtf"), .oldWord)
        XCTAssertEqual(reason(Data(repeating: 0, count: 300), "txt"), .unreadable); XCTAssertEqual(reason(pdf.prefix(pdf.count / 2), "pdf"), .damaged)
        XCTAssertEqual(reason(Data("<!DOCTYPE a [<!ENTITY b \"c\">]><FinalDraft>&b;</FinalDraft>".utf8), "fdx"), .unreadable)
        XCTAssertNil(reason(pdf, "docx"), "a PDF with the wrong name still opens")
    }
    func testDamagedFilesNeverCrash() throws {
        let s = try Script.decode(fixture("sample", "waraq")); var x: UInt64 = 7
        func next(_ n: Int) -> Int { x ^= x << 13; x ^= x >> 7; x ^= x << 17; return Int(x % UInt64(max(1, n))) }
        for (e, d) in [("docx", WordExport.write(s)), ("fdx", FDX.write(s)), ("fountain", Data(Fountain.write(s).utf8)), ("pdf", try fixture("sample", "pdf"))] {
            for _ in 0..<25 {
                var b = [UInt8](d)
                for _ in 0..<(1 + next(8)) { if next(3) == 0 { let i = next(b.count); b.removeSubrange(i..<min(b.count, i + 1 + next(90))) } else { b[next(b.count)] = UInt8(next(256)) } }
                if let r = try? Import.read(Data(b), ext: e) { _ = Linter.check(r); _ = WordExport.write(r) }
            }
        }
    }
    func testHiddenCharacters() throws {
        XCTAssertEqual(Script.plainLines("أ\r\nب\rج\u{2028}د\u{0}\u{1F}\u{B}هـ"), "أ\nب\nج\nد\nهـ")
        let s = Script(blocks: [B(.dialogue, "سطر\u{B}آخر\u{1}")]), t = try Script.decode(s.encoded()); XCTAssertEqual(t.blocks[0].text, "سطر\nآخر")
        for (e, d) in [("docx", WordExport.write(s)), ("fdx", FDX.write(s))] { XCTAssertNoThrow(try Import.read(d, ext: e), e) }
    }
    func testFountainKeepsStars() {
        let t = "سعر * الكيلو * ٢ / ٣ و_هكذا_ \\", s = Script(blocks: [B(.action, "تمشي " + t), Block(.action, "تمشي 🎬 ببطء", emphasis: [Emphasis(start: 5, length: 1, bold: true)])])
        let r = Fountain.parse(Fountain.write(s)); XCTAssertEqual(r.blocks.map(\.text), s.blocks.map(\.text)); XCTAssertEqual(r.blocks[1].emphasis?.first?.length, 2)
    }
    func testGarbageInput() {
        XCTAssertThrowsError(try WordImport.read(Data("not a zip".utf8))); XCTAssertThrowsError(try FDX.read(Data("<a/>".utf8)))
        XCTAssertEqual(WordImport.readPlainText("").blocks, []); XCTAssertEqual(Paginator.paginate([], lineCounts: []).count, 1)
    }
    func testFlow() {
        XCTAssertEqual(Flow.onReturn(.character, isEmpty: false), .newBlock(.dialogue))
        XCTAssertEqual(Flow.onTab(.action, isEmpty: true), .convert(.character))
        XCTAssertEqual(Flow.detect("داخلي.", in: .action), .scene); XCTAssertNil(Flow.detect("داخلي", in: .action))
    }
    func testSmartType() {
        let b = [B(.scene, "داخلي. مكتب سامي - ليل"), B(.character, "منال"), B(.dialogue, "أ"), B(.character, "هاني"), B(.dialogue, "ب"), B(.character, "")]
        XCTAssertEqual(SmartType.suggest(b, at: 5).map(\.label), ["منال", "هاني"])
        XCTAssertEqual(SmartType.suggest(b + [B(.scene, "خا")], at: 6).first?.text, "خارجي. ")
        XCTAssertEqual(SmartType.suggest(b + [B(.scene, "داخلي. مك")], at: 6).first?.text, "داخلي. مكتب سامي - ")
        XCTAssertEqual(SmartType.suggest(b + [B(.scene, "داخلي. مكتب سامي - ن")], at: 6).first?.text, "داخلي. مكتب سامي - نهار")
        XCTAssertEqual(SmartType.suggest(b + [B(.character, "هاني (خ")], at: 6).first?.text, "هاني (خارج الكادر)")
        XCTAssertEqual(SmartType.suggest(b + [B(.character, "هاني")], at: 6), [])
    }
    func testDigits() { XCTAssertEqual(localizedDigits("12.", .arabic), "١٢."); XCTAssertEqual(Paginator.eighthsLabel(11, .latin), "1 3/8") }
}
