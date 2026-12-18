"""Render the original sidebar artwork at 8x, then downsample to premultiplied BGRA."""
from pathlib import Path
from PIL import Image,ImageDraw
K=8
def points(a):return [round(v*K) for v in a]
def box(a,r,color):d.rounded_rectangle(points(a),r*K,fill=color)
def poly(a,color):d.polygon(points(a),fill=color)
def line(a,color,w=1.7):d.line(points(a),fill=color,width=round(w*K),joint='curve')
def dot(x,y,r,c):d.ellipse(points((x-r,y-r,x+r,y+r)),c)
def start():
 global canvas,d
 canvas=Image.new('RGBA',(24*K,24*K))
 d=ImageDraw.Draw(canvas)
images=[]
def done():images.append(canvas)
white='#ffffff'
start()
box((2,4.5,22,19.5),3.5,'#216bee')
poly((3,6,12,14,21,6),'#5ea5ff')
line((4,7,11,12.2,13,12.2,20,7),white,1.65)
done()
start()
poly((2,10,22,2.5,15,22,10,14,2,10),'#0c997f')
poly((2,10,22,2.5,10,14),'#20b89e')
poly((8,13,20,4.5,10.6,14.5),'#e6fffc')
done()
start()
box((4.5,2,19.5,22),2.5,'#8161d8')
poly((13.5,2,19.5,8,13.5,8),'#c4b6ff')
poly((13.7,1.8,20,1.8,20,8.1),(0,0,0,0))
line((8,11,16,11),white,1.6);line((8,15,14,15),white,1.6)
done()
start()
poly((10.5,3,13.5,3,22.4,18.5,21.4,20.5,2.6,20.5,1.6,18.5),'#ee950a')
box((11,8,13,14),1,white);dot(12,17,1.15,white)
done()
start()
box((5,7,19,22),3,'#eb5262')
box((3,4.5,21,6.8),1.1,'#d73a51');box((9,2,15,5),1.3,'#d73a51')
for x in (10,14):box((x-.75,10,x+.75,18),.7,'#fff0f2')
done()
start()
box((3.5,7,20.5,21),2.8,'#3882aa');box((2,3,22,8),1.6,'#52b3d6')
box((8.5,11,15.5,13),.8,white)
done()
start()
for x,y,c in [(3,3,'#2563eb'),(13,3,'#14a38e'),(3,13,'#8863d9'),(13,13,'#ffa82b')]:box((x,y,x+8,y+8),2.3,c)
done()
start()
poly((3,16,15,4,20,9,8,21,2,22),'#185abd')
poly((16,3,18.5,.5,23.5,5.5,21,8),'#4a94fe')
poly((3,16,8,21,2,22),'#66b2ff')
done()
for hidden in (False,True):
 start()
 color='#203d68'
 line((1.8,12,4,9,7,6.7,10,5.7,14,5.7,17,6.7,20,9,22.2,12,20,15,17,17.3,14,18.3,10,18.3,7,17.3,4,15,1.8,12),color)
 dot(12,12,3.2,color)
 if hidden:
  line((3,2.5,21,21.5),(0,0,0,0),4)
  line((3,2.5,21,21.5),color,1.9)
 done()
strip=Image.new('RGBA',(480,180))
y=0
for n in (24,30,36,42,48):
 for x,im in enumerate(images):strip.paste(im.resize((n,n),Image.Resampling.LANCZOS),(x*n,y))
 y+=n
out=bytearray()
for r,g,b,a in strip.get_flattened_data():out.extend([(v*a+127)//255 for v in (b,g,r)]+[a])
Path('packaging/icons/sidebar.bgra').write_bytes(out)
