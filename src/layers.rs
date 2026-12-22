//! 層の設定ファイル（GDR-LAYER-001）と、層を重ねて動かして見るプレビューの HTML。
//! 設定は 1 行に 1 層、`名前 キー=値 …`。上の行が奥、下の行が手前。

use crate::geom::Kinds;
use crate::mask::Fill;

/// 層 1 つの設定
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// 名前（`--layers` がないときは空）
    pub name: String,
    /// 探索する図形の数
    pub n: usize,
    pub region: Option<String>,
    pub holes: Option<String>,
    /// この層だけの目標の絵（隠れていた所を描き足した絵など。入力の絵と同じ大きさ。GDR-LAYER-006）
    pub input: Option<String>,
    pub fill: Fill,
    /// 穴を広げる幅（元の絵の画素）
    pub grow: f64,
    /// 視差の強さ（0〜1）
    pub depth: f64,
    /// 図形の種類（GDR-FIT-006）
    pub kinds: Kinds,
    /// パレット（GDR-FIT-007）: 絵から選ぶ色の数か、指定の色
    pub colors: Option<usize>,
    pub palette: Option<Vec<[f64; 3]>>,
    /// 動き（GDR-ANIM-001）と、うなずきの角度（度。符号で向き。正は時計回り）
    pub mv: crate::anim::Move,
    pub angle: f64,
    /// 層の動画の値（`paint`・`effect`・`effect-*`。GDR-ANIM-058）
    pub film: Film,
    /// 設定の行（`<metadata>` に書く）
    pub line: String,
}

impl Layer {
    /// 書いてあるのに効かないキー（`holes=` のない `fill=`・`grow=`。GDR-CLI-010）
    pub fn unused(&self) -> Vec<&'static str> {
        let has = |k: &str| self.line.split_whitespace().skip(1).any(|kv| kv.split_once('=').is_some_and(|x| x.0 == k));
        ["fill", "grow"].into_iter().filter(|k| self.holes.is_none() && has(k)).collect()
    }
}

/// 層の動画（`--layers` と `--movie`）での、この層の値（GDR-ANIM-058）。`--movie` がなくても読んで検査し、使わない
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Film {
    /// この層を描く長さ（秒。既定は `--movie-paint`）
    pub paint: Option<f64>,
    /// 演出の種類（`effect=`）
    pub effect: Option<String>,
    pub sway: Vec<crate::effect::SwayGroup>,
    pub motion: Vec<crate::effect::MotionGroup>,
    pub color: Option<Vec<[f64; 3]>>,
    /// 選ぶ範囲のファイル（層の設定からの相対を直したもの）
    pub region: Option<String>,
    pub amount: Option<f64>,
    pub wind: Option<f64>,
    /// 元の絵の座標
    pub at: Option<(f64, f64)>,
    /// 演出の始まり（`done`・`end`。既定は `--movie-effect-start`）
    pub start: Option<String>,
    /// 強さを上げる長さ（秒。既定は `--movie-effect-fade`）
    pub fade: Option<f64>,
}

/// 層の演出に使える種類か（GDR-ANIM-058）: sway・motion と、散る・降る・光る族
pub fn film_effect_ok(name: &str) -> bool {
    use crate::effect::Family;
    crate::effect::info(name).is_some_and(|i| matches!(i.family, Family::Scatter | Family::Fall | Family::Light) || matches!(name, "sway" | "motion")) && !crate::effect::HIDDEN.contains(&name)
}

/// 層の演出の値が種類に合うか（GDR-ANIM-058）: 演出のない層の effect-*・種類の使わない値は誤り
fn check_film(f: &Film) -> Result<(), String> {
    let Some(name) = f.effect.as_deref() else {
        let given = Film { paint: None, ..f.clone() } != Film::default();
        return if given { Err("effect-* は effect= と一緒に書きます".into()) } else { Ok(()) };
    };
    let inf = crate::effect::info(name).expect("film_effect_ok で確かめた");
    if !f.sway.is_empty() && name != "sway" {
        return Err(format!("effect-sway は effect=sway と一緒に書きます（今は {name}）"));
    }
    if !f.motion.is_empty() && name != "motion" {
        return Err(format!("effect-motion は effect=motion と一緒に書きます（今は {name}）"));
    }
    if f.color.is_some() && !inf.color {
        return Err(format!("{name} は effect-color を使いません"));
    }
    if f.region.is_some() && !inf.region {
        return Err(format!("{name} は effect-region を使いません"));
    }
    if f.wind.is_some() && inf.wind.is_none() {
        return Err(format!("{name} は effect-wind を使いません"));
    }
    if f.amount.is_some() && !inf.amount {
        return Err(format!("{name} は effect-amount を使いません"));
    }
    if f.at.is_some() && !crate::effect::uses_at(name) {
        return Err(format!("{name} は effect-at を使いません"));
    }
    if name == "sway" && f.sway.is_empty() && f.color.is_none() {
        return Err("effect=sway は effect-sway=組 か effect-color=色 で、そよがせる色を書きます".into());
    }
    if name == "motion" && f.motion.is_empty() && f.color.is_none() {
        return Err("effect=motion は effect-motion=組 か effect-color=色 で、動かす色を書きます".into());
    }
    if (!f.sway.is_empty() || !f.motion.is_empty()) && f.color.is_some() {
        return Err(format!("effect-color と effect-{name} は一緒に書けません（組に色を書きます）"));
    }
    Ok(())
}

/// 層の演出の種類の一覧（誤りの文に出す）
fn film_effect_names() -> String {
    crate::effect::INFOS.iter().map(|i| i.name).filter(|n| film_effect_ok(n)).collect::<Vec<_>>().join("・")
}

/// 層の名前の規則: 英字で始まる英数字・`_`・`-`
fn valid_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic()) && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

/// 設定ファイルの中身を読む。ファイルの場所は base（設定ファイルのあるディレクトリ）からの相対
pub fn parse(text: &str, base: &std::path::Path, default_n: usize, default_grow: f64) -> Result<Vec<Layer>, String> {
    let mut out: Vec<Layer> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let at = |m: String| format!("{}行目: {m}", i + 1);
        let mut it = l.split_whitespace();
        let name = it.next().unwrap().to_string();
        if !valid_name(&name) {
            return Err(at(format!("層の名前は英字で始まる英数字・_・- です: {name}")));
        }
        if out.iter().any(|o| o.name == name) {
            return Err(at(format!("層の名前が重なっています: {name}")));
        }
        let mut ly = Layer { name, n: default_n, region: None, holes: None, input: None, fill: Fill::Horizontal, grow: default_grow, depth: 0.0, kinds: Kinds::default(), colors: None, palette: None, mv: Default::default(), angle: 6.0, film: Film::default(), line: l.to_string() };
        let path = |v: &str| base.join(v).to_string_lossy().into_owned();
        for kv in it {
            let (k, v) = kv.split_once('=').ok_or_else(|| at(format!("キー=値 の形ではありません: {kv}")))?;
            let bad = || at(format!("値が読めません: {kv}"));
            match k {
                "n" => ly.n = v.parse().ok().filter(|&n| n >= 1).ok_or_else(bad)?,
                "region" => ly.region = Some(path(v)),
                "holes" => ly.holes = Some(path(v)),
                "input" if v.is_empty() => return Err(bad()),
                "input" => ly.input = Some(path(v)),
                "fill" => ly.fill = Fill::parse(v).ok_or_else(bad)?,
                "grow" => ly.grow = v.parse().ok().filter(|g: &f64| g.is_finite() && *g >= 0.0).ok_or_else(bad)?,
                "shape" => ly.kinds = Kinds::parse(v).map_err(at)?,
                "colors" => ly.colors = Some(v.parse().ok().filter(|n| (crate::palette::COUNT.0..=crate::palette::COUNT.1).contains(n)).ok_or_else(bad)?),
                "palette" => ly.palette = Some(crate::palette::parse(v).map_err(at)?),
                "depth" => ly.depth = v.parse().ok().filter(|d: &f64| (0.0..=1.0).contains(d)).ok_or_else(bad)?,
                "move" => ly.mv = crate::anim::Move::parse(v).ok_or_else(bad)?,
                "angle" => ly.angle = v.parse().ok().filter(|a: &f64| *a != 0.0 && a.abs() <= 30.0).ok_or_else(bad)?,
                // 層の動画（GDR-ANIM-058）
                "paint" => ly.film.paint = Some(v.parse().ok().filter(|p: &f64| (1.0..=120.0).contains(p)).ok_or_else(|| at(format!("paint は 1〜120（秒）です: {kv}")))?),
                "effect" if film_effect_ok(v) => ly.film.effect = Some(v.to_string()),
                "effect" => return Err(at(format!("層の演出（effect）は {} です: {v}", film_effect_names()))),
                "effect-sway" => {
                    let mut g = crate::effect::sway_group(v).map_err(at)?;
                    g.region = g.region.iter().map(|r| path(r)).collect();
                    ly.film.sway.push(g);
                }
                "effect-motion" => {
                    let mut g = crate::effect::motion_group(v).map_err(at)?;
                    g.region = g.region.iter().map(|r| path(r)).collect();
                    ly.film.motion.push(g);
                }
                "effect-color" => ly.film.color = Some(crate::effect::parse_colors(v, "effect-color ").map_err(at)?),
                "effect-region" if v.is_empty() => return Err(bad()),
                "effect-region" => ly.film.region = Some(path(v)),
                "effect-amount" => ly.film.amount = Some(v.parse().ok().filter(|a: &f64| (crate::effect::AMOUNT.0..=crate::effect::AMOUNT.1).contains(a)).ok_or_else(|| at(format!("effect-amount は {}〜{} です: {kv}", crate::effect::AMOUNT.0, crate::effect::AMOUNT.1)))?),
                "effect-wind" => ly.film.wind = Some(v.parse().ok().filter(|a: &f64| a.is_finite()).ok_or_else(bad)?),
                "effect-at" => {
                    let (x, y) = v.split_once(',').ok_or_else(bad)?;
                    let xy = (x.trim().parse::<f64>().map_err(|_| bad())?, y.trim().parse::<f64>().map_err(|_| bad())?);
                    if !(xy.0.is_finite() && xy.1.is_finite()) {
                        return Err(bad());
                    }
                    ly.film.at = Some(xy);
                }
                "effect-start" if matches!(v, "done" | "end") => ly.film.start = Some(v.to_string()),
                "effect-start" => return Err(at(format!("effect-start は done・end です: {v}"))),
                "effect-fade" => ly.film.fade = Some(v.parse().ok().filter(|f: &f64| (0.0..=30.0).contains(f)).ok_or_else(|| at(format!("effect-fade は 0〜30（秒）です: {kv}")))?),
                _ if k.starts_with("effect-") => return Err(at(format!("層の演出のキーは effect・effect-sway・effect-motion・effect-color・effect-region・effect-amount・effect-wind・effect-at・effect-start・effect-fade です: {k}"))),
                _ => return Err(at(format!("知らないキーです: {k}（n・region・holes・input・fill・grow・depth・shape・colors・palette・move・angle・paint・effect・effect-*）"))),
            }
        }
        check_film(&ly.film).map_err(at)?;
        out.push(ly);
    }
    if let Some(ly) = out.iter().find(|l| l.colors.is_some() && l.palette.is_some()) {
        return Err(format!("層 {}: colors と palette は一緒に使えません", ly.name));
    }
    if out.is_empty() {
        return Err("層が 1 つもありません".into());
    }
    Ok(out)
}

/// 層ごとの SVG を重ね、マウス（タッチ）の位置で層を depth に比例してずらす 1 枚の HTML。
/// `#dx,dy`（-1〜1）で固定のずれを指定できる（画面を撮って確かめる用）
pub fn preview(layers: &[(f64, String)], w: usize, h: usize) -> String {
    let mut body = String::new();
    for (d, svg) in layers {
        body.push_str(&format!("<div data-d=\"{d}\">{svg}</div>\n"));
    }
    format!(
        r#"<!doctype html>
<html lang="ja">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>kasane のプレビュー</title>
<style>
html,body{{margin:0;height:100%;background:#111;display:grid;place-items:center;overflow:hidden}}
#s{{position:relative;width:min(100vw,calc(100vh*{w}/{h}));aspect-ratio:{w}/{h};overflow:hidden;touch-action:none}}
#s>div{{position:absolute;inset:-3%;will-change:transform}}
#s svg{{width:100%;height:100%;display:block}}
</style>
<div id="s">
{body}</div>
<script>
const s=document.getElementById('s'),L=[...s.children];
function mv(dx,dy){{for(const l of L){{const d=+l.dataset.d*2;l.style.transform=`translate(${{-dx*d}}%,${{-dy*d}}%)`}}}}
s.addEventListener('pointermove',e=>{{const r=s.getBoundingClientRect();mv((e.clientX-r.left)/r.width*2-1,(e.clientY-r.top)/r.height*2-1)}});
s.addEventListener('pointerleave',()=>mv(0,0));
const q=location.hash.slice(1).split(',').map(Number);
if(q.length==2&&q.every(Number.isFinite))mv(q[0],q[1]);
</script>
</html>
"#
    )
}

/// スクロールで層が動き、ページに貼れるプレビュー（GDR-LAYER-003）。層は SVG を `<img>` で読む（src は HTML から見た場所）。
/// 貼るのは「ここから写す」〜「ここまで」の間。`.kasane` をすべて動かす（id・グローバルの名前を使わない）。
/// 進み = (箱の中心 − 画面の中心) ÷ 画面の高さ（−1〜1）。層を縦に 進み × depth × 4% ずらす。`#scroll=値` で進みを固定できる
pub fn preview_scroll(layers: &[(f64, String)], w: usize, h: usize) -> String {
    let mut imgs = String::new();
    for (d, src) in layers {
        imgs.push_str(&format!("<img src=\"{}\" data-d=\"{d}\" alt=\"\">", src.replace('&', "&amp;").replace('"', "&quot;")));
    }
    format!(
        r#"<!doctype html>
<html lang="ja">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>kasane のスクロールの見本</title>
<style>body{{margin:0;font-family:sans-serif;line-height:1.8;background:#fafafa;color:#222}}.pad{{max-width:40em;margin:0 auto;padding:45vh 16px}}</style>
<div class="pad"><p>下へスクロールすると、絵の層が奥行きに合わせて動きます。</p></div>
<!-- kasane: ここから写す -->
<style>.kasane{{position:relative;width:100%;aspect-ratio:{w}/{h};overflow:hidden}}.kasane img{{position:absolute;inset:0;width:100%;height:100%;will-change:transform;transform:scale(1.1)}}</style>
<div class="kasane">{imgs}</div>
<script>(()=>{{const q=matchMedia('(prefers-reduced-motion: reduce)'),m=location.hash.match(/scroll=(-?[0-9.]+)/),fix=m?+m[1]:null;function up(){{for(const b of document.querySelectorAll('.kasane')){{const r=b.getBoundingClientRect();let p=fix!==null?fix:(r.top+r.height/2-innerHeight/2)/innerHeight;p=q.matches?0:Math.max(-1,Math.min(1,p));for(const i of b.querySelectorAll('img'))i.style.transform=`translateY(${{-p*(+i.dataset.d)*4}}%) scale(1.1)`}}}}addEventListener('scroll',()=>requestAnimationFrame(up),{{passive:true}});addEventListener('resize',up);up()}})();</script>
<!-- kasane: ここまで -->
<div class="pad"><p>貼るときは「ここから写す」から「ここまで」を写し、層の SVG を同じ場所に置きます。</p></div>
</html>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_preview_is_embeddable() {
        let h = preview_scroll(&[(0.1, "out_bg.svg".into()), (1.0, "a\"b.svg".into())], 800, 450);
        assert!(h.contains(r#"<img src="out_bg.svg" data-d="0.1""#) && h.contains("a&quot;b.svg"));
        assert!(!h.contains(" id=") && h.contains("ここから写す") && h.contains("aspect-ratio:800/450"));
    }

    #[test]
    fn parses_layers() {
        let t = "# 奥から\nbg n=4000 holes=fig.txt input=bg.png fill=h grow=10 depth=0.2 shape=mix\n\nhead region=h.txt depth=1\n";
        let ls = parse(t, std::path::Path::new("dir"), 45000, 3.0).unwrap();
        assert_eq!(ls.len(), 2);
        assert_eq!((ls[0].n, ls[0].grow, ls[0].depth), (4000, 10.0, 0.2));
        assert_eq!(ls[0].holes.as_deref(), Some("dir/fig.txt"));
        assert_eq!((ls[0].input.as_deref(), ls[1].input.as_deref()), (Some("dir/bg.png"), None));
        assert_eq!((ls[1].n, ls[1].fill, ls[1].grow), (45000, Fill::Horizontal, 3.0));
        assert_eq!(ls[1].line, "head region=h.txt depth=1");
        assert_eq!(ls[0].kinds.label(), "ellipse,triangle,rect");
        assert_eq!(ls[1].kinds, Kinds::default());
    }

    #[test]
    fn rejects_bad_layers() {
        let p = std::path::Path::new(".");
        for (t, msg) in [
            ("1bg n=1", "層の名前"),
            ("a\"b n=1", "層の名前"),
            ("bg n=1\nbg n=2", "重なって"),
            ("bg size=3", "知らないキー"),
            ("bg n", "キー=値"),
            ("bg depth=2", "値が読めません"),
            ("bg n=0", "値が読めません"),
            ("bg fill=x", "値が読めません"),
            ("bg input=", "値が読めません"),
            ("bg shape=circle", "図形の種類"),
            ("# だけ", "1 つもありません"),
        ] {
            let e = parse(t, p, 10, 3.0).unwrap_err();
            assert!(e.contains(msg), "{t}: {e}");
        }
        assert!(parse("bg n=1\nbg n=2", p, 10, 3.0).unwrap_err().starts_with("2行目"));
    }

    /// 層の動画のキー（GDR-ANIM-058）: ファイルは設定からの相対・演出のない effect-*・種類の使わない値は誤り
    #[test]
    fn parses_film_keys() {
        let p = std::path::Path::new("dir");
        let ls = parse("bg paint=4 effect=snow effect-amount=2 effect-wind=200 effect-start=end effect-fade=0\nfl effect=sway effect-sway=d8665e:region=r.txt effect-region=a.txt\nfg effect=motion effect-color=2f8597", p, 10, 3.0).unwrap();
        assert_eq!((ls[0].film.paint, ls[0].film.effect.as_deref(), ls[0].film.amount, ls[0].film.start.as_deref(), ls[0].film.fade), (Some(4.0), Some("snow"), Some(2.0), Some("end"), Some(0.0)));
        assert_eq!((ls[1].film.sway[0].region.clone(), ls[1].film.region.as_deref()), (vec!["dir/r.txt".to_string()], Some("dir/a.txt")));
        assert_eq!(ls[2].film.color.as_ref().map(|c| c.len()), Some(1));
        for (t, msg) in [
            ("bg paint=0.5", "paint は 1〜120"),
            ("bg effect=ripple", "層の演出（effect）は"),
            ("bg effect=wildfire", "層の演出（effect）は"),
            ("bg effect-amount=2", "effect= と一緒に"),
            ("bg effect=snow effect-color=ffffff", "snow は effect-color を使いません"),
            ("bg effect=snow effect-region=a.txt", "snow は effect-region を使いません"),
            ("bg effect=aurora effect-wind=10", "aurora は effect-wind を使いません"),
            ("bg effect=snow effect-at=1,2", "snow は effect-at を使いません"),
            ("bg effect=sway", "そよがせる色"),
            ("bg effect=snow effect-sway=d8665e", "effect=sway と一緒に"),
            ("bg effect=snow effect-start=now", "done・end"),
            ("bg effect=snow effect-speed=2", "層の演出のキーは"),
        ] {
            let e = parse(t, p, 10, 3.0).unwrap_err();
            assert!(e.contains(msg) && e.starts_with("1行目"), "{t}: {e}");
        }
    }
}
