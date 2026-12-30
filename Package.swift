// swift-tools-version:5.7
import PackageDescription

var targets: [Target] = [
    // Pure Swift: the format standard, pagination, linter, importers, exporters. Builds anywhere.
    .target(name: "WaraqCore"),
    .testTarget(name: "WaraqCoreTests", dependencies: ["WaraqCore"], resources: [.copy("Fixtures")]),
]
#if os(macOS)
// The Mac app: AppKit text engine with SwiftUI chrome.
targets.append(.executableTarget(name: "Waraq", dependencies: ["WaraqCore"]))
#endif

let package = Package(
    name: "Waraq",
    platforms: [.macOS(.v10_15)],
    targets: targets
)
