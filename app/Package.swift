// swift-tools-version:5.10
import PackageDescription
import Foundation

// The Rust core is built by ../build.sh into ../core/target/universal
// (a folder with only libsonance_core.a; build.sh passes it in SONANCE_RUST_LIB).
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().path
let rustLib = ProcessInfo.processInfo.environment["SONANCE_RUST_LIB"] ?? (root + "/core/target/universal")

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
