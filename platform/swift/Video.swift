// kasane の Swift の層: 動画の書き出し（GDR-IO-013）。コマ（上の行から RGB 24 bit）を受け取り、AVAssetWriter で H.264 の MP4 に書く。
// 透明のとき（GDR-IO-016）はコマを RGBA 32 bit（透明を掛けない色 = straight）で受け取り、ProRes 4444 の QuickTime に書く。
// 判断は持たない（大きさ・コマの速さ・ビットレートは Rust が決めて渡す）。
// 音（GDR-IO-017）: Rust が決めた周波数・ch の数・ビットレートで AAC の入力を 1 つ足し、コマごとに音の数の列（f32・左右を交互）を受け取る。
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
    /// 0: H.264 の MP4（RGB）・1: ProRes 4444 の QuickTime（RGBA。GDR-IO-016）
    let mode: Int32
    var n: Int64 = 0
    var error: String?
    /// 音の入力（なければ音なし）と、周波数・ch の数・書いた標本の数・音の形式
    var ainput: AVAssetWriterInput?
    var arate: Int32 = 0
    var ach: Int = 0
    var apos: Int64 = 0
    var afmt: CMAudioFormatDescription?
    /// まだ書き手に渡していない音（書き手は映像と音を交互に取るので、映像が待つ間にここから流す）
    var pending: [CMSampleBuffer] = []
    /// 音を全部渡し終えたか（待ち行列が空になったら音の入力を閉じる。開いたままだと、書き手が終わり近くで次の音を待ち続ける）
    var audioDone = false
    var audioClosed = false

    /// 音の入力の用意ができている間、待っている音を渡す
    func drainAudio() -> Bool {
        guard let ai = ainput else { return true }
        while let sb = pending.first, ai.isReadyForMoreMediaData {
            if !ai.append(sb) {
                error = "音を足せません: \(writer?.error?.localizedDescription ?? "")"
                return false
            }
            pending.removeFirst()
        }
        if audioDone && pending.isEmpty && !audioClosed {
            ai.markAsFinished()
            audioClosed = true
        }
        return true
    }

    /// 音を全部渡し終えた
    func endAudio() -> Bool {
        audioDone = true
        return drainAudio()
    }

    init(path: String, w: Int, h: Int, fps: Int32, bitrate: Int, mode: Int32, arate: Int32, ach: Int32, abitrate: Int) {
        self.w = w
        self.h = h
        self.fps = fps
        self.mode = mode
        let url = URL(fileURLWithPath: path)
        try? FileManager.default.removeItem(at: url)
        do {
            let writer = try AVAssetWriter(outputURL: url, fileType: mode == 0 ? .mp4 : .mov)
            // 目次を前へ移すのは MP4 だけ（大きな ProRes を書き直さない）
            writer.shouldOptimizeForNetworkUse = mode == 0
            let color: [String: Any] = [
                AVVideoColorPrimariesKey: AVVideoColorPrimaries_ITU_R_709_2,
                AVVideoTransferFunctionKey: AVVideoTransferFunction_ITU_R_709_2,
                AVVideoYCbCrMatrixKey: AVVideoYCbCrMatrix_ITU_R_709_2,
            ]
            var settings: [String: Any] = [
                AVVideoWidthKey: w,
                AVVideoHeightKey: h,
                AVVideoColorPropertiesKey: color,
            ]
            // 設定は符号化ごとに組む（ProRes 4444 に圧縮の設定を渡すと使えない設定になり、例外で落ちる）
            switch mode {
            case 1:
                settings[AVVideoCodecKey] = AVVideoCodecType.proRes4444
            default:
                settings[AVVideoCodecKey] = AVVideoCodecType.h264
                settings[AVVideoCompressionPropertiesKey] = [
                    AVVideoAverageBitRateKey: bitrate,
                    AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel,
                    AVVideoMaxKeyFrameIntervalKey: Int(fps) * 2,
                ]
            }
            // 作る前に確かめる（使えない設定で AVAssetWriterInput を作ると例外でプロセスごと落ちる）
            guard writer.canApply(outputSettings: settings, forMediaType: .video) else {
                error = mode == 0 ? "動画の設定が使えません（\(w)×\(h)）" : "この機種では透明付きの動画（ProRes 4444）を書けません（\(w)×\(h)）"
                return
            }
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
            if arate > 0 {
                // 音の入力: 作る前に確かめる（使えない設定で作ると例外でプロセスごと落ちる。GDR-IO-016 と同じ）
                let aset: [String: Any] = [
                    AVFormatIDKey: kAudioFormatMPEG4AAC,
                    AVSampleRateKey: Int(arate),
                    AVNumberOfChannelsKey: Int(ach),
                    AVEncoderBitRateKey: abitrate,
                ]
                guard writer.canApply(outputSettings: aset, forMediaType: .audio) else {
                    error = "音の設定が使えません（AAC・\(arate) Hz・\(ach) ch・\(abitrate / 1000) kbps）"
                    return
                }
                let ai = AVAssetWriterInput(mediaType: .audio, outputSettings: aset)
                ai.expectsMediaDataInRealTime = false
                guard writer.canAdd(ai) else {
                    error = "音の入力を足せません（AAC・\(arate) Hz・\(ach) ch）"
                    return
                }
                writer.add(ai)
                var asbd = AudioStreamBasicDescription(
                    mSampleRate: Float64(arate), mFormatID: kAudioFormatLinearPCM,
                    mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
                    mBytesPerPacket: UInt32(4 * ach), mFramesPerPacket: 1, mBytesPerFrame: UInt32(4 * ach),
                    mChannelsPerFrame: UInt32(ach), mBitsPerChannel: 32, mReserved: 0)
                var fmt: CMAudioFormatDescription?
                CMAudioFormatDescriptionCreate(allocator: nil, asbd: &asbd, layoutSize: 0, layout: nil, magicCookieSize: 0, magicCookie: nil, extensions: nil, formatDescriptionOut: &fmt)
                guard fmt != nil else {
                    error = "音の形式を作れません（\(arate) Hz・\(ach) ch）"
                    return
                }
                self.ainput = ai
                self.arate = arate
                self.ach = Int(ach)
                self.afmt = fmt
            }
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

    func push(_ px: UnsafePointer<UInt8>) -> Bool {
        guard error == nil, let writer, let input, let adaptor else { return false }
        // 書き手の用意ができるまで待つ（待たずに足すとコマが落ちる）。待つ間に、待っている音を渡す
        while !input.isReadyForMoreMediaData {
            if !drainAudio() { return false }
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
        if mode != 0 {
            // 透明を掛けない色（straight）の印を全部のコマに（印が食い違うと符号化が失敗する。GDR-IO-016）
            CVBufferSetAttachment(pb, kCVImageBufferAlphaChannelModeKey, kCVImageBufferAlphaChannelMode_StraightAlpha, .shouldPropagate)
        }
        CVPixelBufferLockBaseAddress(pb, [])
        let base = CVPixelBufferGetBaseAddress(pb)!.assumingMemoryBound(to: UInt8.self)
        let stride = CVPixelBufferGetBytesPerRow(pb)
        let ch = mode == 0 ? 3 : 4
        for y in 0..<h {
            let row = base + y * stride
            let src = px + y * w * ch
            for x in 0..<w {
                row[x * 4] = src[x * ch + 2]
                row[x * 4 + 1] = src[x * ch + 1]
                row[x * 4 + 2] = src[x * ch]
                row[x * 4 + 3] = ch == 4 ? src[x * 4 + 3] : 255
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

    /// 音を足す（frames 標本・ch の数ぶん交互の f32）。待ち行列に入れ、書き手が取れる分だけ渡す
    func pushAudio(_ p: UnsafePointer<Float>, _ frames: Int) -> Bool {
        guard error == nil, writer != nil, ainput != nil, let afmt else { return false }
        if frames == 0 { return true }
        let bytes = frames * ach * MemoryLayout<Float>.size
        var bb: CMBlockBuffer?
        CMBlockBufferCreateWithMemoryBlock(allocator: nil, memoryBlock: nil, blockLength: bytes, blockAllocator: nil, customBlockSource: nil, offsetToData: 0, dataLength: bytes, flags: 0, blockBufferOut: &bb)
        guard let bb, CMBlockBufferReplaceDataBytes(with: p, blockBuffer: bb, offsetIntoDestination: 0, dataLength: bytes) == noErr else {
            error = "音の入れ物を作れません"
            return false
        }
        var sb: CMSampleBuffer?
        CMAudioSampleBufferCreateReadyWithPacketDescriptions(allocator: nil, dataBuffer: bb, formatDescription: afmt, sampleCount: frames, presentationTimeStamp: CMTime(value: apos, timescale: arate), packetDescriptions: nil, sampleBufferOut: &sb)
        guard let sb else {
            error = "音の入れ物を作れません"
            return false
        }
        pending.append(sb)
        apos += Int64(frames)
        return drainAudio()
    }

    func finish() -> Bool {
        guard error == nil, let writer, let input else { return false }
        input.markAsFinished()
        // 残りの音を全部渡してから終える
        if ainput != nil {
            audioDone = true
            while !pending.isEmpty || !audioClosed {
                if !drainAudio() { return false }
                if writer.status == .failed {
                    error = "音の書き出しに失敗しました: \(writer.error?.localizedDescription ?? "")"
                    return false
                }
                if !pending.isEmpty { usleep(1000) }
            }
        }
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

/// 書き手を作る（mode は Encoder を参照）。失敗しても返し、誤りは kp_video_error で取り出す
/// arate が 0 なら音なし。ほかは AAC の音の入力を足す（arate Hz・ach ch・abitrate ビット毎秒。GDR-IO-017）
@_cdecl("kp_video_open")
public func kp_video_open(_ path: UnsafePointer<CChar>, _ w: Int, _ h: Int, _ fps: Int32, _ bitrate: Int, _ mode: Int32, _ arate: Int32, _ ach: Int32, _ abitrate: Int) -> UnsafeMutableRawPointer {
    Unmanaged.passRetained(Encoder(path: String(cString: path), w: w, h: h, fps: fps, bitrate: bitrate, mode: mode, arate: arate, ach: ach, abitrate: abitrate)).toOpaque()
}

/// 音を全部渡し終えた（GDR-IO-017）。成功で 1
@_cdecl("kp_video_end_audio")
public func kp_video_end_audio(_ e: UnsafeMutableRawPointer) -> Int32 {
    Unmanaged<Encoder>.fromOpaque(e).takeUnretainedValue().endAudio() ? 1 : 0
}

/// 音を足す（frames 標本。ch の数ぶん交互の f32）。成功で 1
@_cdecl("kp_video_push_audio")
public func kp_video_push_audio(_ e: UnsafeMutableRawPointer, _ p: UnsafePointer<Float>, _ frames: Int) -> Int32 {
    Unmanaged<Encoder>.fromOpaque(e).takeUnretainedValue().pushAudio(p, frames) ? 1 : 0
}

/// コマを 1 つ足す（w×h×3 バイト。透明のときは w×h×4）。成功で 1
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
