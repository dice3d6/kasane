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
    /// 付ける骨の名前（骨のファイル `--rig`。GDR-ANIM-049）と、設定ファイルの行の番号（骨の誤りの文に使う）
    pub bone: Option<String>,
    pub no: usize,
    /// 設定の行（`<metadata>` に書く）
    pub line: String,
}

/// 層の名前の規則: 英字で始まる英数字・`_`・`-`
pub fn valid_name(s: &str) -> bool {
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
        let mut ly = Layer { name, n: default_n, region: None, holes: None, input: None, fill: Fill::Horizontal, grow: default_grow, depth: 0.0, kinds: Kinds::default(), colors: None, palette: None, mv: Default::default(), angle: 6.0, bone: None, no: i + 1, line: l.to_string() };
        let path = |v: &str| base.join(v).to_string_lossy().into_owned();
        let mut moved = false;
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
                "colors" => ly.colors = Some(v.parse().ok().filter(|n| (2..=64).contains(n)).ok_or_else(bad)?),
                "palette" => ly.palette = Some(crate::palette::parse(v).map_err(at)?),
                "depth" => ly.depth = v.parse().ok().filter(|d: &f64| (0.0..=1.0).contains(d)).ok_or_else(bad)?,
                "move" => {
                    ly.mv = crate::anim::Move::parse(v).ok_or_else(bad)?;
                    moved = true;
                }
                "bone" if v.is_empty() => return Err(bad()),
                "bone" => ly.bone = Some(v.to_string()),
                "angle" => ly.angle = v.parse().ok().filter(|a: &f64| *a != 0.0 && a.abs() <= 30.0).ok_or_else(bad)?,
                _ => return Err(at(format!("知らないキーです: {k}（n・region・holes・input・fill・grow・depth・shape・colors・palette・move・angle・bone）"))),
            }
        }
        if moved && ly.bone.is_some() {
            return Err(at("move と bone は同じ層に書けません（move は --anim、bone は --rig-out の動き）".into()));
        }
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
        assert_eq!((ls[0].no, ls[1].no, &ls[1].bone), (2, 4, &None));
        assert_eq!(parse("a bone=head", std::path::Path::new("."), 1, 0.0).unwrap()[0].bone.as_deref(), Some("head"));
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
            ("bg bone=", "値が読めません"),
            ("bg bone=a move=nod", "同じ層に書けません"),
            ("bg shape=circle", "図形の種類"),
            ("# だけ", "1 つもありません"),
        ] {
            let e = parse(t, p, 10, 3.0).unwrap_err();
            assert!(e.contains(msg), "{t}: {e}");
        }
        assert!(parse("bg n=1\nbg n=2", p, 10, 3.0).unwrap_err().starts_with("2行目"));
    }
}
