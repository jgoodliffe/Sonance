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
    dependencies: [
        // Software updates from the appcast published with each GitHub release.
        .package(url: "https://github.com/sparkle-project/Sparkle", from: "2.6.0"),
    ],
    targets: [
        .systemLibrary(name: "CSonance", path: "Sources/CSonance"),
        .executableTarget(
            name: "Sonance",
            dependencies: ["CSonance", .product(name: "Sparkle", package: "Sparkle")],
            path: "Sources/Sonance",
            linkerSettings: [
                .unsafeFlags(["-L", rustLib, "-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"]),
                .linkedFramework("CoreAudio"),
                .linkedFramework("AudioToolbox"),
                .linkedFramework("AudioUnit"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
    ]
)
