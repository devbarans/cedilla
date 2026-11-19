// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Cedilla",
    platforms: [
        .iOS(.v15),
        .macOS(.v12),
    ],
    products: [
        .library(name: "Cedilla", targets: ["Cedilla"]),
    ],
    targets: [
        .binaryTarget(
            name: "CedillaCore",
            path: "apple/CedillaCore.xcframework"
        ),
        .target(
            name: "Cedilla",
            dependencies: ["CedillaCore"],
            path: "apple/Sources/Cedilla"
        ),
        .testTarget(
            name: "CedillaTests",
            dependencies: ["Cedilla"],
            path: "apple/Tests/CedillaTests"
        ),
    ]
)
