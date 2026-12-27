"""Generate Luma's original, supersampled Win32 icon using the standard library."""
import math, struct, zlib
from pathlib import Path
def chunk(kind, data):
    return struct.pack('>I',len(data))+kind+data+struct.pack('>I',zlib.crc32(kind+data))
def pixel(x, y):
    if math.hypot(max(abs(x)-.54,0), max(abs(y)-.54,0)) > .42:
        return (0,0,0,0)
    sky = max(0, 1-math.hypot(x+.25,y+.88)/1.9)
    c = [64+110*sky,40+99*sky,183+71*sky]
    if math.hypot(max(abs(x)-.396,0), y-.21) < .24:
        c = [248,248,255]
    if math.hypot(x-.365, y-.21) < .127:
        c = [95,71,219]
    if math.hypot(x+.397, y+.405) < .194:
        c = [255,227,156]
    if math.hypot(max(abs(x-.302)-.14,0), y+.395)<.184:
        c = [186+40*sky,181+46*sky,255]
    return (*c,255)
def png(n):
    raw=bytearray()
    for y in range(n):
        raw.append(0)
        for x in range(n):
            pixels=[pixel(2*(x+(i+.5)/4)/n-1,2*(y+(j+.5)/4)/n-1) for i in range(4) for j in range(4)]
            count=sum(p[3]>0 for p in pixels)
            raw.extend(round(sum(p[k] for p in pixels)/max(count,1)) for k in range(3))
            raw.append(round(255*count/16))
    return b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>2I5B',n,n,8,6,0,0,0))+chunk(b'IDAT',zlib.compress(raw,9))+chunk(b'IEND',b'')
sizes=(16,20,24,32,40,48,64,128,256)
header=struct.pack('<HHH',0,1,len(sizes))
data=b''
for size in sizes:
    entry=png(size)
    header+=struct.pack('<4BHHII',size%256,size%256,0,0,1,32,len(entry),6+16*len(sizes)+len(data))
    data+=entry
(Path(__file__).resolve().parents[1]/'runtime/luma.ico').write_bytes(header+data)
