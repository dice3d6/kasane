# 計測用の合成画像（800x600。なだらかな地・面・輪郭・細かい模様・少しの雑音）を 24 bit BMP で書く
import math, random, struct
random.seed(3)
W,H=800,600
blobs=[(random.uniform(0,W),random.uniform(0,H),random.uniform(30,220),random.uniform(20,160),random.uniform(0,math.pi),[random.uniform(0,255) for _ in range(3)],random.choice([0,0,1])) for _ in range(28)]
rows=[]
for y in range(H):
    row=bytearray()
    for x in range(W):
        c=[60+120*x/W+30*math.sin(y/90), 80+100*y/H, 150-80*x/W+40*math.cos((x+y)/130)]
        for (bx,by,rx,ry,a,col,soft) in blobs:
            dx,dy=x-bx,y-by; co,si=math.cos(a),math.sin(a)
            u=(dx*co+dy*si)/rx; v=(-dx*si+dy*co)/ry; d=u*u+v*v
            if soft:
                k=math.exp(-2.5*d)
            else:
                k=1.0 if d<=1 else 0.0
            c=[c[i]*(1-0.8*k)+col[i]*0.8*k for i in range(3)]
        if 500<x<760 and 60<y<200:   # 細かい縞
            s=20*math.sin(x/3.0)
            c=[v+s for v in c]
        c=[min(255,max(0,v+random.gauss(0,3))) for v in c]
        row+=bytes([int(c[2]),int(c[1]),int(c[0])])
    rows.append(bytes(row))
data=b''.join(reversed(rows))
hdr=b'BM'+struct.pack('<IHHI',54+len(data),0,0,54)+struct.pack('<IiiHHIIiiII',40,W,H,1,24,0,len(data),2835,2835,0,0)
import sys; open(sys.argv[1] if len(sys.argv)>1 else 'syn.bmp','wb').write(hdr+data)
print('ok',len(data))
