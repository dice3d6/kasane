# 2 つの 24 / 32 bit BMP の RMSE と PSNR（全画素・RGB の 3 色）。使い方: python3 scripts/psnr.py a.bmp b.bmp
import sys,struct
def rd(p):
    b=open(p,'rb').read(); off=struct.unpack_from('<I',b,10)[0]; w,h=struct.unpack_from('<ii',b,18); bpp=struct.unpack_from('<H',b,28)[0]//8
    st=(w*bpp+3)//4*4; H=abs(h); px=[]
    for y in range(H):
        r=y if h<0 else H-1-y; o=off+r*st
        px.append([(b[o+x*bpp+2],b[o+x*bpp+1],b[o+x*bpp]) for x in range(w)])
    return w,H,px
w1,h1,a=rd(sys.argv[1]); w2,h2,c=rd(sys.argv[2]); assert (w1,h1)==(w2,h2),(w1,h1,w2,h2)
import math
s=sum((p[k]-q[k])**2 for ra,rc in zip(a,c) for p,q in zip(ra,rc) for k in range(3))
r=math.sqrt(s/(w1*h1*3)); print(f"RMSE {r:.3f} PSNR {20*math.log10(255/r):.2f}")
