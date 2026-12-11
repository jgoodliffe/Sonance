// swift-tools-version:5.10
import PackageDescription
import Foundation

// The Rust core is built by ../build.sh into ../core/target/release
// (or a universal copy whose folder build.sh passes in SONANCE_RUST_LIB).
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().path
let rustLib = ProcessInfo.processInfo.environment["SONANCE_RUST_LIB"] ?? (root + "/core/target/release")

let package = Package(
    name: "Sonance",
    platforms: [.macOS(.v14)],
    targets: [
        .systemLibrary(name: "CSonance", path: "Sources/CSonance"),
        .executableTarget(
            name: "Sonance",
            dependencies: ["CSonance"],
            path: "Sources/Sonance",
            linkerSettings: [
                .unsafeFlags(["-L", rustLib]),
                .linkedFramework("CoreAudio"),
                .linkedFramework("AudioToolbox"),
                .linkedFramework("AudioUnit"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
    ]
)
