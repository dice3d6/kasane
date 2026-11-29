//! kasane：画像を、半透明の回転した楕円だけを重ねて近づけ、SVG に書き出す。
//! 層に分けて動かすために、描く範囲（多角形）と、埋めてから描く穴（多角形）を指定できる。

mod bmp;
mod fit;
mod mask;

use fit::{Params, Plan, Target};
use mask::Fill;
use std::f64::consts::PI;
use std::fmt::Write as _;

const USAGE: &str = "使い方: kasane 入力.bmp 出力.svg [オプション]

  -n, --shapes N     探索する図形の数（既定 45000。重なりで捨てた分だけ、置く数は少し減る）
  -e, --every N      N 枚ごとに途中の SVG も書く（出力_N.svg）
  -s, --size N       評価と書き出しの大きさ（長い辺の画素。既定は入力の長い辺と 800 の小さいほう）
  -a, --alpha A      図形の不透明度（既定 0.5）
      --seed N       乱数の種（既定 0。同じ版・同じ環境なら -j によらず同じ結果）
  -k, --searches K   1 枚あたりの探索の数（既定 4。多いほど良く、遅い）
      --batch M      1 回に同時に探す数（既定 16。重ならないものだけ置く）
      --pow P        図形の大きさの移り方（大きいほど早く細かくなる。既定 12）
  -j, --threads N    スレッドの数（既定 CPU の数。結果は変わらず、速さだけが変わる）
      --region FILE  描く範囲の多角形（外は描かず、SVG でも切り抜く）
      --holes FILE   穴の多角形（まわりの色で埋めてから描く。手前の層に隠れる所）
      --fill h|v     穴の埋め方（h：左右から混ぜる・既定 ／ v：下から写す）
      --grow N       穴を広げる幅（評価の画素。既定 3。評価の大きさが変わると効きも変わる）

多角形のファイルは 1 行に 1 つ、元の画像の座標で x y x y …
入力は 24 / 32 bit の非圧縮 BMP（例: sips -s format bmp in.jpg --out in.bmp）";

struct Opt {
    input: String,
    output: String,
    shapes: usize,
    every: Option<usize>,
    size: Option<f64>,
    batch: usize,
    pow: f64,
    alpha: f64,
    seed: u64,
    searches: usize,
    threads: usize,
    region: Option<String>,
    holes: Option<String>,
    fill: Fill,
    grow: i64,
}

fn num<T: std::str::FromStr>(k: &str, v: Option<String>) -> Result<T, String> {
    let v = v.ok_or(format!("{k} に値がありません"))?;
    v.parse().map_err(|_| format!("{k} の値が読めません: {v}"))
}

fn parse() -> Result<Opt, String> {
    let mut pos = Vec::new();
    let mut o = Opt {
        input: String::new(),
        output: String::new(),
        shapes: 45000,
        every: None,
        size: None,
        batch: 16,
        pow: 12.0,
        alpha: 0.5,
        seed: 0,
        searches: 4,
        threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
        region: None,
        holes: None,
        fill: Fill::Horizontal,
        grow: 3,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => return Err(String::new()),
            "-n" | "--shapes" => o.shapes = num(&a, it.next())?,
            "-e" | "--every" => o.every = Some(num(&a, it.next())?),
            "-s" | "--size" => o.size = Some(num(&a, it.next())?),
            "--batch" => o.batch = num(&a, it.next())?,
            "--pow" => o.pow = num(&a, it.next())?,
            "-a" | "--alpha" => o.alpha = num(&a, it.next())?,
            "--seed" => o.seed = num(&a, it.next())?,
            "-k" | "--searches" => o.searches = num(&a, it.next())?,
            "-j" | "--threads" => o.threads = num::<usize>(&a, it.next())?.max(1),
            "--region" => o.region = Some(it.next().ok_or("--region に値がありません")?),
            "--holes" => o.holes = Some(it.next().ok_or("--holes に値がありません")?),
            "--fill" => {
                o.fill = match it.next().as_deref() {
                    Some("h") => Fill::Horizontal,
                    Some("v") => Fill::Vertical,
                    v => return Err(format!("--fill は h か v です: {v:?}")),
                }
            }
            "--grow" => o.grow = num(&a, it.next())?,
            s if s.starts_with('-') => return Err(format!("知らないオプション: {s}")),
            _ => pos.push(a),
        }
    }
    if pos.len() != 2 {
        return Err("入力と出力を指定してください".into());
    }
    if !(o.alpha > 0.0 && o.alpha <= 1.0) {
        return Err("--alpha は 0 より大きく 1 以下です".into());
    }
    if o.shapes == 0 {
        return Err("--shapes は 1 以上です".into());
    }
    if o.searches == 0 {
        return Err("--searches は 1 以上です".into());
    }
    if o.size.is_some_and(|s| !(s.is_finite() && s >= 1.0)) {
        return Err("--size は 1 以上の数です".into());
    }
    if o.batch == 0 {
        return Err("--batch は 1 以上です".into());
    }
    if !(o.pow.is_finite() && o.pow > 0.0) {
        return Err("--pow は 0 より大きい数です".into());
    }
    o.output = pos.pop().unwrap();
    o.input = pos.pop().unwrap();
    Ok(o)
}

fn main() {
    let o = match parse() {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}\n");
            }
            eprintln!("{USAGE}");
            std::process::exit(if e.is_empty() { 0 } else { 2 });
        }
    };
    if let Err(e) = run(&o) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run(o: &Opt) -> Result<(), String> {
    let src = bmp::read(&o.input)?;
    // 評価用に縮小（面積平均）
    let size = o.size.unwrap_or((src.w.max(src.h) as f64).min(800.0));
    let k = size / (src.w.max(src.h) as f64);
    let (w, h) = (((src.w as f64 * k) as usize).max(1), ((src.h as f64 * k) as usize).max(1));
    let span = |i: usize, lim: usize| {
        let a = ((i as f64 / k) as usize).min(lim - 1);
        (a, (((i + 1) as f64 / k) as usize).clamp(a + 1, lim))
    };
    let mut px = vec![0.0; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let (mut s, mut n) = ([0.0; 3], 0.0);
            let ((ya, yb), (xa, xb)) = (span(y, src.h), span(x, src.w));
            for yy in ya..yb {
                for xx in xa..xb {
                    let p = src.px[yy * src.w + xx];
                    for c in 0..3 {
                        s[c] += p[c];
                    }
                    n += 1.0;
                }
            }
            for c in 0..3 {
                px[(y * w + x) * 3 + c] = s[c] / n;
            }
        }
    }

    // 範囲と穴（多角形は元の画像の座標。評価の画素の中心で判定する）
    let region = o.region.as_deref().map(mask::read_polys).transpose()?.unwrap_or_default();
    let holes = o.holes.as_deref().map(mask::read_polys).transpose()?.unwrap_or_default();
    let at = |i: usize| (((i % w) as f64 + 0.5) / k, ((i / w) as f64 + 0.5) / k);
    let m: Vec<bool> = (0..w * h).map(|i| { let (x, y) = at(i); region.is_empty() || mask::inside(&region, x, y) }).collect();
    let hole0: Vec<bool> = (0..w * h).map(|i| { let (x, y) = at(i); !holes.is_empty() && mask::inside(&holes, x, y) }).collect();
    let hole = mask::dilate(&hole0, w, h, o.grow);

    // 下地の色は、範囲の中で穴を除いた平均
    let (mut avg, mut cnt) = ([0.0; 3], 0.0);
    for i in 0..w * h {
        if m[i] && !hole[i] {
            for c in 0..3 {
                avg[c] += px[i * 3 + c];
            }
            cnt += 1.0;
        }
    }
    if cnt == 0.0 {
        return Err("描く範囲に画素がありません（範囲と穴を確かめてください）".into());
    }
    avg = avg.map(|v| v / cnt);
    mask::fill_holes(&mut px, &hole, w, h, o.fill, avg);

    let clip: String = region
        .iter()
        .map(|p| format!(r#"<polygon points="{}"/>"#, p.iter().map(|(x, y)| format!("{:.1},{:.1}", x * k, y * k)).collect::<Vec<_>>().join(" ")))
        .collect();
    let t = Target { w, h, px, mask: m, params: Params { alpha: o.alpha, ..Params::default() } };
    let mut cur: Vec<f64> = (0..w * h * 3).map(|i| avg[i % 3]).collect();
    let mut shapes = String::new();
    let mut count = 0;
    let every = o.every.unwrap_or(o.shapes).max(1);
    let started = std::time::Instant::now();
    let plan = Plan { shapes: o.shapes, searches: o.searches, threads: o.threads, seed: o.seed, max_r0: size / 3.0, pow: o.pow, batch: o.batch };

    let st = t.run(&mut cur, &plan, |n, best, _| {
        if let Some(b) = best {
            let e = b.e;
            write!(
                shapes,
                r#"<ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" transform="rotate({:.1} {:.1} {:.1})" fill="{}"/>"#,
                e.x, e.y, e.rx, e.ry, e.a * 180.0 / PI, e.x, e.y, rgb(b.color)
            )
            .unwrap();
            count += 1;
        }
        if n % every == 0 || n == o.shapes {
            let name = if n == o.shapes { o.output.clone() } else { step_name(&o.output, n) };
            let (cdef, cuse) = if clip.is_empty() {
                (String::new(), String::new())
            } else {
                (format!(r#"<defs><clipPath id="c">{clip}</clipPath></defs>"#), r#" clip-path="url(#c)""#.to_string())
            };
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}">{cdef}<g{cuse}><rect width="{w}" height="{h}" fill="{}"/><g fill-opacity="{}">{shapes}</g></g></svg>"#,
                rgb(avg),
                o.alpha
            );
            std::fs::write(&name, svg).map_err(|e| format!("{name}: {e}"))?;
            println!("{n}/{} 枚目 図形 {count} → {name}（{:.1} 秒）", o.shapes, started.elapsed().as_secs_f64());
        }
        Ok(())
    })?;
    let r = t.rmse(&cur);
    println!(
        "図形 {}（重なりで捨てた {}）。評価の中の RMSE {:.3} / PSNR {:.2}（描いた結果は scripts/quality.sh で測る）",
        st.placed,
        st.discarded,
        r,
        20.0 * (255.0 / r.max(1e-9)).log10()
    );
    Ok(())
}

/// 色を四捨五入して rgb(…) にする
fn rgb(c: [f64; 3]) -> String {
    let q = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    format!("rgb({},{},{})", q(c[0]), q(c[1]), q(c[2]))
}

/// 途中の SVG の名前。ファイル名の拡張子の前に _N を入れる（拡張子がなければ末尾に付ける）
fn step_name(output: &str, n: usize) -> String {
    let p = std::path::Path::new(output);
    match (p.file_stem(), p.extension()) {
        (Some(stem), Some(ext)) => p.with_file_name(format!("{}_{n}.{}", stem.to_string_lossy(), ext.to_string_lossy())).to_string_lossy().into_owned(),
        _ => format!("{output}_{n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_names() {
        assert_eq!(step_name("out.svg", 5), "out_5.svg");
        assert_eq!(step_name("a.svg.d/x.svg", 5), "a.svg.d/x_5.svg");
        assert_eq!(step_name("out", 5), "out_5");
    }

    #[test]
    fn rgb_rounds() {
        assert_eq!(rgb([0.4, 0.5, 254.6]), "rgb(0,1,255)");
    }
}
