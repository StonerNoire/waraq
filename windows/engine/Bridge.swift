import Foundation

// The Windows app's way into the shared engine. Compiled together with Sources/WaraqCore into one WebAssembly file.
// Every call is JSON in and JSON out. The script being edited stays here, so a keystroke only sends what changed.

private var live: [Block] = []
private var headings: [String: SceneHeading?] = [:]
private var reply: UnsafeMutablePointer<UInt8>?

private func heading(_ t: String) -> SceneHeading? {
    if let h = headings[t] { return h }
    if headings.count > 4000 { headings.removeAll() }
    let h = SceneHeading.parse(t); headings[t] = .some(h); return h
}
private func json<T: Encodable>(_ v: T) -> Any { (try? JSONSerialization.jsonObject(with: JSONEncoder().encode(v), options: [.fragmentsAllowed])) ?? NSNull() }
private func decode<T: Decodable>(_ t: T.Type, _ v: Any?) throws -> T { try JSONDecoder().decode(t, from: JSONSerialization.data(withJSONObject: v ?? NSNull(), options: [.fragmentsAllowed])) }
private func step(_ s: Flow.Step) -> [String] {
    switch s { case .newBlock(let k): return ["new", k.rawValue]; case .convert(let k): return ["convert", k.rawValue] }
}
private func part(_ t: String) -> String {
    switch DayPart(t) { case .day: return "day"; case .night: return "night"; case .edge: return "edge"; case .unknown: return "unknown" }
}
private func titleLines(_ t: TitlePage) -> [[String: Any]] {
    TitleLayout.lines(t).map { ["text": $0.text, "font": $0.font, "size": $0.size, "bold": $0.bold, "center": $0.center, "before": $0.spaceBefore] }
}

private func run(_ f: String, _ a: [String: Any]) throws -> Any {
    let text = a["text"] as? String ?? "", at = a["index"] as? Int ?? 0
    switch f {
    case "setup":
        var kinds: [[String: Any]] = [], pages: [String: Any] = [:]
        for k in ElementKind.allCases {
            let e = Standard.element(k)
            kinds.append(["id": k.rawValue, "ar": k.arabicName, "en": k.englishName, "font": e.font, "size": e.size, "bold": e.bold, "start": e.indentStart, "end": e.indentEnd,
                          "before": e.spaceBefore, "align": e.align == .center ? "center" : e.align == .end ? "end" : "start", "emphasis": k.takesEmphasis, "speech": k.isSpeech,
                          "enter": [step(Flow.onReturn(k, isEmpty: false)), step(Flow.onReturn(k, isEmpty: true))], "tab": [step(Flow.onTab(k, isEmpty: false)), step(Flow.onTab(k, isEmpty: true))]])
        }
        for p in Paper.allCases { let g = Standard.page(p); pages[p.rawValue] = ["width": g.width, "height": g.height, "top": g.top, "binding": g.binding, "outer": g.outer] }
        return ["kinds": kinds, "pages": pages, "line": Standard.lineHeight, "bodyWidth": Standard.bodyWidth, "bodyHeight": Standard.bodyHeight, "more": Vocabulary.more]
    case "patch":
        let from = a["from"] as? Int ?? 0, removed = a["removed"] as? Int ?? 0
        let new = (a["blocks"] as? [[String]] ?? []).map { Block(ElementKind(rawValue: $0[0]) ?? .action, $0[1]) }
        guard from >= 0, removed >= 0, from + removed <= live.count else { throw ImportError.unsupported }
        live.replaceSubrange(from..<(from + removed), with: new)
        return live.count
    case "paginate":
        let n = a["counts"] as? [Int] ?? []
        guard n.count == live.count else { throw ImportError.unsupported }
        let pages = Paginator.paginate(live, lineCounts: n, marks: a["marks"] as? Bool ?? true), s = Script(blocks: live)
        let spans = Paginator.spans(s, pages: pages), eighths = Paginator.eighths(s, pages: pages, lineCounts: n)
        return ["pages": pages.map { p -> [String: Any] in
            var o: [String: Any] = ["f": p.fragments.map { [Double($0.block), Double($0.lines.lowerBound), Double($0.lines.upperBound), $0.y] }]
            if let y = p.moreY { o["more"] = y }; if let c = p.continuedCue { o["cue"] = c }
            return o
        }, "scenes": s.sceneRanges.enumerated().map { i, r -> [String: Any] in
            let t = live[r.lowerBound].text, h = heading(t)
            return ["block": r.lowerBound, "text": t, "start": spans[i].start, "length": spans[i].length, "eighths": eighths[i], "eighthsAr": Paginator.eighthsLabel(eighths[i], .arabic), "eighthsEn": Paginator.eighthsLabel(eighths[i], .latin),
                    "place": h?.prefix ?? "", "location": h?.location ?? "", "time": h?.time ?? "", "part": part(h?.time ?? "")]
        }]
    case "check":
        let s = Script(blocks: live), o = Report.overview(s)
        return ["issues": Linter.check(s).sorted { ($0.severity.rawValue, $0.block) < ($1.severity.rawValue, $1.block) }.map { i -> [String: Any] in
            ["rule": i.rule.rawValue, "severity": i.severity.rawValue, "block": i.block, "ar": i.ar, "en": i.en, "fix": i.fix as Any? ?? NSNull()]
        }, "characters": Report.characters(s).map { ["name": $0.name, "speeches": $0.speeches, "words": $0.words, "scenes": $0.scenes] as [String: Any] },
           "overview": ["words": o.words, "scenes": o.scenes, "interior": o.interior, "exterior": o.exterior, "day": o.day, "night": o.night, "dialogue": o.dialogueWords, "action": o.actionWords]]
    case "suggest": return SmartType.suggest(live, at: at).map { ["label": $0.label, "text": $0.text, "finishes": $0.finishes] as [String: Any] }
    case "detect": return Flow.detect(text, in: ElementKind(rawValue: a["kind"] as? String ?? "") ?? .action)?.rawValue as Any? ?? NSNull()
    case "finishCue":
        guard live.indices.contains(at) else { return text }
        let c = Cue(text); return c.continued(c.isContinued || Continuity.shouldContinue(live, at: at)).text
    case "finishHeading":
        // "ask" means the heading still needs a time of day.
        guard let h = SceneHeading.parse(text), !h.location.isEmpty else { return ["text": text, "ask": false] }
        return ["text": h.standard, "ask": h.time.isEmpty]
    case "alignment":
        switch Standard.alignment(of: Block(ElementKind(rawValue: a["kind"] as? String ?? "") ?? .action, text)) { case .start: return "start"; case .center: return "center"; case .end: return "end" }
    case "fixAll":
        let r = Linter.applyFixes(Script(blocks: live)); return ["blocks": r.script.blocks.map(\.text), "count": r.count]
    case "moveScene":
        var s = try decode(Script.self, a["script"]); s.moveScene(from: a["from"] as? Int ?? 0, to: a["to"] as? Int ?? 0); return json(s.blocks)
    case "titleLines": return titleLines(try decode(TitlePage.self, a["titlePage"]))
    case "plain": return json(WordImport.readPlainText(text).blocks)
    case "digits": return localizedDigits(text, .arabic)
    case "open":
        guard let d = Data(base64Encoded: a["data"] as? String ?? "") else { throw ImportError.unreadable }
        let ext = (a["ext"] as? String ?? "").lowercased()
        return json(ext == "waraq" ? try Script.decode(d) : try Import.read(d, ext: ext))
    case "write":
        let s = try decode(Script.self, a["script"]), d: Data
        switch a["ext"] as? String ?? "" {
        case "waraq": d = try s.encoded()
        case "docx": d = WordExport.write(s)
        case "fdx": d = FDX.write(s)
        case "fountain": d = Data(Fountain.write(s).utf8)
        default: throw ImportError.unsupported
        }
        return d.base64EncodedString()
    default: throw ImportError.unsupported
    }
}

@_cdecl("waraq_alloc") public func waraqAlloc(_ n: Int32) -> UnsafeMutablePointer<UInt8> { .allocate(capacity: Int(max(1, n))) }

/// Takes ownership of `p`. Returns a pointer to a 4-byte length followed by the JSON reply, valid until the next call.
@_cdecl("waraq_call") public func waraqCall(_ p: UnsafeMutablePointer<UInt8>, _ n: Int32) -> UnsafeMutablePointer<UInt8> {
    let input = Data(bytes: p, count: Int(n)); p.deallocate()
    var out: [String: Any]
    do {
        guard let q = try JSONSerialization.jsonObject(with: input) as? [String: Any], let f = q["f"] as? String else { throw ImportError.unsupported }
        out = ["ok": try run(f, q)]
    } catch let e as ImportError { out = ["error": e.rawValue, "ar": e.arabic, "en": e.english]
    } catch { out = ["error": "\(error)"] }
    let d = (try? JSONSerialization.data(withJSONObject: out)) ?? Data(#"{"error":"encoding"}"#.utf8)
    reply?.deallocate()
    let r = UnsafeMutablePointer<UInt8>.allocate(capacity: d.count + 4); reply = r
    for i in 0..<4 { r[i] = UInt8((d.count >> (8 * i)) & 255) }
    d.copyBytes(to: r + 4, count: d.count)
    return r
}
