# 2 つの 24 / 32 bit BMP の RMSE と PSNR（全画素・RGB の 3 色）。使い方: python3 psnr.py a.bmp b.bmp
# 32 bit の BMP に透明な画素（α < 255）があれば止める（描いた絵の背景が塗られていない。描く道具や SVG の不具合の検出）
# ただし入力（1 つ目）に透明があれば、入力の不透明な画素（α ≥ 128）だけで比べる（透明な絵は透明のまま描く。GDR-IO-008）
import math
import struct
import sys


def rd(p, strict=True):
    b = open(p, 'rb').read()
    off = struct.unpack_from('<I', b, 10)[0]
    w, h = struct.unpack_from('<ii', b, 18)
    bpp = struct.unpack_from('<H', b, 28)[0] // 8
    st = (w * bpp + 3) // 4 * 4
    H = abs(h)
    px = []
    alphas = set()
    for y in range(H):
        r = y if h < 0 else H - 1 - y
        o = off + r * st
        px.append([(b[o + x * bpp + 2], b[o + x * bpp + 1], b[o + x * bpp]) for x in range(w)])
        if bpp == 4:
            alphas.update(b[o + x * bpp + 3] for x in range(w))
    # α を使っている（0 以外がある）のに 255 でない画素があれば、透明が残っている
    if strict and bpp == 4 and alphas - {0} and alphas - {255}:
        sys.exit(f"{p}: 透明な画素があります（α の最小 {min(alphas)}）。背景が塗られていない描き方では比べられません")
    used = bpp == 4 and bool(alphas - {0}) and bool(alphas - {255})
    op = None
    if used:
        op = []
        for y in range(H):
            r = y if h < 0 else H - 1 - y
            o = off + r * st
            op.append([b[o + x * bpp + 3] >= 128 for x in range(w)])
    return w, H, px, op


w1, h1, a, op = rd(sys.argv[1], strict=False)
w2, h2, c, _ = rd(sys.argv[2], strict=op is None)
assert (w1, h1) == (w2, h2), (w1, h1, w2, h2)
if op is None:
    op = [[True] * w1 for _ in range(h1)]
s = sum((p[k] - q[k]) ** 2 for ra, rc, ro in zip(a, c, op) for p, q, m in zip(ra, rc, ro) if m for k in range(3))
n = sum(sum(ro) for ro in op)
r = math.sqrt(s / max(n * 3, 1))
print(f"RMSE {r:.3f} PSNR {20 * math.log10(255 / max(r, 1e-9)):.2f}")
