// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "GnomeClipNotesCompanion",
    platforms: [
        .macOS(.v14),
    ],
    products: [
        .executable(
            name: "GnomeClipNotesCompanion",
            targets: ["GnomeClipNotesCompanion"]
        ),
    ],
    targets: [
        .target(
            name: "CompanionCore"
        ),
        .executableTarget(
            name: "GnomeClipNotesCompanion",
            dependencies: ["CompanionCore"]
        ),
        .testTarget(
            name: "CompanionCoreTests",
            dependencies: ["CompanionCore"]
        ),
    ]
)
