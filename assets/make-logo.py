import math, sys
CORAL, CREAM, INK = "#FF6B3D", "#F3ECE2", "#0D0D0D"
W, PITCH = 36, 54
# a clownfish in profile: snout, head, body tapering to the tail stalk, then the tail fin
HEIGHTS = [116, 212, 256, 228, 172, 100, 160]

def mark(cx=256, cy=256, s=1.0, stripe=1, coral=CORAL, cream=CREAM, ink=INK, tail=False):
    span = (len(HEIGHTS)-1)*PITCH + W
    x0 = cx/s - span/2
    out = []
    for i, h in enumerate(HEIGHTS):
        x = x0 + i*PITCH
        fill = cream if i == stripe else coral
        out.append(f'<rect x="{x:.1f}" y="{cy/s-h/2:.1f}" width="{W}" height="{h}" rx="{W/2}" fill="{fill}"/>')
    ex = x0 + stripe*PITCH + W/2
    out.append(f'<circle cx="{ex:.1f}" cy="{cy/s-HEIGHTS[stripe]/2+44:.1f}" r="8.5" fill="{ink}"/>')
    if tail:
        px = x0 + 4*PITCH + W + 30 + W/2 - 20
        out.append(f'<path d="M{px+70:.1f} {cy/s-78:.1f} L{px:.1f} {cy/s:.1f} L{px+70:.1f} {cy/s+78:.1f}" fill="none" stroke="{coral}" stroke-width="{W}" stroke-linecap="round" stroke-linejoin="round"/>')
    return f'<g transform="scale({s})">' + "".join(out) + '</g>'

def word(x, base, h=120, sw=26, color=CREAM):
    # monoline geometric "nemo", rounded like the bars
    R = h/2; top = base-h; c = base-R; g = 34; p = []
    def n(x):  # stem + arch
        p.append(f'M{x} {top} V{base} M{x} {top+R} A{R} {R} 0 0 1 {x+2*R} {top+R} V{base}'); return x+2*R
    def e(x):
        a = math.radians(42)
        p.append(f'M{x} {c} H{x+2*R} A{R} {R} 0 1 0 {x+R+R*math.cos(a):.1f} {c+R*math.sin(a):.1f}'); return x+2*R
    def m(x):
        r = R*0.82
        p.append(f'M{x} {top} V{base} M{x} {top+r} A{r} {r} 0 0 1 {x+2*r} {top+r} V{base} M{x+2*r} {top+r} A{r} {r} 0 0 1 {x+4*r} {top+r} V{base}'); return x+4*r
    def o(x):
        p.append(f'M{x} {c} A{R} {R} 0 1 0 {x+2*R} {c} A{R} {R} 0 1 0 {x} {c}'); return x+2*R
    for f in (n, e, m, o):
        x = f(x) + g + sw
    return f'<path d="{" ".join(p)}" fill="none" stroke="{color}" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round"/>', x

GRAIN = '''<filter id="grain"><feTurbulence type="fractalNoise" baseFrequency=".9" numOctaves="2" stitchTiles="stitch"/><feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 .045 0"/></filter>'''

def icon(variant="a"):
    kw = dict(stripe=1) if variant == "a" else dict(stripe=1, coral=CREAM, cream=CORAL)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">
  <defs>{GRAIN}</defs>
  <rect width="512" height="512" rx="116" fill="{INK}"/>
  <rect width="512" height="512" rx="116" filter="url(#grain)"/>
  <rect x=".75" y=".75" width="510.5" height="510.5" rx="115.25" fill="none" stroke="#fff" stroke-opacity=".06" stroke-width="1.5"/>
  {mark(**kw)}
</svg>'''

def logo(variant="a"):
    kw = dict(stripe=1) if variant == "a" else dict(stripe=1, coral=CREAM, cream=CORAL)
    w, end = word(600, 322, h=124, sw=30)
    W2 = int(end - 30 - 34 + 120)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W2} 520" width="{W2}" height="520">
  <defs>{GRAIN}</defs>
  <rect width="{W2}" height="520" fill="{INK}"/>
  <rect width="{W2}" height="520" filter="url(#grain)"/>
  <g>{mark(cx=310, cy=260, **kw)}</g>
  {w}
</svg>'''

v = sys.argv[1]
open(f"icon-{v}.svg","w").write(icon(v)); open(f"logo-{v}.svg","w").write(logo(v))
