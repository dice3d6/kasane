// kasane の Swift の層: 音の読み込み（GDR-IO-017）。音のファイルの、Rust が決めた範囲（始まりと長さ）を、
// Rust が決めた周波数・ch の数の数の列（f32・左右を交互）に読む。ch の数・周波数の違いは読むときに OS に直させる。
// 判断は持たない（どこを切るか・音量・フェード・合わせ・抑えは Rust）。

import AVFoundation
import CoreMedia
import Foundation

private func audioTrack(_ path: String) -> (AVURLAsset, AVAssetTrack)? {
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    guard let track = asset.tracks(withMediaType: .audio).first else { return nil }
    return (asset, track)
}

private func why(_ path: String) -> String {
    if !FileManager.default.fileExists(atPath: path) {
        return "\(path): ファイルがありません"
    }
    let asset = AVURLAsset(url: URL(fileURLWithPath: path))
    if asset.hasProtectedContent {
        return "\(path): 守られたファイル（買った曲など）は使えません"
    }
    return "\(path): 音として読めません（MP3・M4A・WAV・AIFF など、OS が読める音のファイルを渡してください）"
}

/// 曲の長さ（秒）。読めなければ負の値を返し、誤りの文を err に malloc で返す（kp_free で放す）
@_cdecl("kp_audio_duration")
public func kp_audio_duration(_ cpath: UnsafePointer<CChar>, _ err: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Double {
    let path = String(cString: cpath)
    guard let (asset, _) = audioTrack(path), !asset.hasProtectedContent else {
        err.pointee = strdup(why(path))
        return -1
    }
    let d = CMTimeGetSeconds(asset.duration)
    if !d.isFinite || d <= 0 {
        err.pointee = strdup(why(path))
        return -1
    }
    err.pointee = nil
    return d
}

/// 始まり start 秒から長さ len 秒を、rate Hz・ch ch の f32（左右を交互）に読む。標本の数（1 ch あたり）を frames に返す。
/// 戻りは malloc の数の列（kp_free で放す）。失敗は NULL で、誤りの文を err に返す
@_cdecl("kp_audio_read")
public func kp_audio_read(_ cpath: UnsafePointer<CChar>, _ start: Double, _ len: Double, _ rate: Int32, _ ch: Int32, _ frames: UnsafeMutablePointer<Int>, _ err: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> UnsafeMutablePointer<Float>? {
    let path = String(cString: cpath)
    err.pointee = nil
    frames.pointee = 0
    guard let (asset, track) = audioTrack(path), !asset.hasProtectedContent else {
        err.pointee = strdup(why(path))
        return nil
    }
    do {
        let reader = try AVAssetReader(asset: asset)
        reader.timeRange = CMTimeRange(start: CMTime(seconds: start, preferredTimescale: 1_000_000), duration: CMTime(seconds: len, preferredTimescale: 1_000_000))
        let settings: [String: Any] = [
            AVFormatIDKey: kAudioFormatLinearPCM,
            AVLinearPCMIsFloatKey: true,
            AVLinearPCMBitDepthKey: 32,
            AVLinearPCMIsNonInterleaved: false,
            AVLinearPCMIsBigEndianKey: false,
            AVSampleRateKey: Int(rate),
            AVNumberOfChannelsKey: Int(ch),
        ]
        let out = AVAssetReaderAudioMixOutput(audioTracks: [track], audioSettings: settings)
        guard reader.canAdd(out) else {
            err.pointee = strdup("\(path): 音を \(rate) Hz・\(ch) ch に直して読めません")
            return nil
        }
        reader.add(out)
        guard reader.startReading() else {
            err.pointee = strdup("\(path): 読み始められません: \(reader.error?.localizedDescription ?? "")")
            return nil
        }
        var data = [Float]()
        data.reserveCapacity(Int(len * Double(rate)) * Int(ch) + 4096)
        while let sb = out.copyNextSampleBuffer() {
            guard let bb = CMSampleBufferGetDataBuffer(sb) else { continue }
            let n = CMBlockBufferGetDataLength(bb)
            let k = n / MemoryLayout<Float>.size
            let old = data.count
            data.append(contentsOf: repeatElement(0, count: k))
            _ = data.withUnsafeMutableBytes { p in
                CMBlockBufferCopyDataBytes(bb, atOffset: 0, dataLength: k * MemoryLayout<Float>.size, destination: p.baseAddress! + old * MemoryLayout<Float>.size)
            }
        }
        if reader.status == .failed {
            err.pointee = strdup("\(path): 読めません: \(reader.error?.localizedDescription ?? "")")
            return nil
        }
        let m = malloc(max(data.count, 1) * MemoryLayout<Float>.size)!.assumingMemoryBound(to: Float.self)
        data.withUnsafeBufferPointer { p in
            if let b = p.baseAddress { m.update(from: b, count: data.count) }
        }
        frames.pointee = data.count / Int(ch)
        return m
    } catch let e {
        err.pointee = strdup("\(path): 読めません: \(e.localizedDescription)")
        return nil
    }
}
