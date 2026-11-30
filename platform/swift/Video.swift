// kasane の Swift の層: 動画の書き出し（GDR-IO-013）。コマ（上の行から RGB 24 bit）を受け取り、AVAssetWriter で H.264 の MP4 に書く。
// 判断は持たない（大きさ・コマの速さ・ビットレートは Rust が決めて渡す）。
// 圧縮の品質（AVVideoQualityKey）は iOS シミュレータの H.264 で使えず例外で止まるので、どこでも使えるビットレートで決める。

import AVFoundation
import CoreMedia
import CoreVideo
import Foundation

final class Encoder {
    var writer: AVAssetWriter?
    var input: AVAssetWriterInput?
    var adaptor: AVAssetWriterInputPixelBufferAdaptor?
    let w: Int, h: Int, fps: Int32
    var n: Int64 = 0
    var error: String?

    init(path: String, w: Int, h: Int, fps: Int32, bitrate: Int) {
        self.w = w
        self.h = h
        self.fps = fps
        let url = URL(fileURLWithPath: path)
        try? FileManager.default.removeItem(at: url)
        do {
            let writer = try AVAssetWriter(outputURL: url, fileType: .mp4)
            writer.shouldOptimizeForNetworkUse = true
            let settings: [String: Any] = [
                AVVideoCodecKey: AVVideoCodecType.h264,
                AVVideoWidthKey: w,
                AVVideoHeightKey: h,
                AVVideoCompressionPropertiesKey: [
                    AVVideoAverageBitRateKey: bitrate,
                    AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
                    AVVideoMaxKeyFrameIntervalKey: Int(fps) * 2,
                ],
                AVVideoColorPropertiesKey: [
                    AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
                    AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
                    AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
                ],
            ]
            let input = AVAssetWriterInput(mediaType: .video, outputSettings: settings)
            input.expectsMediaDataInRealTime = false
            let adaptor = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: [
                kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
                kCVPixelBufferWidthKey as String: w,
                kCVPixelBufferHeightKey as String: h,
            ])
            guard writer.canAdd(input) else {
                error = "動画の設定が使えません（\(w)×\(h)）"
                return
            }
            writer.add(input)
            guard writer.startWriting() else {
                error = "動画を書き始められません: \(writer.error?.localizedDescription ?? "")"
                return
            }
            writer.startSession(atSourceTime: .zero)
            self.writer = writer
            self.input = input
            self.adaptor = adaptor
        } catch let e {
            error = "動画を作れません: \(e.localizedDescription)"
        }
    }

    func push(_ rgb: UnsafePointer<UInt8>) -> Bool {
        guard error == nil, let writer, let input, let adaptor else { return false }
        // 書き手の用意ができるまで待つ（待たずに足すとコマが落ちる）
        while !input.isReadyForMoreMediaData {
            if writer.status == .failed {
                error = "動画の書き出しに失敗しました: \(writer.error?.localizedDescription ?? "")"
                return false
            }
            usleep(1000)
        }
        var pb: CVPixelBuffer?
        if let pool = adaptor.pixelBufferPool {
            CVPixelBufferPoolCreatePixelBuffer(nil, pool, &pb)
        } else {
            CVPixelBufferCreate(nil, w, h, kCVPixelFormatType_32BGRA, nil, &pb)
        }
        guard let pb else {
            error = "コマの入れ物を作れません"
            return false
        }
        CVPixelBufferLockBaseAddress(pb, [])
        let base = CVPixelBufferGetBaseAddress(pb)!.assumingMemoryBound(to: UInt8.self)
        let stride = CVPixelBufferGetBytesPerRow(pb)
        for y in 0..<h {
            let row = base + y * stride
            let src = rgb + y * w * 3
            for x in 0..<w {
                row[x * 4] = src[x * 3 + 2]
                row[x * 4 + 1] = src[x * 3 + 1]
                row[x * 4 + 2] = src[x * 3]
                row[x * 4 + 3] = 255
            }
        }
        CVPixelBufferUnlockBaseAddress(pb, [])
        if !adaptor.append(pb, withPresentationTime: CMTime(value: n, timescale: fps)) {
            error = "コマを足せません: \(writer.error?.localizedDescription ?? "")"
            return false
        }
        n += 1
        return true
    }

    func finish() -> Bool {
        guard error == nil, let writer, let input else { return false }
        input.markAsFinished()
        // 最後のコマにも 1 コマぶんの長さを持たせる
        writer.endSession(atSourceTime: CMTime(value: n, timescale: fps))
        let done = DispatchSemaphore(value: 0)
        writer.finishWriting { done.signal() }
        done.wait()
        if writer.status != .completed {
            error = "動画を書き終えられません: \(writer.error?.localizedDescription ?? "")"
            return false
        }
        return true
    }

    func cancel() {
        if let writer, writer.status == .writing {
            writer.cancelWriting()
        }
    }
}

/// 書き手を作る。失敗しても返し、誤りは kp_video_error で取り出す
@_cdecl("kp_video_open")
public func kp_video_open(_ path: UnsafePointer<CChar>, _ w: Int, _ h: Int, _ fps: Int32, _ bitrate: Int) -> UnsafeMutableRawPointer {
    Unmanaged.passRetained(Encoder(path: String(cString: path), w: w, h: h, fps: fps, bitrate: bitrate)).toOpaque()
}

/// コマを 1 つ足す（w×h×3 バイト）。成功で 1
@_cdecl("kp_video_push")
public func kp_video_push(_ e: UnsafeMutableRawPointer, _ rgb: UnsafePointer<UInt8>) -> Int32 {
    Unmanaged<Encoder>.fromOpaque(e).takeUnretainedValue().push(rgb) ? 1 : 0
}

/// 書き終えて書き手を放す（cancel が 1 なら書くのをやめる）。成功で 1。誤りの文は err に malloc で返す（kp_free で放す）
@_cdecl("kp_video_close")
public func kp_video_close(_ e: UnsafeMutableRawPointer, _ cancel: Int32, _ err: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>) -> Int32 {
    let enc = Unmanaged<Encoder>.fromOpaque(e).takeRetainedValue()
    var ok = false
    if cancel != 0 {
        enc.cancel()
    } else {
        ok = enc.finish()
    }
    err.pointee = enc.error.map { strdup($0) } ?? nil
    return ok ? 1 : 0
}

/// 今までの誤りの文（なければ NULL）。malloc で返す（kp_free で放す）
@_cdecl("kp_video_error")
public func kp_video_error(_ e: UnsafeMutableRawPointer) -> UnsafeMutablePointer<CChar>? {
    Unmanaged<Encoder>.fromOpaque(e).takeUnretainedValue().error.map { strdup($0) } ?? nil
}
