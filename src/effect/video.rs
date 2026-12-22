//! 動画の層（GDR-ANIM-036）: 野火の層（入力と `--effect-under`）に動画を使う。動画は前から順に読み（GDR-IO-022）、
//! 向きを直して切り抜き、層の大きさ（iw×ih）の 8 ビットの RGB にする。書き出すコマの時刻から使うコマを決める（時刻だけで決め、
//! 組の大きさ・スレッドの数で変わらない）。書き出しの組ごとに `Feed::prepare` で前もって読み、描くときは読んだコマを使う。
//! 値は表から読む `--effect-video-*`（部品クイズの形）。

use crate::opts::{Set, Spec, Ty};
use crate::platform::{VideoInfo, VideoReader};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// オプションの頭の名前
pub const PREFIX: &str = "--effect-video-";

/// オプションの表（GDR-ANIM-036 の決定の表と同じ）
pub const SPECS: &[Spec] = &[
    Spec { name: "start", ty: Ty::Nums(0.0, 3600.0, "0"), help: "層ごとの、動画のどの秒から使うか（層 0 が入力・層 k が k 番目の --effect-under）" },
    Spec { name: "from", ty: Ty::Words(&["start", "reveal"], "reveal"), help: "層ごとに、書き出しの頭から流すか（start）、層が見え始めてから流すか（reveal）" },
    Spec { name: "end", ty: Ty::Words(&["loop", "stop=hold"], "loop"), help: "層ごとに、動画が足りないとき繰り返すか（loop）、最後のコマで止めるか（stop。hold も同じ）" },
    Spec { name: "audio", ty: Ty::Text("none"), help: "入れる音（none・follow（燃え継ぐのに合わせて層から層へ移す）・層の番号 0〜8）" },
    Spec { name: "volume", ty: Ty::Nums(0.0, 2.0, "1"), help: "層ごとの音の大きさ" },
    Spec { name: "audio-fade-in", ty: Ty::Num(0.0, 10.0, 0.5), help: "音の頭のフェード（秒）" },
    Spec { name: "audio-fade-out", ty: Ty::Num(0.0, 10.0, 1.5), help: "音の終わりのフェード（秒）" },
    Spec { name: "audio-curve", ty: Ty::Choice(&["sine", "linear"], "sine"), help: "音の入れ替えとフェードの曲線" },
    Spec { name: "audio-xfade", ty: Ty::Num(0.0, 5.0, 0.5), help: "loop の継ぎ目の音の重ね（秒）" },
];

/// 既定の値の表
pub fn defaults() -> Set {
    Set::new(PREFIX, SPECS)
}

/// 動画のファイルか（拡張子で見分ける。読み込みの前に。GDR-ANIM-036）
pub fn is_video(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    [".mp4", ".mov", ".m4v"].iter().any(|e| l.ends_with(e))
}

/// 層 k の値（足りない層は最後の値）
fn pick<T: Clone>(v: &[T], k: usize) -> T {
    v[k.min(v.len() - 1)].clone()
}

/// 層 k の時刻の決め方
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// 動画のどの秒から使うか
    pub start: f64,
    /// 流し始める書き出しの時刻（`from start` は 0・`reveal` は層が見え始める時刻）
    pub begin: f64,
    /// 繰り返すか
    pub looped: bool,
}

impl Timing {
    pub fn of(s: &Set, k: usize, reveal_at: f64) -> Timing {
        let reveal = pick(&s.words("from"), k) == "reveal";
        Timing { start: pick(&s.nums("start"), k), begin: if reveal { reveal_at } else { 0.0 }, looped: pick(&s.words("end"), k) == "loop" }
    }

    /// 書き出しの時刻 t で使う、動画の時刻（秒。動画の頭から）。dur は動画の長さ
    pub fn clip_time(&self, t: f64, dur: f64) -> f64 {
        let local = (t - self.begin).max(0.0);
        let v = self.start + local;
        if v < dur {
            v
        } else if self.looped {
            self.start + local % (dur - self.start)
        } else {
            dur
        }
    }
}

/// 動画のコマの形: 読む大きさ（向きを直す前）・向き・切り抜き
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    /// 読む大きさ（向きを直す前の向き）
    pub rw: usize,
    pub rh: usize,
    /// 向き（0・90・180・270）
    pub rot: i32,
    /// 層の大きさ
    pub w: usize,
    pub h: usize,
}

impl Geom {
    /// 向きを直した絵が w×h を覆う大きさで読み、真ん中を切り抜く
    pub fn new(info: &VideoInfo, w: usize, h: usize) -> Geom {
        let rot = if [0, 90, 180, 270].contains(&info.rot) { info.rot } else { 0 };
        let (dw, dh) = if rot % 180 == 90 { (info.h as f64, info.w as f64) } else { (info.w as f64, info.h as f64) };
        let s = (w as f64 / dw).max(h as f64 / dh);
        let (rw, rh) = (((info.w as f64 * s).ceil() as usize).max(1), ((info.h as f64 * s).ceil() as usize).max(1));
        Geom { rw, rh, rot, w, h }
    }

    /// 読んだコマ（rw×rh の RGB）を、向きを直して w×h に切り抜く
    pub fn fit(&self, src: &[u8]) -> Vec<u8> {
        let (rw, rh) = (self.rw, self.rh);
        let (dw, dh) = if self.rot % 180 == 90 { (rh, rw) } else { (rw, rh) };
        let (x0, y0) = ((dw.saturating_sub(self.w)) / 2, (dh.saturating_sub(self.h)) / 2);
        let mut out = Vec::with_capacity(self.w * self.h * 3);
        for y in 0..self.h {
            for x in 0..self.w {
                // 向きを直した絵の (dx, dy) → 読んだコマの (sx, sy)（時計回りに rot 度回す）
                let (dx, dy) = ((x + x0).min(dw - 1), (y + y0).min(dh - 1));
                let (sx, sy) = match self.rot {
                    90 => (dy, rh - 1 - dx),
                    180 => (rw - 1 - dx, rh - 1 - dy),
                    270 => (rw - 1 - dy, dx),
                    _ => (dx, dy),
                };
                let o = (sy * rw + sx) * 3;
                out.extend_from_slice(&src[o..o + 3]);
            }
        }
        out
    }
}

/// コマの出どころ（テストでは偽の読み手に差し替える）
pub trait Source: Send {
    /// start 秒から開き直す
    fn open(&mut self, start: f64) -> Result<(), String>;
    /// 次のコマ（時刻と rw×rh の RGB）。終わりは None
    fn next(&mut self) -> Result<Option<(f64, Vec<u8>)>, String>;
}

/// OS の読み手
pub struct OsSource {
    path: String,
    rw: usize,
    rh: usize,
    r: Option<VideoReader>,
}

impl OsSource {
    pub fn new(path: &str, g: &Geom) -> OsSource {
        OsSource { path: path.to_string(), rw: g.rw, rh: g.rh, r: None }
    }
}

impl Source for OsSource {
    fn open(&mut self, start: f64) -> Result<(), String> {
        self.r = None;
        self.r = Some(VideoReader::open(&self.path, start, self.rw, self.rh)?);
        Ok(())
    }
    fn next(&mut self) -> Result<Option<(f64, Vec<u8>)>, String> {
        let Some(r) = self.r.as_mut() else { return Ok(None) };
        let mut b = vec![0u8; self.rw * self.rh * 3];
        Ok(r.next(&mut b)?.map(|t| (t, b)))
    }
}

/// 動画の層の読み手の状態: 今のコマと、その次のコマ（先読み）
pub struct Clip {
    src: Box<dyn Source>,
    geom: Geom,
    dur: f64,
    timing: Timing,
    cur: Option<(f64, Arc<Vec<u8>>)>,
    ahead: Option<(f64, Vec<u8>)>,
    ended: bool,
}

/// 時刻の小さなずれ（コマの時刻の丸め）
const EPS: f64 = 1e-6;

impl Clip {
    pub fn new(src: Box<dyn Source>, geom: Geom, dur: f64, timing: Timing) -> Clip {
        Clip { src, geom, dur, timing, cur: None, ahead: None, ended: false }
    }

    /// 書き出しの時刻 t のコマと、そのコマの動画の時刻
    pub fn at(&mut self, t: f64) -> Result<(f64, Arc<Vec<u8>>), String> {
        self.frame_at(self.timing.clip_time(t, self.dur))
    }

    /// 動画の時刻 v のコマ（v 以前の最後のコマ。なければ最初に来たコマ）と、そのコマの時刻
    pub fn frame_at(&mut self, v: f64) -> Result<(f64, Arc<Vec<u8>>), String> {
        // 読んだ最後のコマだけを層の大きさに直す（読み飛ばすコマは直さない）
        let mut raw = None;
        // 開き直す所は時刻だけで決める: 最初・戻るとき（loop の折り返し）
        if self.cur.as_ref().is_none_or(|c| v + EPS < c.0) {
            self.src.open((v - 1.0).max(0.0))?;
            self.cur = None;
            self.ahead = None;
            self.ended = false;
            self.pull()?;
            raw = self.ahead.take();
            if raw.is_some() {
                self.pull()?;
            }
        }
        while let Some((t, _)) = &self.ahead {
            if *t > v + EPS {
                break;
            }
            raw = self.ahead.take();
            self.pull()?;
        }
        if let Some((t, b)) = raw {
            self.cur = Some((t, Arc::new(self.geom.fit(&b))));
        }
        self.cur.clone().ok_or_else(|| "動画にコマがありません".to_string())
    }

    fn pull(&mut self) -> Result<(), String> {
        if !self.ended {
            self.ahead = self.src.next()?;
            self.ended = self.ahead.is_none();
        }
        Ok(())
    }
}

/// 前もって読んだコマ: (層, コマの番号) → 層の大きさの 8 ビットの RGB
type Frames = HashMap<(usize, u64), Arc<Vec<u8>>>;

/// 層: 画像か動画
pub enum Layer {
    /// 画像（絵は段が持つ）
    Still,
    Video {
        clip: Mutex<Clip>,
        /// 読む時刻の範囲（見える間。書き出しの時刻）
        need: (f64, f64),
    },
}

/// 野火の層の置き場（段・透明の黒と白の 2 本で共有する）。組の時刻のコマを前もって読んで持つ
pub struct Feed {
    pub layers: Vec<Layer>,
    /// (層, コマの番号) → 層の大きさの 8 ビットの RGB
    cache: Mutex<Frames>,
}

/// 書き出しの時刻のコマの番号（30 コマ毎秒）
fn frame_no(t: f64) -> u64 {
    (t * super::FPS).round().max(0.0) as u64
}

impl Feed {
    pub fn new(layers: Vec<Layer>) -> Feed {
        Feed { layers, cache: Mutex::new(HashMap::new()) }
    }

    /// 動画の層を作る。path の動画を w×h の層にし、書き出しの時刻 need の間だけ読む
    pub fn video(path: &str, info: &VideoInfo, w: usize, h: usize, timing: Timing, need: (f64, f64)) -> Layer {
        let geom = Geom::new(info, w, h);
        Feed::video_from(Box::new(OsSource::new(path, &geom)), geom, info.dur, timing, need)
    }

    pub fn video_from(src: Box<dyn Source>, geom: Geom, dur: f64, timing: Timing, need: (f64, f64)) -> Layer {
        Layer::Video { clip: Mutex::new(Clip::new(src, geom, dur, timing)), need }
    }

    /// 組の時刻 ts（昇順）のコマを前もって読む（1 本のスレッドで。描いている組と並んで次の組を読むので、
    /// その前の組より古いコマだけ捨てる）。読むのは錠の外で、出来たコマだけを錠の中で置く
    pub fn prepare(&self, ts: &[f64]) -> Result<(), String> {
        let Some(&t0) = ts.first() else { return Ok(()) };
        let low = frame_no(t0).saturating_sub(ts.len() as u64);
        self.cache.lock().unwrap().retain(|(_, f), _| *f >= low);
        for (k, l) in self.layers.iter().enumerate() {
            let Layer::Video { clip, need } = l else { continue };
            let mut c = clip.lock().unwrap();
            for &t in ts {
                if t + EPS < need.0 || t >= need.1 || self.cache.lock().unwrap().contains_key(&(k, frame_no(t))) {
                    continue;
                }
                let fr = c.at(t)?.1;
                self.cache.lock().unwrap().insert((k, frame_no(t)), fr);
            }
        }
        Ok(())
    }

    /// 層 k の時刻 t の絵（動画は前もって読んだコマを f64 に。画像・読んでいない時刻は None）
    pub fn video_at(&self, k: usize, t: f64) -> Option<Vec<f64>> {
        if !matches!(self.layers.get(k), Some(Layer::Video { .. })) {
            return None;
        }
        let cache = self.cache.lock().unwrap();
        cache.get(&(k, frame_no(t))).map(|b| b.iter().map(|&v| v as f64).collect())
    }

    /// 動画の層があるか
    pub fn has_video(&self) -> bool {
        self.layers.iter().any(|l| matches!(l, Layer::Video { .. }))
    }
}

/// 音の重さ（`--effect-video-audio follow`。GDR-ANIM-036）: 層 j の書き出しの時刻 t での重さ。
/// plan は段ごとの (火の時刻・燃え広がる時間)（段 s は層 s が燃えて層 s + 1 が現れる）。
/// 重さ = c(層 j を出す段の進み。層 0 は 1) × c(1 − 層 j を燃やす段の進み。最後の層は 1)（sine なら入れ替えの 2 乗の和が 1）
pub fn follow_weight(j: usize, t: f64, plan: &[(f64, f64)], sine: bool) -> f64 {
    let x = |s: usize| {
        let (st, sp) = plan[s];
        ((t - st) / sp.max(1e-6)).clamp(0.0, 1.0)
    };
    let c = |u: f64| crate::audio::rise(u, sine);
    let appear = if j == 0 { 1.0 } else { c(x(j - 1)) };
    let stay = if j < plan.len() { c(1.0 - x(j)) } else { 1.0 };
    appear * stay
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 偽の読み手: fps コマ毎秒・長さ dur。コマの色は 時刻 × 10（0〜255 で折り返す）。開き直した回数を数える
    struct Fake {
        fps: f64,
        dur: f64,
        at: f64,
        opens: Arc<Mutex<Vec<f64>>>,
    }

    impl Source for Fake {
        fn open(&mut self, start: f64) -> Result<(), String> {
            self.opens.lock().unwrap().push(start);
            self.at = (start * self.fps).floor();
            Ok(())
        }
        fn next(&mut self) -> Result<Option<(f64, Vec<u8>)>, String> {
            let t = self.at / self.fps;
            if t >= self.dur - 1e-9 {
                return Ok(None);
            }
            self.at += 1.0;
            Ok(Some((t, vec![((t * 10.0).round() as u64 % 256) as u8; 2 * 2 * 3])))
        }
    }

    fn layer(fps: f64, dur: f64, timing: Timing, need: (f64, f64)) -> (Layer, Arc<Mutex<Vec<f64>>>) {
        let opens = Arc::new(Mutex::new(Vec::new()));
        let g = Geom { rw: 2, rh: 2, rot: 0, w: 2, h: 2 };
        (Feed::video_from(Box::new(Fake { fps, dur, at: 0.0, opens: opens.clone() }), g, dur, timing, need), opens)
    }

    fn run(feed: &Feed, n: usize, chunk: usize) -> Vec<Option<u8>> {
        let mut out = Vec::new();
        let mut f = 0;
        while f < n {
            let ts: Vec<f64> = (f..(f + chunk).min(n)).map(|k| k as f64 / 30.0).collect();
            feed.prepare(&ts).unwrap();
            out.extend(ts.iter().map(|&t| feed.video_at(0, t).map(|v| v[0] as u8)));
            f += ts.len();
        }
        out
    }

    #[test]
    fn timing() {
        // start・reveal・loop・hold
        let t = Timing { start: 2.0, begin: 5.0, looped: true };
        assert!((t.clip_time(0.0, 10.0) - 2.0).abs() < 1e-9 && (t.clip_time(7.0, 10.0) - 4.0).abs() < 1e-9);
        assert!((t.clip_time(5.0 + 9.0, 10.0) - 3.0).abs() < 1e-9);
        let h = Timing { looped: false, ..t };
        assert_eq!(h.clip_time(5.0 + 9.0, 10.0), 10.0);
    }

    #[test]
    fn frames_by_time_only() {
        // 24 コマ毎秒・4 秒の動画を 30 コマ毎秒で 10 秒（繰り返す）。組の大きさを変えても同じコマ・戻るときだけ開き直す
        let tm = Timing { start: 0.0, begin: 0.0, looped: true };
        let mk = || layer(24.0, 4.0, tm, (0.0, 100.0));
        let (a, oa) = mk();
        let (b, _) = mk();
        let (fa, fb) = (Feed::new(vec![a]), Feed::new(vec![b]));
        let (ra, rb) = (run(&fa, 300, 4), run(&fb, 300, 37));
        assert_eq!(ra, rb);
        // t のコマは 動画の時刻 (t mod 4) 以前の最後のコマ
        for (k, v) in ra.iter().enumerate() {
            let vt = (k as f64 / 30.0) % 4.0;
            let ft = (vt * 24.0 + 1e-6).floor() / 24.0;
            assert_eq!(v.unwrap(), ((ft * 10.0).round() as u64 % 256) as u8, "frame {k}");
        }
        assert_eq!(oa.lock().unwrap().len(), 3);
        // hold: 尽きたら最後のコマ
        let (c, _) = layer(30.0, 2.0, Timing { looped: false, ..tm }, (0.0, 100.0));
        let rc = run(&Feed::new(vec![c]), 120, 8);
        assert_eq!(rc[119], rc[70]);
    }

    #[test]
    fn need_range() {
        // 見える間だけ読む
        let (a, _) = layer(30.0, 10.0, Timing { start: 0.0, begin: 1.0, looped: true }, (1.0, 2.0));
        let r = run(&Feed::new(vec![a]), 90, 10);
        assert!(r[..30].iter().all(|v| v.is_none()) && r[30..60].iter().all(|v| v.is_some()) && r[60..].iter().all(|v| v.is_none()));
        // reveal: 見え始めの時刻に動画の start のコマ
        assert_eq!(r[30], Some(0));
    }

    #[test]
    fn follow() {
        // 段 0 が 2〜6 秒に燃え広がる 1 段: 層 0 は 1 → 0、層 1 は 0 → 1。sine は入れ替えの和の重さ（2 乗の和）が 1
        let plan = [(2.0, 4.0)];
        assert!(follow_weight(0, 1.0, &plan, true) == 1.0 && follow_weight(1, 1.0, &plan, true) == 0.0);
        assert!(follow_weight(0, 7.0, &plan, true) == 0.0 && follow_weight(1, 7.0, &plan, true) == 1.0);
        let (a, b) = (follow_weight(0, 4.0, &plan, true), follow_weight(1, 4.0, &plan, true));
        assert!((a * a + b * b - 1.0).abs() < 1e-9);
        assert!((follow_weight(1, 4.0, &plan, false) - 0.5).abs() < 1e-9);
        // 2 段で重ねたとき: 層 1 は現れながら燃える
        let plan = [(1.0, 4.0), (3.0, 4.0)];
        let w = follow_weight(1, 4.0, &plan, false);
        assert!((w - 0.75 * 0.75).abs() < 1e-9);
    }

    #[test]
    fn geom_rotate_crop() {
        // 縦の動画（向き 90 度・読んだのは横長）を縦長の層に
        let info = VideoInfo { w: 4, h: 2, dur: 1.0, rot: 90, fps: 30.0, audio: false };
        let g = Geom::new(&info, 2, 4);
        assert_eq!((g.rw, g.rh), (4, 2));
        // 読んだコマの (x, y) に x + 10y を入れる
        let src: Vec<u8> = (0..2).flat_map(|y| (0..4).flat_map(move |x| [(x + 10 * y) as u8; 3])).collect();
        let out = g.fit(&src);
        // 時計回りに 90 度: 左上は読んだコマの左下 (0, 1)
        assert_eq!(out[0], 10);
        assert_eq!(out[(3 * 2 + 1) * 3], 3);
        assert!(is_video("A.MOV") && !is_video("a.png"));
    }
}
