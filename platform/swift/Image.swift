// kasane の Swift の層: 絵の読み込み（GDR-IO-012）。C の関数として Rust から呼ぶ（GDR-DEV-003）。
// 判断は持たない。読み方は sips の BMP と画素が同じになるもの（sRGB に直す・向きを直す・16 bit で描いて α を外す）。

import CoreGraphics
import Foundation
import ImageIO

/// 絵のバイト列を読み、向きを直した RGBA（8 bit・α を掛けない・上の行から）を malloc で返す。読めなければ nil
@_cdecl("kp_image_load")
public func kp_image_load(_ bytes: UnsafePointer<UInt8>, _ len: Int, _ outW: UnsafeMutablePointer<Int>, _ outH: UnsafeMutablePointer<Int>) -> UnsafeMutablePointer<UInt8>? {
    let data = Data(bytes: bytes, count: len) as CFData
    guard let src = CGImageSourceCreateWithData(data, nil), CGImageSourceGetCount(src) > 0,
          let img = CGImageSourceCreateImageAtIndex(src, 0, nil) else { return nil }
    let props = CGImageSourceCopyPropertiesAtIndex(src, 0, nil) as? [CFString: Any]
    let orient = (props?[kCGImagePropertyOrientation] as? NSNumber)?.intValue ?? 1
    let (w, h) = (img.width, img.height)
    guard w > 0, h > 0, let srgb = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
    // sRGB の 16 bit・α を掛けた形に描く（8 bit で描くと半透明の所で 1 ずれる）
    var b16 = [UInt16](repeating: 0, count: w * h * 4)
    let ok: Bool = b16.withUnsafeMutableBytes { raw in
        guard let ctx = CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 16, bytesPerRow: w * 8, space: srgb,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder16Little.rawValue) else { return false }
        ctx.draw(img, in: CGRect(x: 0, y: 0, width: w, height: h))
        return true
    }
    if !ok { return nil }
    // 完全に透明な画素の色は、α を掛けた形では 0 になる。sips は元の色を残すので、α を見ない形でもう 1 度描いて色を取る
    let hasAlpha = ![.none, .noneSkipLast, .noneSkipFirst].contains(img.alphaInfo)
    var bare: [UInt16]? = nil
    if hasAlpha && b16.enumerated().contains(where: { $0.offset % 4 == 3 && $0.element == 0 }) {
        let skip: CGImageAlphaInfo = [.last, .premultipliedLast].contains(img.alphaInfo) ? .noneSkipLast : .noneSkipFirst
        let info = (img.bitmapInfo.rawValue & ~CGBitmapInfo.alphaInfoMask.rawValue) | skip.rawValue
        if let provider = img.dataProvider, let space = img.colorSpace,
           let opaque = CGImage(width: w, height: h, bitsPerComponent: img.bitsPerComponent, bitsPerPixel: img.bitsPerPixel, bytesPerRow: img.bytesPerRow,
                                space: space, bitmapInfo: CGBitmapInfo(rawValue: info), provider: provider, decode: img.decode,
                                shouldInterpolate: false, intent: img.renderingIntent) {
            var b = [UInt16](repeating: 0, count: w * h * 4)
            let drew: Bool = b.withUnsafeMutableBytes { raw in
                guard let ctx = CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 16, bytesPerRow: w * 8, space: srgb,
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder16Little.rawValue) else { return false }
                ctx.draw(opaque, in: CGRect(x: 0, y: 0, width: w, height: h))
                return true
            }
            if drew { bare = b }
        }
    }
    // 向き（EXIF の Orientation 1〜8）: 出来上がりの (x, y) が元のどの画素か
    let swap = orient >= 5 && orient <= 8
    let (dw, dh) = swap ? (h, w) : (w, h)
    func source(_ x: Int, _ y: Int) -> Int {
        switch orient {
        case 2: return y * w + (w - 1 - x)
        case 3: return (h - 1 - y) * w + (w - 1 - x)
        case 4: return (h - 1 - y) * w + x
        case 5: return x * w + y
        case 6: return (h - 1 - x) * w + y
        case 7: return (h - 1 - x) * w + (w - 1 - y)
        case 8: return x * w + (w - 1 - y)
        default: return y * w + x
        }
    }
    guard let out = malloc(dw * dh * 4)?.assumingMemoryBound(to: UInt8.self) else { return nil }
    for y in 0..<dh {
        for x in 0..<dw {
            let s = source(x, y) * 4, d = (y * dw + x) * 4
            let a = Double(b16[s + 3])
            out[d + 3] = UInt8((a / 65535 * 255).rounded())
            for c in 0..<3 {
                if a == 0 {
                    out[d + c] = bare.map { UInt8((Double($0[s + c]) / 65535 * 255).rounded()) } ?? 0
                } else {
                    out[d + c] = UInt8(min(255, (Double(b16[s + c]) / a * 255).rounded()))
                }
            }
        }
    }
    outW.pointee = dw
    outH.pointee = dh
    return out
}

/// Swift の層が malloc で返したものを放す
@_cdecl("kp_free")
public func kp_free(_ p: UnsafeMutableRawPointer?) {
    free(p)
}
