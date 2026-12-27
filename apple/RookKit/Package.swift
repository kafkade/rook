// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "RookKit",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "RookKit", targets: ["RookKit"])],
    // The binding proof for kafkade-core spec 002 only. Never merged.
    dependencies: [
        .package(url: "https://github.com/kafkade/kafkade-core", branch: "proof/kafkadekit-types")
    ],
    targets: [
        .systemLibrary(name: "RookFFI", path: "Sources/RookFFI"),
        .target(
            name: "RookKit",
            dependencies: ["RookFFI", .product(name: "KafkadeProof", package: "kafkade-core")],
            exclude: ["Generated/RookFFI.h", "Generated/RookFFI.modulemap"],
            linkerSettings: [.linkedLibrary("rook_ffi")]
        ),
        .testTarget(
            name: "RookKitTests",
            dependencies: ["RookKit", .product(name: "KafkadeProof", package: "kafkade-core")]
        )
    ]
)
