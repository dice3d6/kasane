# 主役だけ描くための範囲の絵を作る（GDR-LAYER-005）。縁から続く、背景の色に近い所を背景とみなし、
# 主役を白・背景を黒にした白黒の BMP（元の絵と同じ大きさ）を書く。kasane の --region にそのまま渡せる。
# 無地・単色に近い背景向け。切れないとき（主役の色が背景に近い・背景が模様）は、絵を見て多角形を作る。
# 使い方: python3 -I cutout.py 入力.bmp 範囲.bmp 確かめ.bmp [背景の色の決め方 major|corner|top] [色の差 25] [広げる 1] [囲む多角形.txt]
#   major  : 縁の色を粗く束ね、縁の 10% 以上を占める色だけを背景の色にする（既定）
#   corner : 四隅の窓の平均の色を背景の色にする
#   top    : 上の辺と、左右の辺の上 1/3 の色を背景の色にする（主役が下の辺に触れる絵）
#   広げる : 背景を何画素広げるか（主役の縁に残る背景の色を削る）
#   囲む多角形 : 主役を大まかに囲む多角形（kasane の多角形のファイルと同じ形。入力の絵の座標）。外は背景にする。
#                背景が 2 種類以上（空と街並みなど）のとき、人が大まかに囲み、輪郭はこの道具が取る
# 主役のうち、いちばん大きなまとまりの 5% に満たない小さな島は背景にする
# 確かめ.bmp は背景を紫の市松にした絵（PNG にして見る）。背景の割合を表示する
import struct
import sys
from collections import Counter, deque


def rd(p):
    b = open(p, 'rb').read()
    off = struct.unpack_from('<I', b, 10)[0]
    w, h = struct.unpack_from('<ii', b, 18)
    bpp = struct.unpack_from('<H', b, 28)[0] // 8
    st = (w * bpp + 3) // 4 * 4
    H = abs(h)
    px = []
    for y in range(H):
        r = y if h < 0 else H - 1 - y
        o = off + r * st
        for x in range(w):
            px.append((b[o + x * bpp + 2], b[o + x * bpp + 1], b[o + x * bpp]))
    return w, H, px


def wr(p, w, h, px):
    st = (w * 3 + 3) // 4 * 4
    out = bytearray(b'BM' + struct.pack('<IHHI', 54 + st * h, 0, 0, 54) + struct.pack('<IiiHHIIiiII', 40, w, -h, 1, 24, 0, st * h, 2835, 2835, 0, 0))
    pad = b'\0' * (st - w * 3)
    for y in range(h):
        row = bytearray()
        for x in range(w):
            r, g, bl = px[y * w + x]
            row += bytes((bl, g, r))
        out += row + pad
    open(p, 'wb').write(out)


inp, outp, chk = sys.argv[1], sys.argv[2], sys.argv[3]
mode = sys.argv[4] if len(sys.argv) > 4 else 'major'
T = float(sys.argv[5]) if len(sys.argv) > 5 else 25.0
grow = int(sys.argv[6]) if len(sys.argv) > 6 else 1
keep = sys.argv[7] if len(sys.argv) > 7 else None
w, h, px = rd(inp)
edge = [i for i in range(w * h) if i % w in (0, w - 1) or i // w in (0, h - 1)]
if mode == 'corner':
    k = max(2, min(w, h) // 80)
    reps = []
    for cx, cy in ((0, 0), (w - k, 0), (0, h - k), (w - k, h - k)):
        s = [0, 0, 0]
        for y in range(cy, cy + k):
            for x in range(cx, cx + k):
                for c in range(3):
                    s[c] += px[y * w + x][c]
        reps.append(tuple(v / (k * k) for v in s))
elif mode == 'top':
    sel = [i for i in edge if i // w < h // 3]
    reps = list({(px[i][0] >> 3 << 3 | 4, px[i][1] >> 3 << 3 | 4, px[i][2] >> 3 << 3 | 4) for i in sel})
elif mode == 'major':
    cnt = Counter((px[i][0] >> 5, px[i][1] >> 5, px[i][2] >> 5) for i in edge)
    reps = []
    for key, n in cnt.items():
        if n >= 0.10 * len(edge):
            m = [px[i] for i in edge if (px[i][0] >> 5, px[i][1] >> 5, px[i][2] >> 5) == key]
            reps.append(tuple(sum(p[c] for p in m) / len(m) for c in range(3)))
else:
    sys.exit(f'背景の色の決め方は major・corner・top です: {mode}')
memo = {}


def near(c):
    k = (c[0] >> 2, c[1] >> 2, c[2] >> 2)
    v = memo.get(k)
    if v is None:
        v = any((c[0] - r[0]) ** 2 + (c[1] - r[1]) ** 2 + (c[2] - r[2]) ** 2 <= T * T for r in reps)
        memo[k] = v
    return v


bg = [False] * (w * h)
dq = deque()
for i in edge:
    if near(px[i]):
        bg[i] = True
        dq.append(i)
while dq:
    i = dq.popleft()
    x, y = i % w, i // w
    for j in ((i - 1) if x > 0 else -1, (i + 1) if x < w - 1 else -1, (i - w) if y > 0 else -1, (i + w) if y < h - 1 else -1):
        if j >= 0 and not bg[j] and near(px[j]):
            bg[j] = True
            dq.append(j)
# 囲む多角形の外は背景（偶奇の規則。画素の中心で判定）
if keep:
    polys = []
    for line in open(keep):
        v = line.split('#')[0].replace(',', ' ').split()
        if len(v) >= 6:
            f = list(map(float, v))
            polys.append(list(zip(f[0::2], f[1::2])))

    def inside(x, y):
        c = False
        for p in polys:
            for k in range(len(p)):
                (x1, y1), (x2, y2) = p[k], p[(k + 1) % len(p)]
                if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
                    c = not c
        return c
    for yy in range(h):
        for xx in range(w):
            if not inside(xx + 0.5, yy + 0.5):
                bg[yy * w + xx] = True
# 主役のまとまりのうち、いちばん大きなものの 5% に満たない小さな島は背景にする（取り残した背景の色の島を消す）
lab = [-1] * (w * h)
sizes = []
for s0 in range(w * h):
    if bg[s0] or lab[s0] >= 0:
        continue
    k = len(sizes)
    lab[s0] = k
    dq.append(s0)
    n = 0
    while dq:
        i = dq.popleft()
        n += 1
        x, y = i % w, i // w
        for j in ((i - 1) if x > 0 else -1, (i + 1) if x < w - 1 else -1, (i - w) if y > 0 else -1, (i + w) if y < h - 1 else -1):
            if j >= 0 and not bg[j] and lab[j] < 0:
                lab[j] = k
                dq.append(j)
    sizes.append(n)
if sizes:
    big = max(sizes)
    bg = [b or sizes[lab[i]] < 0.05 * big for i, b in enumerate(bg)]
for _ in range(grow):
    nb = bg[:]
    for i in range(w * h):
        if not bg[i]:
            x, y = i % w, i // w
            if (x > 0 and bg[i - 1]) or (x < w - 1 and bg[i + 1]) or (y > 0 and bg[i - w]) or (y < h - 1 and bg[i + w]):
                nb[i] = True
    bg = nb
wr(outp, w, h, [(0, 0, 0) if b else (255, 255, 255) for b in bg])
wr(chk, w, h, [((255, 0, 255) if ((i % w) // 16 + (i // w) // 16) % 2 == 0 else (160, 0, 160)) if bg[i] else px[i] for i in range(w * h)])
n = sum(bg)
print(f'背景 {100 * n / (w * h):.1f}%（背景の色 {len(reps)} 個・決め方 {mode}・色の差 {T:g}）→ {outp}・確かめ {chk}')
if n > 0.9 * w * h or n < 0.02 * w * h:
    print('背景が多すぎるか少なすぎます。確かめの絵を見て、決め方・色の差を変えるか、多角形を作ってください', file=sys.stderr)
