#!/usr/bin/env python3
"""Draw the pictures the demo's stand-in apps send (a product shot, a video frame, a
driver's photo) and save them as QOI images, the format the Fabric link carries.

Real apps send their own pictures; these exist only because the demo's shop, video and
ride apps are stand-ins. Run offline:  python3 mkimages.py  (needs Pillow)."""
import math
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

SS = 4  # supersampling for smooth edges


def qoi(img):
    """Encode an RGBA image as QOI (https://qoiformat.org)."""
    w, h = img.size
    px = img.tobytes()
    out = bytearray(b"qoif" + struct.pack(">II", w, h) + bytes([4, 0]))
    index = [(0, 0, 0, 0)] * 64
    prev = (0, 0, 0, 255)
    run = 0
    n = w * h
    for i in range(n):
        p = tuple(px[i * 4:i * 4 + 4])
        if p == prev:
            run += 1
            if run == 62 or i == n - 1:
                out.append(0xC0 | (run - 1))
                run = 0
            continue
        if run:
            out.append(0xC0 | (run - 1))
            run = 0
        h_ = (p[0] * 3 + p[1] * 5 + p[2] * 7 + p[3] * 11) % 64
        if index[h_] == p:
            out.append(h_)
        else:
            index[h_] = p
            if p[3] == prev[3]:
                dr, dg, db = ((p[k] - prev[k] + 128) % 256 - 128 for k in range(3))
                dr_dg, db_dg = dr - dg, db - dg
                if -2 <= dr <= 1 and -2 <= dg <= 1 and -2 <= db <= 1:
                    out.append(0x40 | (dr + 2) << 4 | (dg + 2) << 2 | (db + 2))
                elif -32 <= dg <= 31 and -8 <= dr_dg <= 7 and -8 <= db_dg <= 7:
                    out += bytes([0x80 | (dg + 32), (dr_dg + 8) << 4 | (db_dg + 8)])
                else:
                    out += bytes([0xFE, p[0], p[1], p[2]])
            else:
                out += bytes([0xFF, *p])
        prev = p
    out += bytes([0] * 7 + [1])
    return bytes(out)


def canvas(w, h):
    return Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))


def done(img, w, h):
    return img.resize((w, h), Image.LANCZOS)


def curve(points, steps=24):
    """A smooth closed outline through `points` (Catmull-Rom), in supersampled pixels."""
    out = []
    n = len(points)
    for i in range(n):
        p0, p1, p2, p3 = (points[(i + k - 1) % n] for k in range(4))
        for s in range(steps):
            t = s / steps
            t2, t3 = t * t, t * t * t
            out.append(tuple(
                SS * 0.5 * (2 * p1[k] + (-p0[k] + p2[k]) * t
                            + (2 * p0[k] - 5 * p1[k] + 4 * p2[k] - p3[k]) * t2
                            + (-p0[k] + 3 * p1[k] - 3 * p2[k] + p3[k]) * t3)
                for k in range(2)))
    return out


def shoe():
    w, h = 480, 220
    img = canvas(w, h)
    d = ImageDraw.Draw(img)
    # Soft shadow under the shoe.
    sh = canvas(w, h)
    ImageDraw.Draw(sh).ellipse([60 * SS, 182 * SS, 440 * SS, 206 * SS], fill=(0, 0, 0, 120))
    img.alpha_composite(sh.filter(ImageFilter.GaussianBlur(10 * SS)))
    # Upper.
    upper = [(70, 150), (92, 112), (150, 92), (205, 60), (250, 50), (285, 62), (300, 92),
             (360, 110), (420, 128), (445, 150), (440, 166), (80, 170)]
    d.polygon(curve(upper), fill=(29, 43, 74, 255))
    # Light falling on the upper.
    hi = canvas(w, h)
    ImageDraw.Draw(hi).polygon(curve([(150, 100), (210, 68), (250, 58), (280, 70),
                                      (260, 96), (200, 112)]), fill=(80, 110, 170, 120))
    img.alpha_composite(hi.filter(ImageFilter.GaussianBlur(6 * SS)))
    # Collar opening.
    d.polygon(curve([(212, 66), (248, 56), (280, 66), (262, 78), (226, 80)]), fill=(12, 18, 32, 255))
    # Laces.
    for k in range(5):
        x = 270 + k * 24
        y = 92 + k * 7
        d.line([(x * SS, y * SS), ((x + 16) * SS, (y - 10) * SS)], fill=(200, 215, 240, 255), width=3 * SS)
    # Stripes.
    for k, a in enumerate((230, 150)):
        pts = [(110 + k * 14, 150 - k * 6), (200, 128 - k * 8), (330, 122 - k * 8), (390, 140 - k * 6)]
        d.line([(x * SS, y * SS) for x, y in pts], fill=(140, 196, 255, a), width=(4 - k) * SS, joint="curve")
    # Midsole and outsole.
    d.rounded_rectangle([60 * SS, 160 * SS, 452 * SS, 186 * SS], radius=13 * SS, fill=(244, 244, 240, 255))
    d.rounded_rectangle([66 * SS, 180 * SS, 446 * SS, 192 * SS], radius=6 * SS, fill=(150, 154, 160, 255))
    d.line([(90 * SS, 172 * SS), (430 * SS, 172 * SS)], fill=(200, 205, 214, 255), width=2 * SS)
    return done(img, w, h)


def runner():
    w, h = 400, 440
    # Only the figure and the hill: the screen lights it with the video's own warm glow.
    img = canvas(w, h)
    d = ImageDraw.Draw(img)
    # The hill.
    d.polygon([(70 * SS, 440 * SS), (200 * SS, 300 * SS), (330 * SS, 440 * SS)], fill=(26, 24, 30, 255))
    ink = (14, 12, 16, 255)
    lw = 15 * SS

    def limb(*pts):
        d.line([(x * SS, y * SS) for x, y in pts], fill=ink, width=lw, joint="curve")
        for x, y in pts:
            d.ellipse([(x - 7.5) * SS, (y - 7.5) * SS, (x + 7.5) * SS, (y + 7.5) * SS], fill=ink)

    d.ellipse([178 * SS, 88 * SS, 222 * SS, 132 * SS], fill=ink)  # head
    limb((200, 140), (192, 214))  # body
    limb((198, 156), (234, 186), (262, 168))  # arm forward
    limb((198, 156), (166, 180), (150, 210))  # arm back
    limb((192, 214), (224, 252), (214, 300))  # leg forward
    limb((192, 214), (164, 254), (132, 276))  # leg back
    return done(img, w, h)


def driver():
    w = h = 120
    img = canvas(w, h)
    d = ImageDraw.Draw(img)
    d.ellipse([0, 0, w * SS, h * SS], fill=(52, 64, 88, 255))
    d.ellipse([22 * SS, 78 * SS, 98 * SS, 150 * SS], fill=(42, 62, 102, 255))  # shoulders
    d.rectangle([52 * SS, 64 * SS, 68 * SS, 86 * SS], fill=(150, 104, 78, 255))  # neck
    d.ellipse([37 * SS, 26 * SS, 83 * SS, 78 * SS], fill=(172, 122, 92, 255))  # face
    d.chord([35 * SS, 20 * SS, 85 * SS, 62 * SS], 180, 360, fill=(28, 24, 26, 255))  # hair
    mask = canvas(w, h)
    ImageDraw.Draw(mask).ellipse([0, 0, w * SS, h * SS], fill=(255, 255, 255, 255))
    img.putalpha(Image.composite(img, mask, mask).getchannel("A"))
    return done(img, w, h)


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent)
    for name, draw in (("shoe", shoe), ("runner", runner), ("driver", driver)):
        data = qoi(draw())
        (out / f"{name}.qoi").write_bytes(data)
        print(name, len(data), "bytes")


if __name__ == "__main__":
    main()
