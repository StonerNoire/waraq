import AppKit
import WaraqCore

/// The suggestion list. It never takes focus, so typing continues underneath it.
@MainActor final class CompletionPanel: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    var onPick: ((Suggestion) -> Void)?
    private var items: [Suggestion] = []
    private let table = ClickThroughTable()
    private let panel: NSPanel
    private static let row: CGFloat = 28, width: CGFloat = 230

    override init() {
        panel = NSPanel(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        super.init()
        panel.isOpaque = false; panel.backgroundColor = .clear; panel.hasShadow = true; panel.level = .popUpMenu
        panel.isReleasedWhenClosed = false
        let back = NSVisualEffectView()
        back.material = .menu; back.state = .active; back.wantsLayer = true; back.layer?.cornerRadius = 8; back.layer?.masksToBounds = true
        table.addTableColumn(NSTableColumn(identifier: .init("c")))
        table.headerView = nil; table.rowHeight = Self.row; table.intercellSpacing = .zero; table.backgroundColor = .clear
        if #available(macOS 11, *) { table.style = .plain }
        table.dataSource = self; table.delegate = self
        table.target = self; table.action = #selector(click); table.refusesFirstResponder = true
        table.setAccessibilityLabel(L("اقتراحات", "Suggestions"))
        panel.contentView = back
        back.addSubview(table)
    }
    var isVisible: Bool { panel.isVisible }
    var selected: Suggestion? { items.indices.contains(table.selectedRow) ? items[table.selectedRow] : nil }

    func show(_ s: [Suggestion], selectFirst: Bool, below caret: NSRect, parent: NSWindow) {
        items = s
        table.reloadData()
        if selectFirst { table.selectRowIndexes([0], byExtendingSelection: false) } else { table.deselectAll(nil) }
        let size = NSSize(width: Self.width, height: CGFloat(s.count) * Self.row + 10)
        // Text runs to the left from the caret, so the list lines up on its right edge.
        var o = NSPoint(x: caret.maxX - size.width + 10, y: caret.minY - size.height - 6)
        if let v = (parent.screen ?? NSScreen.main)?.visibleFrame {
            if o.y < v.minY { o.y = caret.maxY + 6 }
            o.x = min(max(o.x, v.minX + 4), v.maxX - size.width - 4)
        }
        panel.setFrame(NSRect(origin: o, size: size), display: true)
        table.frame = NSRect(x: 5, y: 5, width: size.width - 10, height: size.height - 10)
        table.tableColumns[0].width = table.frame.width
        if panel.parent !== parent { panel.parent?.removeChildWindow(panel); parent.addChildWindow(panel, ordered: .above) }
        panel.orderFront(nil)
    }
    func hide() {
        guard panel.isVisible else { return }
        panel.parent?.removeChildWindow(panel); panel.orderOut(nil)
    }
    func move(_ d: Int) {
        guard !items.isEmpty else { return }
        let n = table.selectedRow < 0 ? (d > 0 ? 0 : items.count - 1) : (table.selectedRow + d + items.count) % items.count
        table.selectRowIndexes([n], byExtendingSelection: false)
    }
    @objc private func click() { if items.indices.contains(table.clickedRow) { onPick?(items[table.clickedRow]) } }

    func numberOfRows(in t: NSTableView) -> Int { items.count }
    func tableView(_ t: NSTableView, viewFor c: NSTableColumn?, row: Int) -> NSView? {
        let cell = NSTableCellView(), f = NSTextField(labelWithString: items[row].label)
        f.font = .systemFont(ofSize: 13.5); f.alignment = .right; f.baseWritingDirection = .rightToLeft
        f.lineBreakMode = .byTruncatingTail; f.translatesAutoresizingMaskIntoConstraints = false
        cell.addSubview(f); cell.textField = f
        NSLayoutConstraint.activate([
            f.leftAnchor.constraint(equalTo: cell.leftAnchor, constant: 8), f.rightAnchor.constraint(equalTo: cell.rightAnchor, constant: -8),
            f.centerYAnchor.constraint(equalTo: cell.centerYAnchor),
        ])
        return cell
    }
    func tableView(_ t: NSTableView, rowViewForRow row: Int) -> NSTableRowView? { InkRow() }

    /// The panel is never the key window, so without this the first click would be swallowed.
    private final class ClickThroughTable: NSTableView { override func acceptsFirstMouse(for e: NSEvent?) -> Bool { true } }

    private final class InkRow: NSTableRowView {
        override var isEmphasized: Bool { get { true } set {} }
        override func drawSelection(in dirty: NSRect) {
            Theme.ink.withAlphaComponent(0.18).setFill()
            NSBezierPath(roundedRect: bounds, xRadius: 5, yRadius: 5).fill()
        }
        override var interiorBackgroundStyle: NSView.BackgroundStyle { .normal }
    }
}
