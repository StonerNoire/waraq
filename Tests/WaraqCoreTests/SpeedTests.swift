import XCTest
@testable import WaraqCore

final class SpeedTests: XCTestCase {
    /// The work done on every keystroke in a 120-page script must fit well inside a frame.
    func testFeatureLength() throws {
        var b: [Block] = []
        for i in 0..<100 {
            b.append(Block(.scene, "داخلي. مكان \(i) - نهار"))
            for j in 0..<8 { b.append(Block(.action, "منال (30) تدخل المكتب وتضع حقيبتها على الطاولة. تنظر إلى الأوراق ثم تجلس.")); b.append(Block(.character, j % 2 == 0 ? "منال" : "هاني")); b.append(Block(.dialogue, "صباح الخير\\nهل وصل البريد؟")) }
        }
        let n = b.map { $0.kind == .dialogue || $0.kind == .action ? 2 : 1 }, s = Script(blocks: b)
        func time(_ name: String, _ f: () -> Void) -> Double { let t = Date(); for _ in 0..<5 { f() }; let d = Date().timeIntervalSince(t) / 5 * 1000; print("SPEED", name, String(format: "%.1f ms", d)); return d }
        var pages: [Paginator.Page] = []
        let p = time("paginate") { pages = Paginator.paginate(b, lineCounts: n) }
        _ = time("eighths") { _ = Paginator.eighths(s, pages: pages, lineCounts: n) }
        _ = time("lint") { _ = Linter.check(s) }
        _ = time("characters") { _ = Report.characters(s) }
        _ = time("suggest") { _ = SmartType.suggest(b, at: b.count - 2) }
        print("SPEED pages", pages.count)
        XCTAssertLessThan(p, 60)
    }
}
