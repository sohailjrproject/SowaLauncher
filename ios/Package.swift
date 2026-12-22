// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Sowa",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "Sowa", targets: ["Sowa"])],
    targets: [.target(name: "Sowa")]
)
