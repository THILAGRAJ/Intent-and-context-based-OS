# Rasterises DejaVu Sans into Fabric's simple alpha font format (offline tool, run once).
import struct, sys
from PIL import Image, ImageDraw, ImageFont
ttf = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
bold = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
chars = [chr(c) for c in range(32, 127)] + list("₹★·•…✓→°×")
out = bytearray(b"FFNT")
sizes = [(14, ttf), (20, ttf), (30, bold), (46, bold)]
out += struct.pack("<B", len(sizes))
for px, path in sizes:
    f = ImageFont.truetype(path, px)
    asc, desc = f.getmetrics()
    out += struct.pack("<BBBH", px, asc, desc, len(chars))
    for ch in chars:
        l, t, r, b = f.getbbox(ch)
        adv = round(f.getlength(ch))
        w, h = max(r - l, 0), max(b - t, 0)
        img = Image.new("L", (max(w, 1), max(h, 1)), 0)
        ImageDraw.Draw(img).text((-l, -t), ch, font=f, fill=255)
        data = img.tobytes() if w and h else b""
        out += struct.pack("<IBBBbb", ord(ch), adv, w, h, l, t) + data
open(sys.argv[1], "wb").write(out)
print(len(out))
