# Rasterises Inter (SIL Open Font License, see LICENSE-Inter.txt) into Fabric's simple
# alpha font format. Offline tool, run once:
#   python3 mkfont.py sans.ffnt Inter-Regular.ttf Inter-Light.ttf
# Faces are stored for drawing scales 1, 2 and 3 (sharp text on dense phone panels), each
# with the sizes of `font::Size` in order.
import struct, sys
from PIL import Image, ImageDraw, ImageFont
out_path, regular, light = sys.argv[1:4]
chars = [chr(c) for c in range(32, 127)] + list("₹★·•…✓→°×")
# Small, Body, Title, Huge, Lead (logical pixels).
sizes = [(13, regular), (16, regular), (34, light), (52, light), (22, light)]
scales = [1, 2, 3]
out = bytearray(b"FFNT")
out += struct.pack("<B", len(sizes) * len(scales))
for s in scales:
    for px, path in sizes:
        f = ImageFont.truetype(path, px * s)
        asc, desc = f.getmetrics()
        out += struct.pack("<BBBH", px * s, asc, desc, len(chars))
        for ch in chars:
            l, t, r, b = f.getbbox(ch)
            adv = round(f.getlength(ch))
            w, h = max(r - l, 0), max(b - t, 0)
            img = Image.new("L", (max(w, 1), max(h, 1)), 0)
            ImageDraw.Draw(img).text((-l, -t), ch, font=f, fill=255)
            data = img.tobytes() if w and h else b""
            out += struct.pack("<IBBBhh", ord(ch), adv, w, h, l, t) + data
open(out_path, "wb").write(out)
print(len(out))
