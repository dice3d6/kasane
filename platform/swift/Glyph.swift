// kasane の Swift の層: 字の輪郭（GDR-FIT-016）。フォントの字の輪郭を、そのまま文字の列にして返す。
// 判断は持たない（折れ線にする・縮める・真ん中にそろえるのは Rust）。
//
// 返す列（1 行に 1 つ。数は空白で区切る。フォントの大きさ 1000 の単位で、y は上向き = フォントの座標のまま）:
//   G 文字          … 次の字の始まり（文字は 1 つ）
//   M x y           … 輪郭の始まり
//   L x y           … 線
//   Q cx cy x y     … 2 次の曲線
//   C ax ay bx by x y … 3 次の曲線
//   Z               … 輪郭を閉じる

import CoreGraphics
import CoreText
import Foundation

/// name（PostScript 名）のフォントで、chars の字を 1 つずつ輪郭の列にし、out に malloc で返す。成功で 1。誤りの文は err に malloc で返す
@_cdecl("kp_glyph_outline")
public func kp_glyph_outline(_ name: UnsafePointer<CChar>, _ chars: UnsafePointer<CChar>,
                             _ out: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>,
                             _ err: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32 {
    func fail(_ m: String) -> Int32 {
        err.pointee = strdup(m)
        return 0
    }
    let fname = String(cString: name)
    let font = CTFontCreateWithName(fname as CFString, 1000, nil)
    // 無い名前は別のフォントで代わるので、名前を照らす
    guard CTFontCopyPostScriptName(font) as String == fname else { return fail("フォント \(fname) がありません") }
    var s = ""
    for ch in String(cString: chars) {
        var u = Array(String(ch).utf16)
        var g = [CGGlyph](repeating: 0, count: u.count)
        guard CTFontGetGlyphsForCharacters(font, &u, &g, u.count), g[0] != 0 else { return fail("フォント \(fname) に字「\(ch)」がありません") }
        guard let path = CTFontCreatePathForGlyph(font, g[0], nil), !path.isEmpty else { return fail("フォント \(fname) の字「\(ch)」に輪郭がありません") }
        s += "G \(ch)\n"
        path.applyWithBlock { e in
            let p = e.pointee.points
            switch e.pointee.type {
            case .moveToPoint: s += "M \(p[0].x) \(p[0].y)\n"
            case .addLineToPoint: s += "L \(p[0].x) \(p[0].y)\n"
            case .addQuadCurveToPoint: s += "Q \(p[0].x) \(p[0].y) \(p[1].x) \(p[1].y)\n"
            case .addCurveToPoint: s += "C \(p[0].x) \(p[0].y) \(p[1].x) \(p[1].y) \(p[2].x) \(p[2].y)\n"
            case .closeSubpath: s += "Z\n"
            @unknown default: break
            }
        }
    }
    out.pointee = strdup(s)
    return 1
}
