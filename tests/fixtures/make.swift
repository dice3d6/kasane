// テスト用の小さな絵を作る（GDR-IO-012 の読み込みのテスト）。使い方: swift make.swift（このディレクトリで）
// orient1〜8.jpg: 同じ 12×8 の絵に EXIF の向き 1〜8 を付けた JPEG / alpha.png: 透明・半透明のある 8×6 の PNG
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

func image(_ w: Int, _ h: Int, alpha: Bool, _ f: (Int, Int) -> (UInt8, UInt8, UInt8, UInt8)) -> CGImage {
    var px = [UInt8](repeating: 0, count: w * h * 4)
    for y in 0..<h { for x in 0..<w { let (r, g, b, a) = f(x, y); px.replaceSubrange((y * w + x) * 4..<(y * w + x) * 4 + 4, with: [r, g, b, a]) } }
    let info = alpha ? CGImageAlphaInfo.last.rawValue : CGImageAlphaInfo.noneSkipLast.rawValue
    return CGImage(width: w, height: h, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                   bitmapInfo: CGBitmapInfo(rawValue: info), provider: CGDataProvider(data: Data(px) as CFData)!, decode: nil, shouldInterpolate: false, intent: .defaultIntent)!
}

func write(_ img: CGImage, _ name: String, _ type: UTType, _ props: [CFString: Any]) {
    let d = CGImageDestinationCreateWithURL(URL(fileURLWithPath: name) as CFURL, type.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(d, img, props as CFDictionary)
    precondition(CGImageDestinationFinalize(d))
}

// 左上が赤く、右へ緑・下へ青が増える（向きが分かる）
let base = image(12, 8, alpha: false) { x, y in (x == 0 && y == 0 ? 255 : UInt8(x * 20), UInt8(x * 21), UInt8(y * 30), 255) }
for o in 1...8 {
    write(base, "orient\(o).jpg", .jpeg, [kCGImagePropertyOrientation: o, kCGImageDestinationLossyCompressionQuality: 0.9])
}
let al = image(8, 6, alpha: true) { x, y in (UInt8(x * 30), UInt8(y * 40), 90, [0, 40, 127, 128, 200, 255, 255, 10][x]) }
write(al, "alpha.png", .png, [:])
