// kasane の Swift の層: 字の輪郭（GDR-FIT-016）。フォントの字の輪郭を、そのまま文字の列にして返す。
// 判断は持たない（折れ線にする・縮める・真ん中にそろえる・輪郭のない字を空白とみなすかは Rust）。
//
// 返す列（1 行に 1 つ。数は空白で区切る。フォントの大きさ 1000 の単位で、y は上向き = フォントの座標のまま）:
//   F 上の高さ 下の深さ … フォントの字の枠（CTFontGetAscent・CTFontGetDescent。行間は入れない。列の頭に 1 回。GDR-FIT-019）
//   G 文字          … 次の字の始まり（文字は Unicode のスカラー値 1 つ。隣の字と結合させない。GDR-FIT-020）
//   A 送り幅        … その字の送り幅（G の次。GDR-FIT-019）。フォントに字形のない字は G だけ（A も輪郭もなし。誤りにするかは Rust。GDR-FIT-020）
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
    var s = "F \(CTFontGetAscent(font)) \(CTFontGetDescent(font))\n"
    for ch in String(cString: chars).unicodeScalars {
        var u = Array(String(ch).utf16)
        var g = [CGGlyph](repeating: 0, count: u.count)
        guard CTFontGetGlyphsForCharacters(font, &u, &g, u.count), g[0] != 0 else {
            s += "G \(ch)\n"
            continue
        }
        var adv = CGSize.zero
        CTFontGetAdvancesForGlyphs(font, .horizontal, &g, &adv, 1)
        s += "G \(ch)\nA \(adv.width)\n"
        // 輪郭のない字（空白など）は G と A だけ（GDR-FIT-019）
        guard let path = CTFontCreatePathForGlyph(font, g[0], nil), !path.isEmpty else { continue }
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
