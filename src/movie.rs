//! 制作の過程の動画（GDR-IO-003）。描いている途中の絵をコマにし、圧縮しない QuickTime（`.mov`）に書いてから、
//! OS に付属の `/usr/bin/avconvert` で H.264 の MP4 にする。描き終えた後に再生するもの（描きながら見せない）。

use std::io::Write;

/// コマの数（コマ 0〜FRAMES）。30 コマ毎秒で 10 秒
pub const FRAMES: usize = 300;
/// 最後に完成の絵を止めるコマの数
pub const HOLD: usize = 30;
/// コマを取る時点の指数（序盤ほど細かく取る）
pub const POW: f64 = 3.0;
const AVCONVERT: &str = "/usr/bin/avconvert";

/// コマ k の時点: 探索の番号が ⌈N·(k/F)^p⌉ 以上になった最初のラウンドの終わり（コマ 0 は 0 = 図形を置く前）
pub fn thresholds(n: usize, frames: usize, p: f64) -> Vec<usize> {
    (0..=frames).map(|k| ((n as f64) * (k as f64 / frames as f64).powf(p)).ceil() as usize).collect()
}

/// 圧縮しない QuickTime（生の RGB 24 bit）を書く。コマの数と大きさは先に決める
pub struct MovWriter<W: Write> {
    out: W,
    w: usize,
    h: usize,
    total: usize,
    written: usize,
    /// 画素のデータの始まり（ftyp と mdat の頭の後。mdat の大きさが 32 bit を超えるときは 64 bit の頭で 16 バイト）
    start: u32,
}

fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
    v.extend_from_slice(kind);
    v.extend_from_slice(body);
    v
}

const MATRIX: [u32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];

impl<W: Write> MovWriter<W> {
    /// 幅は 8 の倍数・高さは偶数にしておく（frame を参照）
    pub fn new(mut out: W, w: usize, h: usize, total: usize) -> std::io::Result<Self> {
        let ftyp = atom(b"ftyp", &[b"qt  ".as_slice(), &0x2005_0300u32.to_be_bytes(), b"qt  "].concat());
        out.write_all(&ftyp)?;
        let data = (total * w * h * 3) as u64;
        // mdat の大きさが 32 bit に収まらなければ、64 bit の大きさの頭（大きさ 1 + 8 バイトの大きさ）にする（GDR-ANIM-005）
        let big = data + 8 > u32::MAX as u64;
        if big {
            out.write_all(&1u32.to_be_bytes())?;
            out.write_all(b"mdat")?;
            out.write_all(&(data + 16).to_be_bytes())?;
        } else {
            out.write_all(&((data + 8) as u32).to_be_bytes())?;
            out.write_all(b"mdat")?;
        }
        let start = 20 + if big { 16 } else { 8 };
        Ok(MovWriter { out, w, h, total, written: 0, start })
    }

    /// コマを 1 つ書く（上の行から、RGB の順）
    pub fn push(&mut self, rgb: &[u8]) -> std::io::Result<()> {
        assert_eq!(rgb.len(), self.w * self.h * 3);
        assert!(self.written < self.total);
        self.out.write_all(rgb)?;
        self.written += 1;
        Ok(())
    }

    /// 目次（moov）を書いて閉じる
    pub fn finish(mut self) -> std::io::Result<W> {
        assert_eq!(self.written, self.total);
        let (n, w, h) = (self.total as u32, self.w as u32, self.h as u32);
        let be = |v: u32| v.to_be_bytes();
        let be16 = |v: u16| v.to_be_bytes();
        let matrix: Vec<u8> = MATRIX.iter().flat_map(|v| v.to_be_bytes()).collect();
        let mut mvhd = vec![0u8; 4];
        mvhd.extend(be(0));
        mvhd.extend(be(0));
        mvhd.extend(be(30)); // 1 秒 = 30
        mvhd.extend(be(n));
        mvhd.extend(be(0x0001_0000)); // 速さ 1.0
        mvhd.extend(be16(0x0100)); // 音量 1.0
        mvhd.extend([0u8; 10]);
        mvhd.extend(&matrix);
        mvhd.extend([0u8; 24]);
        mvhd.extend(be(2)); // 次のトラックの番号
        let mut tkhd = vec![0, 0, 0, 3];
        tkhd.extend(be(0));
        tkhd.extend(be(0));
        tkhd.extend(be(1)); // トラックの番号
        tkhd.extend(be(0));
        tkhd.extend(be(n));
        tkhd.extend([0u8; 8]);
        tkhd.extend([0u8; 8]); // 重なり・組・音量・予約
        tkhd.extend(&matrix);
        tkhd.extend(be(w << 16));
        tkhd.extend(be(h << 16));
        let mut mdhd = vec![0u8; 4];
        mdhd.extend(be(0));
        mdhd.extend(be(0));
        mdhd.extend(be(30));
        mdhd.extend(be(n));
        mdhd.extend([0u8; 4]);
        let hdlr = |kind: &[u8; 4], sub: &[u8; 4]| {
            let mut v = vec![0u8; 4];
            v.extend_from_slice(kind);
            v.extend_from_slice(sub);
            v.extend([0u8; 12]);
            v.push(0); // 名前（空）
            atom(b"hdlr", &v)
        };
        let vmhd = atom(b"vmhd", &[0, 0, 0, 1, 0, 0x40, 0, 0, 0, 0, 0, 0]);
        let dref = atom(b"dref", &[vec![0u8; 4], be(1).to_vec(), atom(b"alis", &[0, 0, 0, 1])].concat());
        let dinf = atom(b"dinf", &dref);
        let mut raw = vec![0u8; 6];
        raw.extend(be16(1)); // データの参照
        raw.extend([0u8; 4]); // 版・改訂
        raw.extend([0u8; 4]); // 作り手
        raw.extend(be(0));
        raw.extend(be(0x200));
        raw.extend(be16(w as u16));
        raw.extend(be16(h as u16));
        raw.extend(be(0x0048_0000));
        raw.extend(be(0x0048_0000));
        raw.extend(be(0));
        raw.extend(be16(1));
        raw.extend([0u8; 32]); // 圧縮の名前（なし）
        raw.extend(be16(24));
        raw.extend(be16(0xFFFF));
        let stsd = atom(b"stsd", &[vec![0u8; 4], be(1).to_vec(), atom(b"raw ", &raw)].concat());
        let stts = atom(b"stts", &[vec![0u8; 4], be(1).to_vec(), be(n).to_vec(), be(1).to_vec()].concat());
        let stsc = atom(b"stsc", &[vec![0u8; 4], be(1).to_vec(), be(1).to_vec(), be(n).to_vec(), be(1).to_vec()].concat());
        let stsz = atom(b"stsz", &[vec![0u8; 4], be(w * h * 3).to_vec(), be(n).to_vec()].concat());
        let stco = atom(b"stco", &[vec![0u8; 4], be(1).to_vec(), be(self.start).to_vec()].concat());
        let stbl = atom(b"stbl", &[stsd, stts, stsc, stsz, stco].concat());
        let minf = atom(b"minf", &[vmhd, hdlr(b"dhlr", b"alis"), dinf, stbl].concat());
        let mdia = atom(b"mdia", &[atom(b"mdhd", &mdhd), hdlr(b"mhlr", b"vide"), minf].concat());
        let trak = atom(b"trak", &[atom(b"tkhd", &tkhd), mdia].concat());
        let moov = atom(b"moov", &[atom(b"mvhd", &mvhd), trak].concat());
        self.out.write_all(&moov)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// 評価の絵（RGB の小数、w × h）を 8 bit のコマにする。avconvert は幅が 8 の倍数・高さが偶数でないと失敗する
/// （実測: 216・224・800 は通り、220・222・798 は失敗）ので、端の列・行を写してそろえる
pub fn frame(cur: &[f64], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let (fw, fh) = (w.div_ceil(8) * 8, h + h % 2);
    let mut out = Vec::with_capacity(fw * fh * 3);
    for y in 0..fh {
        let sy = y.min(h - 1);
        for x in 0..fw {
            let sx = x.min(w - 1);
            for k in 0..3 {
                out.push(cur[(sy * w + sx) * 3 + k].round().clamp(0.0, 255.0) as u8);
            }
        }
    }
    (out, fw, fh)
}

/// 動画の画面（GDR-IO-006）。絵（w×h）を真ん中に置き、余白はぼかした絵で埋める。比の指定がなければ今の frame と同じ
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub w: usize,
    pub h: usize,
    pub fw: usize,
    pub fh: usize,
    pub ox: usize,
    pub oy: usize,
    aspect: bool,
}

impl Screen {
    /// 比 aw:ah の画面は「絵を含むいちばん小さい、その比の四角」。幅は 8 の倍数・高さは偶数（1:1 なら一辺を 8 の倍数）
    pub fn new(w: usize, h: usize, aspect: Option<(usize, usize)>) -> Screen {
        let Some((aw, ah)) = aspect else {
            return Screen { w, h, fw: w.div_ceil(8) * 8, fh: h + h % 2, ox: 0, oy: 0, aspect: false };
        };
        let r = aw as f64 / ah as f64;
        let sw = (w as f64).max(h as f64 * r).ceil() as usize;
        let sh = (h as f64).max(w as f64 / r).ceil() as usize;
        let (fw, fh) = if aw == ah {
            let side = sw.max(sh).div_ceil(8) * 8;
            (side, side)
        } else {
            (sw.div_ceil(8) * 8, sh + sh % 2)
        };
        Screen { w, h, fw, fh, ox: (fw - w) / 2, oy: (fh - h) / 2, aspect: true }
    }

    /// 絵の下の端（画面の座標）
    pub fn image_bottom(&self) -> usize {
        self.oy + self.h
    }

    /// 評価の絵をコマにする
    pub fn render(&self, cur: &[f64]) -> Vec<u8> {
        if !self.aspect {
            return frame(cur, self.w, self.h).0;
        }
        let (w, h, fw, fh) = (self.w, self.h, self.fw, self.fh);
        // 余白: 1/8 に縮め、箱のぼかしを 3 回、画面を覆うように双一次で広げ、0.6 倍に暗くする
        let (sw, sh) = (w.div_ceil(8).max(1), h.div_ceil(8).max(1));
        let mut small = vec![0.0f64; sw * sh * 3];
        let mut cnt = vec![0.0f64; sw * sh];
        for y in 0..h {
            for x in 0..w {
                let j = (y / 8) * sw + x / 8;
                for k in 0..3 {
                    small[j * 3 + k] += cur[(y * w + x) * 3 + k];
                }
                cnt[j] += 1.0;
            }
        }
        for j in 0..sw * sh {
            for k in 0..3 {
                small[j * 3 + k] /= cnt[j].max(1.0);
            }
        }
        let rad = ((0.04 * fw.min(fh) as f64) / 8.0).round().max(1.0) as i64;
        for _ in 0..3 {
            small = box_blur(&small, sw, sh, rad);
        }
        let scale = (sw as f64 / fw as f64).min(sh as f64 / fh as f64);
        let (cx, cy) = (sw as f64 / 2.0, sh as f64 / 2.0);
        let mut out = vec![0u8; fw * fh * 3];
        for y in 0..fh {
            for x in 0..fw {
                let (u, v) = (cx + (x as f64 + 0.5 - fw as f64 / 2.0) * scale - 0.5, cy + (y as f64 + 0.5 - fh as f64 / 2.0) * scale - 0.5);
                let c = bilinear(&small, sw, sh, u, v);
                for k in 0..3 {
                    out[(y * fw + x) * 3 + k] = (c[k] * 0.6).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        // 余白が 8 画素より小さい辺は、端の列・行を写す
        let (ex, ey) = (self.ox < 8, self.oy < 8);
        for y in 0..fh {
            for x in 0..fw {
                let in_x = x >= self.ox && x < self.ox + w;
                let in_y = y >= self.oy && y < self.oy + h;
                if !((in_x || ex) && (in_y || ey)) {
                    continue;
                }
                let sx = (x as i64 - self.ox as i64).clamp(0, w as i64 - 1) as usize;
                let sy = (y as i64 - self.oy as i64).clamp(0, h as i64 - 1) as usize;
                for k in 0..3 {
                    out[(y * fw + x) * 3 + k] = cur[(sy * w + sx) * 3 + k].round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        out
    }
}

pub fn box_blur(px: &[f64], w: usize, h: usize, r: i64) -> Vec<f64> {
    let pass = |src: &[f64], horiz: bool| {
        let mut out = vec![0.0; src.len()];
        for y in 0..h {
            for x in 0..w {
                let mut s = [0.0; 3];
                let mut n = 0.0;
                for d in -r..=r {
                    let (xx, yy) = if horiz { (x as i64 + d, y as i64) } else { (x as i64, y as i64 + d) };
                    if xx >= 0 && yy >= 0 && (xx as usize) < w && (yy as usize) < h {
                        let i = (yy as usize * w + xx as usize) * 3;
                        for k in 0..3 {
                            s[k] += src[i + k];
                        }
                        n += 1.0;
                    }
                }
                for k in 0..3 {
                    out[(y * w + x) * 3 + k] = s[k] / n;
                }
            }
        }
        out
    };
    pass(&pass(px, true), false)
}

/// 双一次で読む（端は切り詰め）
pub fn bilinear(px: &[f64], w: usize, h: usize, u: f64, v: f64) -> [f64; 3] {
    let u = u.clamp(0.0, (w - 1) as f64);
    let v = v.clamp(0.0, (h - 1) as f64);
    let (x0, y0) = (u.floor() as usize, v.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (u - x0 as f64, v - y0 as f64);
    let at = |x: usize, y: usize, k: usize| px[(y * w + x) * 3 + k];
    [0, 1, 2].map(|k| {
        let a = at(x0, y0, k) * (1.0 - fx) + at(x1, y0, k) * fx;
        let b = at(x0, y1, k) * (1.0 - fx) + at(x1, y1, k) * fx;
        a * (1.0 - fy) + b * fy
    })
}

/// 動画を作る途中の状態。コマは一時ファイルの .mov に書き、最後に avconvert で MP4 にする
pub struct Movie<W: Write> {
    mov: MovWriter<W>,
    thr: Vec<usize>,
    next: usize,
    last: Vec<u8>,
    scr: Screen,
}

impl<W: Write> Movie<W> {
    /// cur0 は図形を置く前の絵（コマ 0）
    pub fn start(out: W, cur0: &[f64], scr: Screen, n: usize) -> std::io::Result<Self> {
        let f0 = scr.render(cur0);
        let mut mov = MovWriter::new(out, scr.fw, scr.fh, FRAMES + 1 + HOLD)?;
        mov.push(&f0)?;
        Ok(Movie { mov, thr: thresholds(n, FRAMES, POW), next: 1, last: f0, scr })
    }

    /// 探索の番号 n まで済んだ（cur はラウンドの終わりの絵）。届いたコマをすべて書く（同じ絵をくり返す）
    pub fn step(&mut self, n: usize, cur: &[f64]) -> std::io::Result<()> {
        if self.next <= FRAMES && n >= self.thr[self.next] {
            self.last = self.scr.render(cur);
            while self.next <= FRAMES && n >= self.thr[self.next] {
                self.mov.push(&self.last)?;
                self.next += 1;
            }
        }
        Ok(())
    }

    /// 残りのコマ（届かなかったもの）と、完成の絵を止めるコマを書いて閉じる
    pub fn finish(mut self) -> std::io::Result<W> {
        while self.next <= FRAMES {
            self.mov.push(&self.last)?;
            self.next += 1;
        }
        for _ in 0..HOLD {
            self.mov.push(&self.last)?;
        }
        self.mov.finish()
    }
}

/// 一時ファイル。範囲を抜けたら（成功でも失敗でも）消す
pub struct TempFile(pub std::path::PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// 描く前に、変換の道具があるかを確かめる
pub fn check_tool() -> Result<(), String> {
    check_tool_at(AVCONVERT)
}

fn check_tool_at(path: &str) -> Result<(), String> {
    if std::path::Path::new(path).exists() {
        Ok(())
    } else {
        Err(format!("動画（--movie・--quiz）には macOS の {path} が要ります（見つかりません）"))
    }
}

/// 一時ファイルの .mov の場所（用途とプロセスの番号入り）
pub fn temp_path(kind: &str) -> TempFile {
    TempFile(std::env::temp_dir().join(format!("kasane-{kind}-{}.mov", std::process::id())))
}

/// .mov を avconvert で MP4 にする。成功は「終了コード 0・出力がある・空でない」
pub fn convert(mov: &std::path::Path, mp4: &str) -> Result<(), String> {
    if std::env::var_os("KASANE_RAW_MOV").is_some() {
        return std::fs::copy(mov, mp4).map(|_| ()).map_err(|e| e.to_string());
    }
    let out = std::process::Command::new(AVCONVERT)
        .arg("-s")
        .arg(mov)
        .args(["-p", "PresetHighestQuality", "-o", mp4, "--replace"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output()
        .map_err(|e| format!("avconvert を呼べません: {e}"))?;
    let ok = out.status.success() && std::fs::metadata(mp4).map(|m| m.len() > 0).unwrap_or(false);
    if ok {
        Ok(())
    } else {
        Err(format!("avconvert が失敗しました（終了コード {:?}）: {}", out.status.code(), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_start_slow() {
        let t = thresholds(45000, 300, 2.0);
        assert_eq!((t[0], t[1], t[150], t[300]), (0, 1, 11250, 45000));
        assert!(t.windows(2).all(|p| p[0] <= p[1]));
    }

    #[test]
    fn frames_are_even_and_rounded() {
        let cur: Vec<f64> = (0..3 * 3 * 3).map(|i| i as f64 * 10.4).collect();
        let (f, w, h) = frame(&cur, 3, 3);
        assert_eq!((w, h, f.len()), (8, 4, 96));
        assert_eq!(&f[0..3], &[0, 10, 21]);
        // 右端の列と下端の行は写し
        assert_eq!(&f[21..24], &f[6..9]);
        assert_eq!(&f[72..96], &f[48..72]);
        assert_eq!(frame(&vec![0.0; 800 * 450 * 3], 800, 450).1, 800);
    }

    #[test]
    fn movie_writes_every_frame() {
        // 8×2 の絵、図形 10 個・ラウンド 4 個ずつ。コマは 331 で、どれも 8×2×3 バイト
        let (w, h, n) = (8, 2, 10);
        let c0 = vec![0.0; w * h * 3];
        let mut m = Movie::start(Vec::new(), &c0, Screen::new(w, h, None), n).unwrap();
        for r in [4, 8, 10] {
            let cur = vec![r as f64; w * h * 3];
            for i in r - 3.min(r)..=r {
                m.step(i.max(1), &cur).unwrap();
            }
        }
        let out = m.finish().unwrap();
        let frame_bytes = w * h * 3;
        let total = FRAMES + 1 + HOLD;
        // ftyp（20）+ mdat の頭（8）+ コマ + moov
        let mdat = u32::from_be_bytes(out[20..24].try_into().unwrap()) as usize;
        assert_eq!(&out[24..28], b"mdat");
        assert_eq!(mdat, 8 + total * frame_bytes);
        assert_eq!(&out[28 + mdat - 8 + 4..28 + mdat - 8 + 8], b"moov");
        // コマ 0 は下地、最後は完成の絵（10）
        assert_eq!(&out[28..28 + frame_bytes], &vec![0u8; frame_bytes][..]);
        let last = 28 + (total - 1) * frame_bytes;
        assert_eq!(&out[last..last + frame_bytes], &vec![10u8; frame_bytes][..]);
    }

    #[test]
    fn screen_sizes() {
        let s = Screen::new(800, 450, Some((9, 16)));
        assert_eq!((s.fw, s.fh, s.ox, s.oy), (800, 1424, 0, 487));
        let s = Screen::new(600, 800, Some((9, 16)));
        assert_eq!((s.fw, s.fh), (600, 1068));
        let s = Screen::new(450, 800, Some((9, 16)));
        assert_eq!((s.fw, s.fh, s.ox), (456, 800, 3));
        let s = Screen::new(220, 123, Some((1, 1)));
        assert_eq!((s.fw, s.fh), (224, 224));
        assert_eq!(Screen::new(220, 123, None).fw, 224);
        // 真ん中に元の絵がそのまま入り、余白は元の絵より暗い
        let cur: Vec<f64> = (0..40 * 20 * 3).map(|i| (i % 200) as f64).collect();
        let s = Screen::new(40, 20, Some((1, 1)));
        let f = s.render(&cur);
        for y in 0..20 {
            for x in 0..40 {
                for k in 0..3 {
                    assert_eq!(f[((y + s.oy) * s.fw + x + s.ox) * 3 + k], cur[(y * 40 + x) * 3 + k].round() as u8);
                }
            }
        }
        assert!(f[0] < 120);
    }

    #[test]
    fn missing_tool_stops() {
        assert!(check_tool_at("/no/such/avconvert").is_err());
    }
}
