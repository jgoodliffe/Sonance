// swift-tools-version:5.10
import PackageDescription

let package = Package(
    name: "Hls2M4a",
    platforms: [.macOS(.v14)],
    targets: [
        .executableTarget(name: "Hls2M4a", path: "Sources/Hls2M4a"),
    ]
)