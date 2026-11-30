// kasane の Swift の層: 文字の絵（GDR-IO-014）。Rust が作った描く指示の列を、背景が透明な RGBA にする。
// 判断は持たない（文字・大きさ・位置・色は Rust が決めて渡す）。
//
// 指示の列（1 行に 1 つ。数は空白で区切る。座標は左上が原点で下向き）:
//   R x y 幅 高さ R G B 不透明度          … 四角を塗る
//   T x y 大きさ 太さ R G B 不透明度 文言  … x を真ん中・y を基準線にして文字を書く（文言は行の残り全部）。太さ 600 以上 → W8（以前の sips の描画と墨の量が近く、iOS にもある最も太いもの。iOS に W9 はない）

import CoreGraphics
import CoreText
import Foundation

private func color(_ f: [Substring], _ i: Int) -> CGColor? {
    guard let r = Double(f[i]), let g = Double(f[i + 1]), let b = Double(f[i + 2]), let a = Double(f[i + 3]) else { return nil }
    return CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!, components: [r / 255, g / 255, b / 255, a])
}

/// 描く指示の列を w×h の RGBA（8 bit・α を掛けない・上の行から）にして out（w*h*4 バイト）に書く。成功で 1。誤りの文は err に malloc で返す
@_cdecl("kp_text_render")
public func kp_text_render(_ spec: UnsafePointer<CChar>, _ w: Int, _ h: Int, _ out: UnsafeMutablePointer<UInt8>,
                           _ err: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32 {
    func fail(_ m: String) -> Int32 {
        err.pointee = strdup(m)
        return 0
    }
    guard w > 0, h > 0, let srgb = CGColorSpace(name: CGColorSpace.sRGB) else { return fail("文字の絵の大きさが正しくありません") }
    var b16 = [UInt16](repeating: 0, count: w * h * 4)
    let res: String? = b16.withUnsafeMutableBytes { raw in
        guard let ctx = CGContext(data: raw.baseAddress, width: w, height: h, bitsPerComponent: 16, bytesPerRow: w * 8, space: srgb,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder16Little.rawValue) else {
            return "文字の絵を作れません"
        }
        // 左上を原点・下向きにする
        ctx.translateBy(x: 0, y: CGFloat(h))
        ctx.scaleBy(x: 1, y: -1)
        ctx.setAllowsAntialiasing(true)
        ctx.setShouldSmoothFonts(false)
        for line in String(cString: spec).split(separator: "\n", omittingEmptySubsequences: true) {
            let f = line.split(separator: " ", maxSplits: line.first == "T" ? 9 : 8, omittingEmptySubsequences: false)
            switch f.first {
            case "R":
                guard f.count == 9, let x = Double(f[1]), let y = Double(f[2]), let rw = Double(f[3]), let rh = Double(f[4]), let c = color(f, 5) else {
                    return "四角の指示が読めません: \(line)"
                }
                ctx.setFillColor(c)
                ctx.fill(CGRect(x: x, y: y, width: rw, height: rh))
            case "T":
                guard f.count == 10, let x = Double(f[1]), let y = Double(f[2]), let size = Double(f[3]), let weight = Int(f[4]), let c = color(f, 5) else {
                    return "文字の指示が読めません: \(line)"
                }
                let name = weight >= 600 ? "HiraginoSans-W8" : "HiraginoSans-W6"
                let font = CTFontCreateWithName(name as CFString, size, nil)
                guard CTFontCopyPostScriptName(font) as String == name else { return "字体 \(name) がありません" }
                let attr = NSAttributedString(string: String(f[9]), attributes: [
                    NSAttributedString.Key(kCTFontAttributeName as String): font,
                    NSAttributedString.Key(kCTForegroundColorAttributeName as String): c,
                ])
                let ct = CTLineCreateWithAttributedString(attr)
                let width = CTLineGetTypographicBounds(ct, nil, nil, nil)
                ctx.saveGState()
                ctx.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
                ctx.textPosition = CGPoint(x: x - width / 2, y: y)
                CTLineDraw(ct, ctx)
                ctx.restoreGState()
            default:
                return "描く指示が読めません: \(line)"
            }
        }
        return nil
    }
    if let res { return fail(res) }
    for i in 0..<(w * h) {
        let a = Double(b16[i * 4 + 3])
        out[i * 4 + 3] = UInt8((a / 65535 * 255).rounded())
        for c in 0..<3 {
            out[i * 4 + c] = a == 0 ? 0 : UInt8(min(255, (Double(b16[i * 4 + c]) / a * 255).rounded()))
        }
    }
    return 1
}
