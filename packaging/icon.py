"""Rasterize the folded envelope mark for Win32, Explorer and Setup."""
from PIL import Image,ImageDraw,ImageColor
from pathlib import Path
out=Path(__file__).parent/'icons'
size=1024
im=Image.new('RGBA',(size,size))
def layer(points,first,last,clip=None):
    mask=Image.new('L',im.size)
    d=ImageDraw.Draw(mask)
    if points:d.polygon([(x*4,y*4) for x,y in points],255)
    else:d.rounded_rectangle((24,144,1000,880),150,255)
    if clip:
        from PIL import ImageChops
        mask=ImageChops.multiply(mask,clip)
    a,b=map(ImageColor.getrgb,(first,last))
    grad=Image.new('RGB',(1,size))
    for i in range(size):
        t=max(0,min(1,(i-144)/736))
        grad.putpixel((0,i),tuple(round(x+(y-x)*t) for x,y in zip(a,b)))
    im.paste(grad.resize(im.size),(0,0),mask)
    return mask
base=layer(None,'#35d8ff','#0b63ec')
layer([(0,45),(201,220),(0,220)],'#00b9ff','#0049cf',base)
layer([(256,45),(55,220),(256,220)],'#5356ff','#3218bd',base)
layer([(0,226),(119,119),(137,119),(256,226)],'#6472ff','#1744e8',base)
layer([(0,70),(115,161),(129,166),(144,160),(256,70),(256,40),(0,40)],'#1966c7','#171daa',base)
layer([(0,55),(115,147),(129,152),(142,147),(256,55),(256,0),(0,0)],'#ffffff','#a8eaff',base)
layer([(0,20),(119,113),(128,116),(137,113),(256,20)],'#4cdffc','#1a75f6',base)
im=im.resize((512,512),Image.Resampling.LANCZOS)
im.save(out/'rustmail.png')
im.save(out/'rustmail.ico',sizes=[(n,n) for n in [16,20,24,28,32,36,40,44,48,64,96,128,256]])
for name,sz,n in [('wizard',(164,314),122),('mark',(55,55),48)]:
    panel=Image.new('RGB',sz,'#eef5ff' if name=='wizard' else 'white')
    badge=im.resize((n,n),Image.Resampling.LANCZOS)
    panel.paste(badge,((sz[0]-n)//2,(sz[1]-n)//2),badge)
    panel.save(out/(name+'.bmp'))

