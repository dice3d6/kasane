// kasane の Swift の層: 動画のコマを前から順に読む（GDR-IO-022）。始まりの秒から、Rust が決めた大きさに OS が縮めた
// RGB のコマと時刻を 1 つずつ返す。向き（回転）は数で返し、回すのは Rust。判断は持たない（どのコマを使うか・切り抜き・繰り返しは Rust）。

import AVFoundation
import CoreMedia
import CoreVideo
import Foundation

private func videoWhy(_ path: String) -> String {
    if !FileManager.default.fileExists(atPath: path) {
        return "\(path): ファイルがありません"
    }
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    if asset.hasProtectedContent {
        return "\(path): 守られた動画（買った動画など）は使えません"
    }
    return "\(path): 動画として読めません（MP4・MOV など、OS が読める動画のファイルを渡してください）"
}

/// 動画の形: 幅・高さ（向きを直す前）・長さ（秒）・向き（度）・コマの速さ・音の道があるか。読めなければ 0 で、誤りの文を err に返す
@_cdecl("kp_vread_info")
public func kp_vread_info(_ cpath: UnsafePointer<CChar>, _ w: UnsafeMutablePointer<Int>, _ h: UnsafeMutablePointer<Int>, _ dur: UnsafeMutablePointer<Double>, _ rot: UnsafeMutablePointer<Int32>, _ fps: UnsafeMutablePointer<Double>, _ audio: UnsafeMutablePointer<Int32>, _ err: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32 {
    let path = String(cString: cpath)
    err.pointee = nil
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    guard !asset.hasProtectedContent, let track = asset.tracks(withMediaType: .video).first else {
        err.pointee = strdup(videoWhy(path))
        return 0
    }
    let size = track.naturalSize
    let d = CMTimeGetSeconds(asset.duration)
    if size.width < 1 || size.height < 1 || !d.isFinite || d <= 0 {
        err.pointee = strdup(videoWhy(path))
        return 0
    }
    let t = track.preferredTransform
    var deg = Int32((atan2(Double(t.b), Double(t.a)) * 180 / Double.pi).rounded())
    if deg < 0 { deg += 360 }
    w.pointee = Int(size.width.rounded())
    h.pointee = Int(size.height.rounded())
    dur.pointee = d
    rot.pointee = deg
    fps.pointee = Double(track.nominalFrameRate)
    audio.pointee = asset.tracks(withMediaType: .audio).isEmpty ? 0 : 1
    return 1
}

final class FrameReader {
    let reader: AVAssetReader
    let output: AVAssetReaderTrackOutput
    let w: Int
    let h: Int

    init(reader: AVAssetReader, output: AVAssetReaderTrackOutput, w: Int, h: Int) {
        self.reader = reader
        self.output = output
        self.w = w
        self.h = h
    }
}

/// start 秒から、w×h（向きを直す前の向き）に縮めて読む。失敗は NULL で、誤りの文を err に返す
@_cdecl("kp_vread_open")
public func kp_vread_open(_ cpath: UnsafePointer<CChar>, _ start: Double, _ w: Int, _ h: Int, _ err: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> UnsafeMutableRawPointer? {
    let path = String(cString: cpath)
    err.pointee = nil
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    guard !asset.hasProtectedContent, let track = asset.tracks(withMediaType: .video).first else {
        err.pointee = strdup(videoWhy(path))
        return nil
    }
    do {
        let reader = try AVAssetReader(asset: asset)
        let s = max(0, start)
        reader.timeRange = CMTimeRange(start: CMTime(seconds: s, preferredTimescale: 600), duration: .positiveInfinity)
        let settings: [String: Any] = [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey as String: w,
            kCVPixelBufferHeightKey as String: h,
            AVVideoColorPropertiesKey: [
                AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
                AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
                AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
            ],
        ]
        let out = AVAssetReaderTrackOutput(track: track, outputSettings: settings)
        out.alwaysCopiesSampleData = false
        guard reader.canAdd(out) else {
            err.pointee = strdup(videoWhy(path))
            return nil
        }
        reader.add(out)
        guard reader.startReading() else {
            err.pointee = strdup("\(path): 動画を読み始められません（\(reader.error?.localizedDescription ?? "")）")
            return nil
        }
        return Unmanaged.passRetained(FrameReader(reader: reader, output: out, w: w, h: h)).toOpaque()
    } catch {
        err.pointee = strdup("\(path): \(error.localizedDescription)")
        return nil
    }
}

/// 次のコマを w×h×3 の RGB で out に書き、時刻（秒。動画の頭から）を pts に返す。1 はコマ・0 は終わり・−1 は誤り
@_cdecl("kp_vread_next")
public func kp_vread_next(_ hp: UnsafeMutableRawPointer, _ out: UnsafeMutablePointer<UInt8>, _ pts: UnsafeMutablePointer<Double>) -> Int32 {
    let r = Unmanaged<FrameReader>.fromOpaque(hp).takeUnretainedValue()
    while true {
        guard let sb = r.output.copyNextSampleBuffer() else {
            return r.reader.status == .failed ? -1 : 0
        }
        guard let pb = CMSampleBufferGetImageBuffer(sb) else { continue }
        pts.pointee = CMTimeGetSeconds(CMSampleBufferGetPresentationTimeStamp(sb))
        CVPixelBufferLockBaseAddress(pb, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(pb, .readOnly) }
        let (pw, ph) = (CVPixelBufferGetWidth(pb), CVPixelBufferGetHeight(pb))
        guard let base = CVPixelBufferGetBaseAddress(pb)?.assumingMemoryBound(to: UInt8.self) else { return -1 }
        let row = CVPixelBufferGetBytesPerRow(pb)
        // 縮めた大きさが違うときは近い画素を拾う（OS が縮めない場合の備え）
        for y in 0..<r.h {
            let sy = min(ph - 1, y * ph / r.h)
            let src = base + sy * row
            let dst = out + y * r.w * 3
            for x in 0..<r.w {
                let sx = min(pw - 1, x * pw / r.w) * 4
                dst[x * 3] = src[sx + 2]
                dst[x * 3 + 1] = src[sx + 1]
                dst[x * 3 + 2] = src[sx]
            }
        }
        return 1
    }
}

@_cdecl("kp_vread_close")
public func kp_vread_close(_ hp: UnsafeMutableRawPointer) {
    let r = Unmanaged<FrameReader>.fromOpaque(hp).takeRetainedValue()
    r.reader.cancelReading()
}
