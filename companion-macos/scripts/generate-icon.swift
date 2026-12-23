#!/usr/bin/env swift
import AppKit
import Foundation

// Generates GnomeClipNotesCompanion.iconset matching data/io.github.OleksiyM.GnomeClipNotes.Companion.svg.
guard CommandLine.arguments.count == 2 else {
    fputs("Usage: generate-icon.swift <output.iconset>\n", stderr)
    exit(1)
}

let outputDir = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
try FileManager.default.createDirectory(at: outputDir, withIntermediateDirectories: true)

let specs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]

func renderPNG(size: Int) -> Data? {
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: size,
        pixelsHigh: size,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else {
        return nil
    }
    rep.size = NSSize(width: size, height: size)

    NSGraphicsContext.saveGraphicsState()
    guard let context = NSGraphicsContext(bitmapImageRep: rep) else {
        NSGraphicsContext.restoreGraphicsState()
        return nil
    }
    NSGraphicsContext.current = context
    let cg = context.cgContext

    // Flip to top-left origin matching SVG viewBox="0 0 128 128".
    let s = CGFloat(size) / 128.0
    cg.translateBy(x: 0, y: CGFloat(size))
    cg.scaleBy(x: s, y: -s)

    // Rounded teal-to-blue paper sheet
    let sheetRect = CGRect(x: 20, y: 16, width: 88, height: 100)
    let sheetPath = CGPath(roundedRect: sheetRect, cornerWidth: 14, cornerHeight: 14, transform: nil)
    cg.saveGState()
    cg.addPath(sheetPath)
    cg.clip()
    let colorSpace = CGColorSpaceCreateDeviceRGB()
    let colors = [
        CGColor(srgbRed: 92.0 / 255.0, green: 225.0 / 255.0, blue: 214.0 / 255.0, alpha: 1.0),
        CGColor(srgbRed: 28.0 / 255.0, green: 113.0 / 255.0, blue: 216.0 / 255.0, alpha: 1.0),
    ] as CFArray
    if let gradient = CGGradient(colorsSpace: colorSpace, colors: colors, locations: [0.0, 1.0]) {
        cg.drawLinearGradient(
            gradient,
            start: CGPoint(x: 20, y: 16),
            end: CGPoint(x: 108, y: 116),
            options: [.drawsBeforeStartLocation, .drawsAfterEndLocation]
        )
    }
    cg.restoreGState()

    // White note lines
    cg.setStrokeColor(CGColor(srgbRed: 1.0, green: 1.0, blue: 1.0, alpha: 0.92))
    cg.setLineWidth(8)
    cg.setLineCap(.round)
    cg.move(to: CGPoint(x: 42, y: 43))
    cg.addLine(to: CGPoint(x: 86, y: 43))
    cg.move(to: CGPoint(x: 42, y: 62))
    cg.addLine(to: CGPoint(x: 86, y: 62))
    cg.move(to: CGPoint(x: 42, y: 81))
    cg.addLine(to: CGPoint(x: 70, y: 81))
    cg.strokePath()

    // Yellow pencil
    cg.beginPath()
    cg.move(to: CGPoint(x: 86, y: 91))
    cg.addLine(to: CGPoint(x: 105, y: 72))
    cg.addLine(to: CGPoint(x: 116, y: 83))
    cg.addLine(to: CGPoint(x: 97, y: 102))
    cg.addLine(to: CGPoint(x: 82, y: 106))
    cg.closePath()
    cg.setFillColor(CGColor(srgbRed: 249.0 / 255.0, green: 240.0 / 255.0, blue: 107.0 / 255.0, alpha: 1.0))
    cg.setStrokeColor(CGColor(srgbRed: 229.0 / 255.0, green: 165.0 / 255.0, blue: 10.0 / 255.0, alpha: 1.0))
    cg.setLineWidth(3)
    cg.setLineJoin(.round)
    cg.drawPath(using: .fillStroke)

    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

for (name, px) in specs {
    guard let data = renderPNG(size: px) else {
        fputs("Failed to render \(name)\n", stderr)
        exit(1)
    }
    try data.write(to: outputDir.appendingPathComponent(name))
}
