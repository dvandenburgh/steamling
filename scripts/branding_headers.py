"""The docs headers: a 1200x300 banner for each kind of page, the steamling seen from a new angle
in each one, among things from that page. scripts/render-branding.py writes them to
docs/images/headers/ (SVG, plus a PNG the docs link to).

The character is drawn here from the same parts as steamling-figure.svg (round head, amber eyes,
ivory horns, stubby wings, steam-puff tail) and shaded by its ink filters, which every banner
carries over from that file, so a change to the figure's colours or shading shows up here too.
Each function returns SVG in the figure's own coordinate space, where his head is centred on
240,168 and about 224 wide."""
import itertools
import math

_ids = itertools.count(1)


def reset_ids():
    """Clip paths are numbered per banner, so a banner comes out the same every time."""
    global _ids
    _ids = itertools.count(1)


def uid():
    return next(_ids)


def ink(kind, body):
    return f'<g filter="url(#ink{kind})">{body}</g>'


def horn(x, y, lean, length=44, flip=False):
    """One short ivory horn whose base is centred on x,y, leaning `lean` px at the tip."""
    s = -1 if flip else 1
    w = 14
    tipx, tipy = x + lean, y - length
    d = (f"M{x - w},{y} C{x - w + 1 * s},{y - length * .45} {tipx - 8},{tipy + 8} {tipx - 3},{tipy + 1} "
         f"C{tipx + 2},{tipy - 4} {tipx + 9},{tipy} {tipx + 8},{tipy + 7} "
         f"C{x + w - 2},{y - length * .45} {x + w},{y - length * .2} {x + w + 2},{y + 6} Z")
    return f'<path d="{d}" fill="url(#hornG)"/>'


def horn_shine(x, y, lean, length=44):
    return (f'<path d="M{x - 6},{y - 6} C{x - 6},{y - length * .35} {x - 6 + lean * .4},{y - length * .65} '
            f'{x - 6 + lean * .55},{y - length * .78}" fill="none" stroke="#FFFFFF" stroke-opacity="0.8" '
            f'stroke-width="2" stroke-linecap="round"/>')


def eye(cx, cy, rx=25, ry=29, lx=0, ly=11):
    """The figure's amber eye. lx/ly move the iris (where he looks); rx shrinks for a turned head."""
    n = uid()
    k = rx / 25
    ix, iy = cx + lx * k, cy + ly
    out = [f'<clipPath id="eyeC{n}"><ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}"/></clipPath>',
           f'<clipPath id="eyeW{n}"><ellipse cx="{cx}" cy="{cy}" rx="{rx + 2}" ry="{ry + 2}"/></clipPath>',
           f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="#FFFFFF"/>',
           f'<g clip-path="url(#eyeC{n})">',
           f'<ellipse cx="{ix}" cy="{iy}" rx="{21 * k}" ry="23" fill="url(#eyeG)"/>',
           f'<ellipse cx="{ix}" cy="{iy + 11}" rx="{13 * k}" ry="8" fill="#FFE9A8" fill-opacity="0.55" filter="url(#soft)"/>',
           f'<ellipse cx="{ix}" cy="{iy}" rx="{20 * k}" ry="22" fill="none" stroke="#7A3E06" stroke-width="2.4"/>',
           f'<ellipse cx="{ix}" cy="{iy + 7}" rx="{10 * k}" ry="10" fill="url(#pupilG)"/>']
    out += [f'<circle cx="{ix + 7 * k}" cy="{iy - 1}" r="5.5" fill="#FFFFFF"/>',
            f'<circle cx="{ix - 7 * k}" cy="{iy + 10}" r="2.8" fill="#FFFFFF" fill-opacity="0.9"/>',
            f'<circle cx="{ix + 9 * k}" cy="{iy + 9}" r="1.6" fill="#FFFFFF" fill-opacity="0.8"/>']
    out.append(f'<path d="M{cx - rx - 2},{cy + 2} C{cx - rx * .8},{cy - 17} {cx + rx * .8},{cy - 17} {cx + rx + 2},{cy + 2} '
               f'L{cx + rx + 2},{cy - 35} L{cx - rx - 2},{cy - 35} Z" fill="#8A1520" fill-opacity="0.45" '
               'transform="translate(0,4)" filter="url(#soft)"/>')
    out.append('</g>')
    out.append(f'<path d="M{cx - rx - 2},{cy + 2} C{cx - rx * .8},{cy - 17} {cx + rx * .8},{cy - 17} {cx + rx + 2},{cy + 2} '
               f'L{cx + rx + 2},{cy - 35} L{cx - rx - 2},{cy - 35} Z" fill="url(#headSkin)" clip-path="url(#eyeW{n})"/>')
    out.append(f'<path d="M{cx - rx},{cy + 3} A{rx},{ry} 0 0 0 {cx + rx},{cy + 3}" fill="none" '
               'stroke="#3A0A0E" stroke-width="2.6" stroke-linecap="round"/>')
    out.append(f'<path d="M{cx - rx - 1},{cy + 3} C{cx - rx * .76},{cy - 23} {cx + rx * .76},{cy - 23} {cx + rx + 1},{cy + 3} '
               f'C{cx + rx * .7},{cy - 15} {cx - rx * .7},{cy - 15} {cx - rx - 1},{cy + 3} Z" fill="#2A0508"/>')
    return "".join(out)


def happy_eye(cx, cy, rx=22):
    """A closed, smiling eye: ^."""
    return (f'<path d="M{cx - rx},{cy + 6} Q{cx},{cy - 18} {cx + rx},{cy + 6}" fill="none" stroke="#2A0508" '
            'stroke-width="6" stroke-linecap="round"/>')


def puffs(points):
    return ink("Steam", "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="url(#puffG)"/>' for x, y, r in points))


def head_front(look=(0, 11), mood="calm", tilt=0):
    """The figure's head, face-on, centred on 240,168. look moves both irises."""
    lx, ly = look
    face = [eye(198, 190, lx=lx, ly=ly), eye(282, 190, lx=lx, ly=ly)] if mood != "happy" else \
        [happy_eye(198, 196), happy_eye(282, 196)]
    mouth = ('<path d="M227,248 Q240,257 253,248" fill="none" stroke="#4A0A10" stroke-width="2.8" stroke-linecap="round"/>'
             '<path d="M245,251.6 L247.6,258 L250.2,250.4 Z" fill="#FFFBEF" stroke="#4A0A10" stroke-width="1.2" stroke-linejoin="round"/>')
    if mood in ("happy", "excited"):
        mouth = ('<path d="M224,246 Q240,272 256,246 Z" fill="#7A1420" stroke="#4A0A10" stroke-width="2.6" stroke-linejoin="round"/>'
                 '<ellipse cx="240" cy="259" rx="8" ry="4" fill="#FF8F9C"/>'
                 '<path d="M245,247 L247.6,253.5 L250.2,247 Z" fill="#FFFBEF" stroke="#4A0A10" stroke-width="1.2" stroke-linejoin="round"/>')
    if mood == "puzzled":
        mouth = '<path d="M228,252 Q234,246 240,251 T252,250" fill="none" stroke="#4A0A10" stroke-width="2.8" stroke-linecap="round"/>'
    return (f'<g transform="rotate({tilt} 240 200)">'
            + ink("Ivory", horn(176, 92, -10, flip=True) + horn(304, 92, 10))
            + horn_shine(176, 92, -10) + horn_shine(304, 92, 10)
            + ink("Red", '<ellipse cx="240" cy="168" rx="112" ry="100" fill="url(#redSkin)"/>'
                         '<ellipse cx="240" cy="236" rx="46" ry="28" fill="url(#redSkin)"/>')
            + '<ellipse cx="204" cy="108" rx="44" ry="19" transform="rotate(-14 204 108)" fill="url(#sheenG)"/>'
            '<ellipse cx="222" cy="98" rx="5" ry="3" transform="rotate(-14 222 98)" fill="#FFFFFF" fill-opacity="0.55"/>'
            + "".join(face)
            + '<ellipse cx="168" cy="230" rx="22" ry="13" fill="url(#blushG)"/>'
            '<ellipse cx="312" cy="230" rx="22" ry="13" fill="url(#blushG)"/>'
            '<ellipse cx="230" cy="236" rx="3" ry="2.2" fill="#3A0A0E"/><ellipse cx="250" cy="236" rx="3" ry="2.2" fill="#3A0A0E"/>'
            + mouth + '</g>')


def head_three_quarter(look=(6, 8), mood="calm"):
    """Head turned to his left (our right): the face slides right, the far eye narrows and the
    muzzle shows its side. Centred on 240,168 like head_front."""
    lx, ly = look
    eyes = (eye(218, 188, rx=24, ry=29, lx=lx, ly=ly) + eye(296, 186, rx=17, ry=27, lx=lx, ly=ly)) if mood != "happy" \
        else (happy_eye(218, 194) + happy_eye(296, 192, rx=15))
    mouth = ('<path d="M262,250 Q278,258 292,247" fill="none" stroke="#4A0A10" stroke-width="2.8" stroke-linecap="round"/>'
             '<path d="M283,252 L285.4,258.4 L288,251 Z" fill="#FFFBEF" stroke="#4A0A10" stroke-width="1.2" stroke-linejoin="round"/>')
    if mood in ("happy", "excited"):
        mouth = ('<path d="M260,246 Q280,274 298,244 Z" fill="#7A1420" stroke="#4A0A10" stroke-width="2.6" stroke-linejoin="round"/>'
                 '<ellipse cx="280" cy="259" rx="8" ry="4" fill="#FF8F9C"/>')
    return (ink("Ivory", horn(296, 88, 14, length=40) + horn(188, 90, -4, flip=True))
            + horn_shine(188, 90, -4)
            + ink("Red", '<ellipse cx="240" cy="168" rx="110" ry="100" fill="url(#redSkin)"/>'
                         '<ellipse cx="280" cy="236" rx="44" ry="28" fill="url(#redSkin)"/>')
            + '<ellipse cx="196" cy="106" rx="42" ry="18" transform="rotate(-14 196 106)" fill="url(#sheenG)"/>'
            '<ellipse cx="214" cy="96" rx="5" ry="3" transform="rotate(-14 214 96)" fill="#FFFFFF" fill-opacity="0.55"/>'
            + eyes
            + '<ellipse cx="190" cy="230" rx="22" ry="13" fill="url(#blushG)"/>'
            '<ellipse cx="322" cy="228" rx="14" ry="11" fill="url(#blushG)"/>'
            '<ellipse cx="276" cy="236" rx="3" ry="2.2" fill="#3A0A0E"/><ellipse cx="294" cy="235" rx="2.4" ry="2" fill="#3A0A0E"/>'
            + mouth)


def head_profile(look=(10, 6), mood="calm"):
    """Side view facing our right: one eye near the front, the muzzle out ahead, horns swept back
    a little. Centred on 240,168."""
    lx, ly = look
    e = eye(292, 182, rx=18, ry=28, lx=lx, ly=ly) if mood != "happy" else happy_eye(292, 190, rx=16)
    mouth = ('<path d="M318,252 Q334,256 346,246" fill="none" stroke="#4A0A10" stroke-width="2.8" stroke-linecap="round"/>'
             '<path d="M334,253 L336,259 L338.6,252 Z" fill="#FFFBEF" stroke="#4A0A10" stroke-width="1.2" stroke-linejoin="round"/>')
    if mood in ("happy", "excited"):
        mouth = '<path d="M314,244 Q334,270 352,240 Z" fill="#7A1420" stroke="#4A0A10" stroke-width="2.6" stroke-linejoin="round"/>'
    return (ink("Ivory", horn(214, 84, -12, length=40, flip=True))
            + ink("Ivory", horn(262, 80, -8, length=46))
            + horn_shine(262, 80, -8, length=46)
            + ink("Red", '<ellipse cx="236" cy="168" rx="106" ry="100" fill="url(#redSkin)"/>'
                         '<ellipse cx="316" cy="232" rx="48" ry="30" fill="url(#redSkin)"/>')
            + '<ellipse cx="206" cy="104" rx="42" ry="18" transform="rotate(-18 206 104)" fill="url(#sheenG)"/>'
            '<ellipse cx="224" cy="94" rx="5" ry="3" transform="rotate(-18 224 94)" fill="#FFFFFF" fill-opacity="0.55"/>'
            + e
            + '<ellipse cx="300" cy="226" rx="20" ry="12" fill="url(#blushG)"/>'
            '<ellipse cx="354" cy="226" rx="3" ry="2.2" fill="#3A0A0E"/>'
            + mouth)


def head_back():
    """Seen from behind: horns and a round head, the light on the other side of it."""
    return (ink("Ivory", horn(184, 86, -10, flip=True) + horn(296, 86, 10))
            + horn_shine(296, 86, 10)
            + ink("Red", '<ellipse cx="240" cy="168" rx="112" ry="100" fill="url(#redSkin)"/>')
            + '<ellipse cx="272" cy="112" rx="44" ry="19" transform="rotate(14 272 112)" fill="url(#sheenG)"/>'
            '<ellipse cx="240" cy="250" rx="60" ry="14" fill="#7E1220" fill-opacity="0.35" filter="url(#soft)"/>')


def wings(spread=0.0):
    """The stubby wings behind the shoulders; spread lifts them (0 = folded as in the figure)."""
    a = -28 * spread
    w = ('<path d="M180,270 C166,252 146,246 132,252 C126,256 128,264 134,266 C128,272 132,280 140,280 '
         'C140,288 150,292 156,286 C164,290 174,286 178,280 Z" fill="url(#wingG)"/>')
    w2 = ('<path d="M300,270 C314,252 334,246 348,252 C354,256 352,264 346,266 C352,272 348,280 340,280 '
          'C340,288 330,292 324,286 C316,290 306,286 302,280 Z" fill="url(#wingG)"/>')
    k = 1.0 + 0.5 * spread
    return ink("Dark", f'<g transform="translate(0,-8) rotate({a} 178 274) translate(178 274) scale({k}) translate(-178 -274)">{w}</g>'
                       f'<g transform="translate(0,-8) rotate({-a} 302 274) translate(302 274) scale({k}) translate(-302 -274)">{w2}</g>')


def body(belly=True, dx=0):
    """The round body; dx slides the belly patch round towards the way he faces."""
    out = ink("Red", '<ellipse cx="240" cy="320" rx="80" ry="70" fill="url(#redSkin)"/>')
    if belly:
        k = 1 - abs(dx) / 80
        out += (f'<ellipse cx="{240 + dx}" cy="336" rx="{50 * k}" ry="46" fill="url(#bellyG)"/>'
                f'<g transform="translate({240 + dx},0) scale({k},1) translate(-240,0)">'
                '<path d="M206,354 Q240,362 274,354 M212,370 Q240,377 268,370" fill="none" stroke="#E0625E" stroke-width="2" stroke-linecap="round"/></g>')
    return out


def feet(beans=True):
    out = ink("Red", '<ellipse cx="192" cy="376" rx="38" ry="18" fill="url(#redSkin)"/>'
                     '<ellipse cx="288" cy="376" rx="38" ry="18" fill="url(#redSkin)"/>')
    if beans:
        out += ('<g fill="#FF9AA6" stroke="#C9505E" stroke-width="1.2">'
                '<circle cx="174" cy="381" r="4.6"/><circle cx="190" cy="385" r="4.6"/><circle cx="206" cy="381" r="4.6"/>'
                '<circle cx="274" cy="381" r="4.6"/><circle cx="290" cy="385" r="4.6"/><circle cx="306" cy="381" r="4.6"/></g>')
    return out


def tail(d="M288,381 C330,392 380,382 392,350 C398,334 392,318 384,312", puff=(386, 300)):
    px, py = puff
    return (ink("Red", f'<path d="{d}" fill="none" stroke="#D7262E" stroke-width="22" stroke-linecap="round"/>')
            + puffs([(px - 8, py + 12, 12), (px + 10, py + 8, 14), (px, py - 7, 13), (px + 19, py - 10, 10), (px + 12, py - 24, 7)]))


def arm(d):
    return ink("Red", f'<path d="{d}" fill="none" stroke="#D7262E" stroke-width="22" stroke-linecap="round"/>')


def paw(cx, cy, r=18, claws="right"):
    out = ink("Red", f'<ellipse cx="{cx}" cy="{cy}" rx="{r}" ry="{r + 1}" fill="url(#redSkin)"/>')
    s = 1 if claws == "right" else -1
    ln = " ".join(f"M{cx + s * (r - 7)},{cy + dy} l{s * 6},0" for dy in (-9, 0, 9))
    out += (f'<g fill="none" stroke-linecap="round"><path d="{ln}" stroke="#3A0A0E" stroke-width="5.4"/>'
            f'<path d="{ln}" stroke="#F3E6C8" stroke-width="3.2"/></g>')
    return out


# --- props ---------------------------------------------------------------------------------------

def handheld(x, y, w=200, screen="steam", angle=0):
    """A wide handheld seen from the front, centred on x,y, in the RP6's proportions: the screen
    takes the middle, a stick above the d-pad on the left, the face buttons above a stick on the
    right."""
    h = w * 0.42
    sw, sh = w * 0.58, h * 0.8
    gx = w * 0.395                      # centre of each grip's controls
    stick, ring = w * 0.034, w * 0.044
    shell = (f'<rect x="{-w / 2}" y="{-h / 2}" width="{w}" height="{h}" rx="{h * .36}" fill="url(#shellG)" '
             f'stroke="#6B6F78" stroke-width="{max(1.5, w * .011)}"/>')
    face = []
    for sx, sy in ((-gx, -h * .17), (gx, h * .2)):
        face += [f'<circle cx="{sx}" cy="{sy}" r="{ring}" fill="#17181C"/>',
                 f'<circle cx="{sx}" cy="{sy}" r="{stick}" fill="#33363E" stroke="#4E525B" stroke-width="{w * .006}"/>',
                 f'<circle cx="{sx}" cy="{sy}" r="{stick * .55}" fill="#2A2C33"/>']
    arm, thick = w * 0.028, w * 0.015
    dx, dy = -gx, h * .2
    face.append(f'<path d="M{dx - arm},{dy} h{arm * 2} M{dx},{dy - arm} v{arm * 2}" stroke="#5A5E68" '
                f'stroke-width="{thick}" stroke-linecap="round"/>')
    bx, by, gap, br = gx, -h * .17, w * 0.022, w * 0.0105
    for ox, oy, c in ((0, -1, "#F6B83A"), (1, 0, "#D7262E"), (0, 1, "#5FB0E6"), (-1, 0, "#6CCB6C")):
        face.append(f'<circle cx="{bx + ox * gap}" cy="{by + oy * gap}" r="{br}" fill="{c}"/>')
    face += [f'<circle cx="{-w * .33}" cy="{h * .36}" r="{w * .006}" fill="#4E525B"/>',
             f'<circle cx="{w * .33}" cy="{h * .36}" r="{w * .006}" fill="#4E525B"/>']
    scr = [f'<rect x="{-sw / 2}" y="{-sh / 2}" width="{sw}" height="{sh}" rx="{w * .018}" fill="#0B0C10" stroke="#3B3E46" stroke-width="{w * .006}"/>']
    ix, iy, iw, ih = -sw / 2 + w * .012, -sh / 2 + w * .012, sw - w * .024, sh - w * .024
    scr.append(f'<rect x="{ix}" y="{iy}" width="{iw}" height="{ih}" rx="{w * .01}" fill="url(#screenG)"'
               + (' fill-opacity="0.6"' if screen == "blank" else '') + '/>')
    if screen == "progress":
        # an update installing: a download arrow over a bar most of the way across
        cx0 = ix + iw / 2
        scr.append(f'<path d="M{cx0},{iy + ih * .14} v{ih * .3} M{cx0 - iw * .07},{iy + ih * .32} l{iw * .07},{ih * .13} '
                   f'l{iw * .07},{-ih * .13}" stroke="#5FB0E6" stroke-width="{w * .02}" fill="none" '
                   'stroke-linecap="round" stroke-linejoin="round"/>')
        scr.append(f'<rect x="{ix + iw * .12}" y="{iy + ih * .64}" width="{iw * .76}" height="{ih * .12}" rx="{ih * .06}" fill="#2E3446"/>'
                   f'<rect x="{ix + iw * .12}" y="{iy + ih * .64}" width="{iw * .52}" height="{ih * .12}" rx="{ih * .06}" fill="#5FB0E6"/>')
    elif screen == "warn":
        cx0, cy0, t = ix + iw / 2, iy + ih * .52, ih * .34
        scr.append(f'<path d="M{cx0},{cy0 - t} L{cx0 + t * 1.1},{cy0 + t * .8} L{cx0 - t * 1.1},{cy0 + t * .8} Z" '
                   f'fill="#F6B83A" stroke="#F6B83A" stroke-width="{w * .02}" stroke-linejoin="round"/>'
                   f'<path d="M{cx0},{cy0 - t * .45} v{t * .62}" stroke="#2A1A05" stroke-width="{w * .018}" stroke-linecap="round"/>'
                   f'<circle cx="{cx0}" cy="{cy0 + t * .5}" r="{w * .011}" fill="#2A1A05"/>')
    elif screen == "steam":
        tw = (iw - w * .03) / 4
        for i in range(4):
            scr.append(f'<rect x="{ix + w * .009 + i * (tw + w * .004)}" y="{iy + ih * .38}" width="{tw}" height="{ih * .44}" '
                       f'rx="{w * .006}" fill="{("#D7262E", "#3F6FB5", "#E0A23A", "#5BA36A")[i]}" fill-opacity="0.85"/>')
        scr.append(f'<rect x="{ix + w * .009}" y="{iy + ih * .12}" width="{iw * .32}" height="{ih * .09}" rx="{w * .004}" fill="#FFFFFF" fill-opacity="0.5"/>')
    scr.append(f'<path d="M{ix},{iy} L{ix + iw * .35},{iy} L{ix},{iy + ih * .55} Z" fill="#FFFFFF" fill-opacity="0.07"/>')
    return (f'<g transform="translate({x},{y}) rotate({angle})">'
            + ink("Silver", shell) + "".join(face) + "".join(scr) + '</g>')


def clamshell(x, y, w=150):
    """A flip handheld, opened: screen half on top, sticks, d-pad and face buttons below."""
    h = w * 0.62
    lo = h * 0.8
    st, br = w * 0.05, w * 0.016
    return (f'<g transform="translate({x},{y})">'
            + ink("Silver", f'<rect x="{-w / 2}" y="{-h}" width="{w}" height="{h}" rx="{w * .1}" fill="url(#shellG)" stroke="#6B6F78" stroke-width="2.5"/>'
                            f'<rect x="{-w / 2}" y="4" width="{w}" height="{lo}" rx="{w * .1}" fill="url(#shellG)" stroke="#6B6F78" stroke-width="2.5"/>')
            + f'<rect x="{-w * .41}" y="{-h * .88}" width="{w * .82}" height="{h * .76}" rx="5" fill="#0B0C10"/>'
            f'<rect x="{-w * .38}" y="{-h * .84}" width="{w * .76}" height="{h * .68}" rx="4" fill="url(#screenG)"/>'
            f'<path d="M{-w * .34},{lo * .32} h{w * .1} M{-w * .29},{lo * .32 - w * .05} v{w * .1}" stroke="#4E525B" stroke-width="{w * .03}" stroke-linecap="round"/>'
            + "".join(f'<circle cx="{w * .29 + ox * w * .04}" cy="{lo * .32 + oy * w * .04}" r="{br}" fill="{c}"/>'
                      for ox, oy, c in ((0, -1, "#F6B83A"), (1, 0, "#D7262E"), (0, 1, "#5FB0E6"), (-1, 0, "#6CCB6C")))
            + f'<circle cx="{-w * .13}" cy="{lo * .66}" r="{st}" fill="#33363E" stroke="#4E525B" stroke-width="1.5"/>'
            f'<circle cx="{w * .13}" cy="{lo * .66}" r="{st}" fill="#33363E" stroke="#4E525B" stroke-width="1.5"/>'
            '</g>')


def dualscreen(x, y, w=160):
    """A two-screen handheld, opened: the main screen on top, a smaller one between the controls."""
    h = w * 0.58
    st, br = w * 0.045, w * 0.014
    return (f'<g transform="translate({x},{y})">'
            + ink("Silver", f'<rect x="{-w / 2}" y="{-h - 2}" width="{w}" height="{h}" rx="{w * .09}" fill="url(#shellG)" stroke="#6B6F78" stroke-width="2.5"/>'
                            f'<rect x="{-w / 2}" y="4" width="{w}" height="{h}" rx="{w * .09}" fill="url(#shellG)" stroke="#6B6F78" stroke-width="2.5"/>')
            + f'<rect x="{-w * .38}" y="{-h * .9}" width="{w * .76}" height="{h * .78}" rx="5" fill="url(#screenG)"/>'
            f'<rect x="{-w * .22}" y="{h * .16}" width="{w * .44}" height="{h * .64}" rx="4" fill="url(#screenG)" fill-opacity="0.8"/>'
            f'<circle cx="{-w * .37}" cy="{h * .3}" r="{st}" fill="#33363E" stroke="#4E525B" stroke-width="1.5"/>'
            f'<path d="M{-w * .41},{h * .62} h{w * .08} M{-w * .37},{h * .62 - w * .04} v{w * .08}" stroke="#4E525B" stroke-width="{w * .025}" stroke-linecap="round"/>'
            + "".join(f'<circle cx="{w * .37 + ox * w * .034}" cy="{h * .3 + oy * w * .034}" r="{br}" fill="{c}"/>'
                      for ox, oy, c in ((0, -1, "#F6B83A"), (1, 0, "#D7262E"), (0, 1, "#5FB0E6"), (-1, 0, "#6CCB6C")))
            + f'<circle cx="{w * .37}" cy="{h * .62}" r="{st}" fill="#33363E" stroke="#4E525B" stroke-width="1.5"/>'
            '</g>')


def sd_card(x, y, s=1.0, angle=0):
    """A microSD card: notched shape, gold contacts, a red label band."""
    d = "M-30,-40 L18,-40 L30,-28 L30,40 L-30,40 L-30,4 L-24,-2 L-24,-12 L-30,-18 Z"
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            + ink("Silver", f'<path d="{d}" fill="#2B2D34" stroke="#6B6F78" stroke-width="2.5"/>')
            + '<rect x="-22" y="6" width="46" height="28" rx="4" fill="#D7262E"/>'
            '<path d="M-22,14 h46" stroke="#FFFFFF" stroke-opacity="0.35" stroke-width="3"/>'
            + "".join(f'<rect x="{-20 + i * 7}" y="-34" width="4.5" height="13" rx="1.5" fill="#E8B84A"/>' for i in range(7))
            + '</g>')


def cartridge(x, y, s=1.0, angle=0, color="#5B5F68", label="#D7262E"):
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            + ink("Silver", f'<path d="M-34,-40 L34,-40 L34,34 L28,40 L-34,40 Z" fill="{color}" stroke="#2A2C31" stroke-width="2"/>')
            + f'<rect x="-26" y="-30" width="52" height="40" rx="4" fill="{label}"/>'
            '<rect x="-20" y="-24" width="30" height="5" rx="2" fill="#FFFFFF" fill-opacity="0.6"/>'
            '<circle cx="8" cy="-4" r="9" fill="#FFFFFF" fill-opacity="0.25"/>'
            + "".join(f'<rect x="{-24 + i * 9}" y="20" width="6" height="12" rx="1" fill="#3A3D44"/>' for i in range(6))
            + '</g>')


def disc(x, y, r=40):
    return (f'<g transform="translate({x},{y})">'
            + ink("Silver", f'<circle r="{r}" fill="url(#discG)"/>')
            + f'<circle r="{r * .28}" fill="#1B1C21" stroke="#9DA2AA" stroke-width="2"/>'
            f'<circle r="{r * .1}" fill="#202228"/>'
            f'<path d="M{-r * .2},{-r * .85} A{r * .88},{r * .88} 0 0 1 {r * .78},{-r * .3}" stroke="#FFFFFF" stroke-opacity="0.6" stroke-width="4" fill="none" stroke-linecap="round"/>'
            '</g>')


def gear(x, y, r=40, teeth=10, color="#9DA2AA", angle=0):
    pts = []
    for i in range(teeth * 2):
        a = math.pi * 2 * i / (teeth * 2)
        rr = r if i % 2 == 0 else r * 0.8
        for da in (-0.1, 0.1):
            pts.append(f"{rr * math.cos(a + da):.1f},{rr * math.sin(a + da):.1f}")
    return (f'<g transform="translate({x},{y}) rotate({angle})">'
            + ink("Silver", f'<polygon points="{" ".join(pts)}" fill="{color}"/>')
            + f'<circle r="{r * .32}" fill="#202228" stroke="#55585F" stroke-width="2"/></g>')


def wrench(x, y, s=1.0, angle=0):
    """A combination spanner: open jaw at the top, ring at the bottom, a flat handle between."""
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            '<mask id="wrenchJaw" maskUnits="userSpaceOnUse" x="-40" y="-90" width="80" height="180">'
            '<rect x="-40" y="-90" width="80" height="180" fill="#FFFFFF"/>'
            '<rect x="-6.5" y="-80" width="13" height="26" rx="2" fill="#000000"/>'
            '<circle cx="0" cy="48" r="6.5" fill="#000000"/></mask>'
            + ink("Silver", '<g mask="url(#wrenchJaw)"><circle cx="0" cy="-50" r="17" fill="url(#steelG)"/>'
                            '<rect x="-7" y="-46" width="14" height="92" rx="5" fill="url(#steelG)"/>'
                            '<circle cx="0" cy="48" r="13" fill="url(#steelG)"/></g>')
            + '<rect x="-2.5" y="-30" width="5" height="62" rx="2.5" fill="#FFFFFF" fill-opacity="0.45"/></g>')


def hardhat(x, y, s=1.0, angle=0):
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            + ink("Ivory", '<path d="M-78,6 C-78,-56 78,-56 78,6 Z" fill="#F2B632"/>'
                           '<rect x="-96" y="0" width="192" height="18" rx="9" fill="#E0A21E"/>')
            + '<path d="M-8,-46 L8,-46 L10,0 L-10,0 Z" fill="#FFD36B"/>'
            '<path d="M-54,-6 C-48,-22 -36,-31 -20,-35" stroke="#FFFFFF" stroke-opacity="0.6" stroke-width="5" fill="none" stroke-linecap="round"/>'
            '</g>')


def bug(x, y, s=1.0):
    """A small round beetle, the software kind."""
    return (f'<g transform="translate({x},{y}) scale({s})">'
            '<g stroke="#1C1D21" stroke-width="4" stroke-linecap="round">'
            '<path d="M-18,-4 l-14,-8 M-20,6 l-16,0 M-18,16 l-14,8 M18,-4 l14,-8 M20,6 l16,0 M18,16 l14,8 M-8,-22 l-8,-14 M8,-22 l8,-14"/></g>'
            + ink("Dark", '<ellipse cy="6" rx="24" ry="26" fill="#5FB0E6"/><circle cy="-18" r="12" fill="#2B2D34"/>')
            + '<path d="M0,-18 V30" stroke="#1C1D21" stroke-width="2.5"/>'
            '<circle cx="-10" cy="2" r="4" fill="#1C1D21"/><circle cx="10" cy="14" r="4" fill="#1C1D21"/><circle cx="-8" cy="20" r="3" fill="#1C1D21"/>'
            '<circle cx="-4" cy="-20" r="2.5" fill="#FFFFFF"/><circle cx="4" cy="-20" r="2.5" fill="#FFFFFF"/>'
            '</g>')


def stopwatch(x, y, s=1.0, angle=0):
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            + ink("Silver", '<rect x="-8" y="-60" width="16" height="14" rx="3" fill="url(#steelG)"/>'
                            '<rect x="-18" y="-70" width="36" height="12" rx="5" fill="url(#steelG)"/>'
                            '<circle r="48" fill="url(#steelG)"/>')
            + '<circle r="38" fill="#FBFBF7"/>'
            + "".join(f'<path d="M0,-36 v7" stroke="#2B2D34" stroke-width="3" transform="rotate({a})"/>' for a in range(0, 360, 30))
            + '<path d="M0,0 L18,-22" stroke="#D7262E" stroke-width="4.5" stroke-linecap="round"/>'
            '<circle r="5" fill="#2B2D34"/></g>')


def bars(x, y, heights, w=26, gap=12):
    out = []
    for i, h in enumerate(heights):
        out.append(f'<rect x="{x + i * (w + gap)}" y="{y - h}" width="{w}" height="{h}" rx="5" '
                   f'fill="{"#D7262E" if i == len(heights) - 1 else "#5B6070"}"/>')
    return ink("Dark", "".join(out))


def cursor(x, y, s=1.0, angle=0):
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            + ink("Silver", '<path d="M0,0 L0,92 L22,72 L38,108 L54,100 L38,66 L66,64 Z" fill="#FBFBF7"/>')
            + '</g>')


def window(x, y, w, h, accent="#D7262E", tiles=False):
    """A desktop window: title bar with its buttons, then lines of text, or a grid of app tiles."""
    out = (ink("Silver", f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="#2B2D34" stroke="#55585F" stroke-width="2"/>')
           + f'<rect x="{x}" y="{y}" width="{w}" height="22" rx="10" fill="#3B3E46"/>'
           f'<rect x="{x}" y="{y + 12}" width="{w}" height="10" fill="#3B3E46"/>'
           f'<circle cx="{x + w - 16}" cy="{y + 11}" r="5" fill="{accent}"/>'
           f'<circle cx="{x + w - 32}" cy="{y + 11}" r="5" fill="#5B6070"/>'
           f'<rect x="{x + 12}" y="{y + 8}" width="{w * .3:.0f}" height="6" rx="3" fill="#5B6070"/>')
    if tiles:
        colors = ("#D7262E", "#3F6FB5", "#E0A23A", "#5BA36A", "#8A5BC4", "#5FB0E6")
        size, gap = 40, 14
        cols = int((w - 28 + gap) / (size + gap))
        for i in range(cols * 2):
            tx, ty = x + 16 + (i % cols) * (size + gap), y + 36 + (i // cols) * (size + gap + 8)
            out += (f'<rect x="{tx}" y="{ty}" width="{size}" height="{size}" rx="10" fill="{colors[i % len(colors)]}" fill-opacity="0.9"/>'
                    f'<rect x="{tx + 6}" y="{ty + 5}" width="{size - 12}" height="8" rx="4" fill="#FFFFFF" fill-opacity="0.25"/>'
                    f'<rect x="{tx + 4}" y="{ty + size + 4}" width="{size - 8}" height="4" rx="2" fill="#5B6070"/>')
        return out
    return out + "".join(f'<rect x="{x + 14}" y="{y + 36 + i * 18}" width="{(w - 28) * (0.9 - 0.2 * (i % 3)):.0f}" height="8" rx="4" fill="#5B6070"/>'
                         for i in range(max(1, int((h - 44) / 18))))


def panel(x, y, w=220, h=210):
    """Governor's quick access panel, as sliders and toggles."""
    out = [ink("Silver", f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="16" fill="#23252C" stroke="#4A4E57" stroke-width="2"/>'),
           f'<rect x="{x + 18}" y="{y + 18}" width="{w * .45}" height="10" rx="5" fill="#D7262E"/>']
    for i, f in enumerate((0.7, 0.35, 0.55)):
        yy = y + 52 + i * 40
        out += [f'<rect x="{x + 18}" y="{yy}" width="{w - 36}" height="8" rx="4" fill="#3E424C"/>',
                f'<rect x="{x + 18}" y="{yy}" width="{(w - 36) * f}" height="8" rx="4" fill="#5FB0E6"/>',
                f'<circle cx="{x + 18 + (w - 36) * f}" cy="{yy + 4}" r="11" fill="#FBFBF7" stroke="#1C1D21" stroke-width="2"/>']
    for i, on in enumerate((True, False)):
        yy = y + h - 52 + i * 0
        xx = x + 18 + i * (w / 2 - 10)
        out += [f'<rect x="{xx}" y="{yy}" width="56" height="28" rx="14" fill="{"#D7262E" if on else "#3E424C"}"/>',
                f'<circle cx="{xx + (42 if on else 14)}" cy="{yy + 14}" r="11" fill="#FBFBF7"/>']
    return "".join(out)


def check(x, y, r=26):
    return (ink("Dark", f'<circle cx="{x}" cy="{y}" r="{r}" fill="#5BA36A"/>')
            + f'<path d="M{x - r * .45},{y} L{x - r * .1},{y + r * .38} L{x + r * .5},{y - r * .35}" fill="none" stroke="#FFFFFF" stroke-width="{r * .22}" stroke-linecap="round" stroke-linejoin="round"/>')


def box(x, y, s=1.0, angle=0):
    """A package: a parcel with tape and a red Steamling tag."""
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            + ink("Dark", '<rect x="-40" y="-34" width="80" height="68" rx="6" fill="#C9935A"/>')
            + '<rect x="-40" y="-34" width="80" height="16" rx="6" fill="#DDA96D"/>'
            '<rect x="-8" y="-34" width="16" height="68" fill="#E8C690" fill-opacity="0.8"/>'
            '<rect x="14" y="4" width="18" height="12" rx="2" fill="#D7262E"/></g>')


def star(x, y, r=10, color="#FFE7A0"):
    return (f'<path filter="url(#starGlow)" d="M{x},{y - r} Q{x + r * .18},{y - r * .18} {x + r},{y} Q{x + r * .18},{y + r * .18} {x},{y + r} '
            f'Q{x - r * .18},{y + r * .18} {x - r},{y} Q{x - r * .18},{y - r * .18} {x},{y - r} Z" fill="{color}"/>')


def heart(x, y, s=1.0, color="#FF8FA3"):
    return (f'<path transform="translate({x},{y}) scale({s})" d="M0,10 C-14,0 -18,-10 -10,-15 C-5,-18 0,-14 0,-10 '
            f'C0,-14 5,-18 10,-15 C18,-10 14,0 0,10 Z" fill="{color}"/>')


EXTRA_DEFS = (
    '<linearGradient id="screenG" x1="0" y1="0" x2="1" y2="1">'
    '<stop offset="0" stop-color="#2B3550"/><stop offset="1" stop-color="#151A27"/></linearGradient>'
    '<radialGradient id="discG" cx="0.4" cy="0.35" r="0.7">'
    '<stop offset="0" stop-color="#F2F4F7"/><stop offset="0.45" stop-color="#C9D6E8"/>'
    '<stop offset="0.7" stop-color="#E8D2F0"/><stop offset="1" stop-color="#9DA2AA"/></radialGradient>'
    '<linearGradient id="field" x1="0" y1="0" x2="0" y2="1">'
    '<stop offset="0" stop-color="#25272E"/><stop offset="1" stop-color="#17181C"/></linearGradient>'
    '<radialGradient id="spot" cx="0.5" cy="0.5" r="0.5">'
    '<stop offset="0" stop-color="#D7262E" stop-opacity="0.28"/><stop offset="1" stop-color="#D7262E" stop-opacity="0"/></radialGradient>'
    '<linearGradient id="iceG" x1="0" y1="0" x2="0" y2="1">'
    '<stop offset="0" stop-color="#E4F4FF"/><stop offset="1" stop-color="#9CC9E8"/></linearGradient>'
    '<linearGradient id="floor" x1="0" y1="0" x2="0" y2="1">'
    '<stop offset="0" stop-color="#000000" stop-opacity="0"/><stop offset="1" stop-color="#000000" stop-opacity="0.34"/></linearGradient>'
    '<radialGradient id="vignette" cx="0.5" cy="0.45" r="0.75">'
    '<stop offset="0.55" stop-color="#000000" stop-opacity="0"/><stop offset="1" stop-color="#000000" stop-opacity="0.45"/></radialGradient>'
    '<linearGradient id="topLight" x1="0" y1="0" x2="0" y2="1">'
    '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.07"/><stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient>'
    '<filter id="groundBlur" x="-50%" y="-200%" width="200%" height="500%"><feGaussianBlur stdDeviation="6"/></filter>'
    '<filter id="starGlow" x="-100%" y="-100%" width="300%" height="300%"><feGaussianBlur stdDeviation="2.2" result="b"/>'
    '<feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>'
    '<clipPath id="card"><rect width="1200" height="300" rx="22"/></clipPath>'
    '<radialGradient id="spotBlue" cx="0.5" cy="0.5" r="0.5">'
    '<stop offset="0" stop-color="#5FB0E6" stop-opacity="0.22"/><stop offset="1" stop-color="#5FB0E6" stop-opacity="0"/></radialGradient>'
)


def book(x, y, s=1.0, angle=0):
    """An open book seen from the reader's side: two pages, lines of text, a red ribbon."""
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            + ink("Dark", '<path d="M-96,-40 C-60,-52 -20,-50 0,-36 C20,-50 60,-52 96,-40 L96,40 C60,28 20,30 0,44 '
                          'C-20,30 -60,28 -96,40 Z" fill="#7E1220"/>')
            + '<path d="M-88,-38 C-56,-48 -20,-46 -2,-32 L-2,38 C-20,26 -56,24 -88,32 Z" fill="#FBFBF7"/>'
            '<path d="M88,-38 C56,-48 20,-46 2,-32 L2,38 C20,26 56,24 88,32 Z" fill="#F0EEE6"/>'
            + "".join(f'<path d="M-78,{-26 + i * 11} C-56,{-33 + i * 11} -30,{-32 + i * 11} -12,{-22 + i * 11}" '
                      'stroke="#9DA2AA" stroke-width="3" fill="none" stroke-linecap="round"/>' for i in range(5))
            + "".join(f'<path d="M12,{-22 + i * 11} C30,{-32 + i * 11} 56,{-33 + i * 11} 78,{-26 + i * 11}" '
                      'stroke="#9DA2AA" stroke-width="3" fill="none" stroke-linecap="round"/>' for i in range(4))
            + '<path d="M30,-44 L30,58 L38,50 L46,58 L46,-46" fill="#D7262E"/></g>')

def ice_block(x, y, w=120, h=70):
    """A block of ice with a bevelled top: the frozen base."""
    return (ink("Steam", f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="url(#iceG)"/>')
            + f'<rect x="{x + 6}" y="{y + 6}" width="{w - 12}" height="{h * .28}" rx="7" fill="#FFFFFF" fill-opacity="0.35"/>'
            f'<path d="M{x + w * .18},{y + h * .55} l{w * .14},{-h * .2} M{x + w * .62},{y + h * .78} l{w * .2},{-h * .26}" '
            'stroke="#FFFFFF" stroke-opacity="0.6" stroke-width="3" stroke-linecap="round"/>')


def snowflake(x, y, r=12, color="#CFE9FF"):
    arms = "".join(f'<path d="M0,0 L0,{-r} M0,{-r * .55} l{-r * .28},{-r * .25} M0,{-r * .55} l{r * .28},{-r * .25}" '
                   f'transform="rotate({a})"/>' for a in range(0, 360, 60))
    return (f'<g transform="translate({x},{y})" stroke="{color}" stroke-width="{max(1.6, r * .16)}" '
            f'stroke-linecap="round" fill="none">{arms}</g>')


def seal(x, y, s=1.0):
    """A wax seal with a key: every package is signed."""
    return (f'<g transform="translate({x},{y}) scale({s})">'
            + ink("Red", '<circle r="34" fill="url(#redSkin)"/>')
            + '<circle r="24" fill="none" stroke="#7E1220" stroke-width="3"/>'
            '<circle cx="-6" cy="-6" r="8" fill="none" stroke="#FFE7A0" stroke-width="4"/>'
            '<path d="M0,0 L14,14 M8,8 l-5,5 M12,12 l-5,5" stroke="#FFE7A0" stroke-width="4" stroke-linecap="round"/></g>')


def parachute(x, y, s=1.0, angle=0):
    """A parcel floating down under a striped canopy: an update on its way."""
    stripes = "".join(
        f'<path d="M0,-96 L{a},-44 L{b},-44 Z" fill="{c}"/>'
        for a, b, c in ((-70, -42, "#D7262E"), (-42, -14, "#FBFBF7"), (-14, 14, "#D7262E"), (14, 42, "#FBFBF7"), (42, 70, "#D7262E")))
    return (f'<g transform="translate({x},{y}) rotate({angle}) scale({s})">'
            '<path d="M-68,-46 L-18,6 M68,-46 L18,6 M-24,-44 L-8,6 M24,-44 L8,6" stroke="#C9CDD4" stroke-width="2"/>'
            + ink("Steam", '<clipPath id="canopy"><path d="M-70,-44 C-70,-120 70,-120 70,-44 Q56,-52 42,-44 Q28,-52 14,-44 '
                           'Q0,-52 -14,-44 Q-28,-52 -42,-44 Q-56,-52 -70,-44 Z"/></clipPath>'
                           f'<g clip-path="url(#canopy)">{stripes}<rect x="-70" y="-100" width="140" height="60" fill="none"/></g>')
            + '<path d="M-48,-62 C-40,-80 -22,-90 -2,-92" stroke="#FFFFFF" stroke-opacity="0.55" stroke-width="5" fill="none" stroke-linecap="round"/>'
            + box(0, 40, s=0.8) + '</g>')


def closed_book(x, y, w=150, h=26, color="#7E1220", band="#E0A23A", angle=0):
    """A book lying flat, seen side on: cover, pages and a band on the spine."""
    return (f'<g transform="translate({x},{y}) rotate({angle})">'
            + ink("Dark", f'<rect x="{-w / 2}" y="{-h / 2}" width="{w}" height="{h}" rx="5" fill="{color}"/>')
            + f'<rect x="{-w / 2 + 10}" y="{-h / 2 + 5}" width="{w - 14}" height="{h - 10}" rx="2" fill="#F0EEE6"/>'
            f'<path d="M{-w / 2 + 14},{-h / 2 + 9} h{w - 22} M{-w / 2 + 14},{h / 2 - 9} h{w - 22}" stroke="#C9C4B5" stroke-width="1.5"/>'
            f'<rect x="{-w / 2 + 20}" y="{-h / 2}" width="10" height="{h}" fill="{band}"/>'
            '</g>')


def checklist(x, y, w=230, rows=(True, True, False, True)):
    """A card of results: green ticks, and one red cross to look into."""
    h = 34 + len(rows) * 34
    out = [ink("Silver", f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="14" fill="#23252C" stroke="#4A4E57" stroke-width="2"/>'),
           f'<rect x="{x + 18}" y="{y + 16}" width="{w * .4}" height="9" rx="4.5" fill="#5B6070"/>']
    for i, ok in enumerate(rows):
        cy = y + 50 + i * 34
        if ok:
            out.append(f'<circle cx="{x + 30}" cy="{cy}" r="11" fill="#5BA36A"/>'
                       f'<path d="M{x + 24},{cy} l4,5 l8,-9" stroke="#FFFFFF" stroke-width="3" fill="none" stroke-linecap="round" stroke-linejoin="round"/>')
        else:
            out.append(f'<circle cx="{x + 30}" cy="{cy}" r="11" fill="#D7262E"/>'
                       f'<path d="M{x + 25},{cy - 5} l10,10 M{x + 35},{cy - 5} l-10,10" stroke="#FFFFFF" stroke-width="3" stroke-linecap="round"/>')
        out.append(f'<rect x="{x + 52}" y="{cy - 4}" width="{(w - 74) * (0.9 - 0.15 * (i % 3))}" height="8" rx="4" '
                   f'fill="{"#5B6070" if ok else "#E0808A"}"/>')
    return "".join(out)


# --- banners --------------------------------------------------------------------------------------

def at(x, y, s, inner):
    """Place figure-space markup so that figure point (240, 224) lands on x,y."""
    return f'<g transform="translate({x},{y}) scale({s}) translate(-240,-224)">{inner}</g>'


def field(glow_x=300, props_x=840):
    """The backdrop every banner shares: the dark field, a warm glow behind the steamling and a
    cool one behind the props, the same faint specks, and a floor that darkens towards the
    bottom so things have somewhere to stand."""
    return ('<rect width="1200" height="300" fill="url(#field)"/>'
            f'<ellipse cx="{glow_x}" cy="175" rx="290" ry="210" fill="url(#spot)"/>'
            f'<ellipse cx="{props_x}" cy="150" rx="340" ry="210" fill="url(#spotBlue)"/>'
            '<rect y="196" width="1200" height="104" fill="url(#floor)"/>'
            + "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#FFFFFF" fill-opacity="{o}"/>'
                      for x, y, r, o in ((80, 40, 2, .25), (1130, 60, 2.5, .2), (640, 30, 1.6, .2), (980, 268, 2, .12),
                                         (520, 274, 1.6, .12), (1060, 140, 1.4, .18), (170, 254, 1.8, .12))))


def frame(content):
    """Clip a banner to a rounded card and finish it: a little light from above and a vignette
    that keeps the eye in the middle. The corners read as a card on GitHub's light and dark
    themes alike."""
    return (f'<g clip-path="url(#card)">{content}'
            '<rect width="1200" height="300" fill="url(#topLight)"/>'
            '<rect width="1200" height="300" fill="url(#vignette)"/></g>'
            '<rect x="0.75" y="0.75" width="1198.5" height="298.5" rx="21.5" fill="none" '
            'stroke="#FFFFFF" stroke-opacity="0.08" stroke-width="1.5"/>')


def ground(cx=240, cy=398, rx=118, opacity=0.5):
    """A soft contact shadow, in figure space under his feet or in banner space under a prop."""
    return (f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{rx * .14:.1f}" fill="#000000" '
            f'fill-opacity="{opacity}" filter="url(#groundBlur)"/>')


# --- dragons in poses -------------------------------------------------------------------------

def sitting_three_quarter(arms, look=(8, 6), mood="calm"):
    """Sitting, turned a little to his left (our right); `arms` is markup for both arms and
    whatever they hold, drawn over the belly."""
    return (ground() + tail("M262,384 C226,402 168,398 146,372 C132,354 136,334 146,324", puff=(150, 300))
            + wings(0.15)
            + body() + feet()
            + arms
            + head_three_quarter(look=look, mood=mood))


def install():
    """Getting started: three-quarter view, holding out a microSD card for an RP6."""
    dragon = sitting_three_quarter(
        arm("M180,288 C168,296 162,304 160,312") + arm("M300,290 C330,288 352,272 366,256")
        + paw(158, 316) + sd_card(398, 222, s=0.9, angle=18) + paw(370, 254, claws="left"),
        look=(12, 10))
    scene = (handheld(800, 186, w=320, screen="steam", angle=-3)
             + '<path d="M610,150 q22,-16 44,-6" stroke="#FBFBF7" stroke-opacity="0.45" stroke-width="5" fill="none" stroke-linecap="round"/>'
             + '<path d="M612,176 q20,-8 36,0" stroke="#FBFBF7" stroke-opacity="0.3" stroke-width="5" fill="none" stroke-linecap="round"/>'
             + check(946, 112, r=24) + star(1060, 70, 9) + star(1100, 220, 6) + star(600, 250, 6))
    return field(400) + at(380, 158, 0.72, dragon) + scene


def devices():
    """Devices: turned towards a shelf of different handhelds, excited, pointing out the one he
    wants to try next."""
    dragon = sitting_three_quarter(
        arm("M180,288 C168,296 162,304 160,312") + arm("M300,290 C334,284 358,266 372,246")
        + paw(158, 316) + paw(376, 242, claws="left"),
        look=(16, 2), mood="excited")
    shelf = ('<rect x="470" y="232" width="710" height="16" rx="8" fill="#3B3E46"/>'
             '<rect x="470" y="246" width="710" height="10" rx="5" fill="#1C1D21"/>')
    scene = (shelf + handheld(590, 190, w=200, angle=0) + clamshell(790, 200, w=130)
             + dualscreen(960, 168, w=140) + handheld(1104, 196, w=140, screen="blank", angle=0)
             + star(560, 70, 8) + star(860, 60, 10) + star(1130, 90, 7))
    return field(330) + scene + at(320, 160, 0.72, dragon)


def updating():
    """Updates and rollback: reaching up to catch an update parcel as it floats down on its
    parachute, while the handheld beside him installs the last one."""
    dragon = sitting_three_quarter(
        arm("M300,290 C328,276 346,252 354,226") + arm("M180,288 C160,272 146,250 140,226")
        + paw(356, 220, claws="left") + paw(138, 220),
        look=(14, -12), mood="excited")
    trail = "".join(f'<circle cx="{x}" cy="{y}" r="3" fill="#FBFBF7" fill-opacity="{o}"/>'
                    for x, y, o in ((700, 30, .25), (676, 42, .3), (652, 50, .35), (628, 54, .4)))
    scene = (trail + parachute(560, 112, s=0.82, angle=-8)
             + handheld(930, 176, w=300, screen="progress", angle=-3)
             + star(1110, 70, 10) + star(1010, 52, 8) + star(760, 250, 6) + star(1150, 236, 7))
    return field(380) + at(360, 166, 0.72, dragon) + scene


def governor():
    """Governor: peeking up over the bottom edge at the quick access panel above him."""
    head = head_front(look=(8, -10))
    paws = paw(116, 258) + paw(364, 258, claws="left")
    scene = panel(620, 40, w=250, h=220) + gear(980, 110, r=46, angle=8) + gear(1056, 186, r=30, color="#5B6070")
    edge = '<rect x="0" y="276" width="1200" height="24" fill="#17181C"/><rect x="0" y="276" width="1200" height="3" fill="#3B3E46"/>'
    return field(360) + scene + at(360, 250, 0.8, head) + edge + at(360, 250, 0.8, paws)


def emulation():
    """Games and emulation: lying on his belly, feet kicking in the air, playing."""
    feet_up = ink("Red", '<path d="M396,276 C392,252 400,232 412,222" fill="none" stroke="#D7262E" stroke-width="30" stroke-linecap="round"/>'
                           '<path d="M440,282 C448,262 462,250 476,246" fill="none" stroke="#D7262E" stroke-width="30" stroke-linecap="round"/>'
                           '<ellipse cx="418" cy="208" rx="36" ry="19" transform="rotate(-24 418 208)" fill="url(#redSkin)"/>'
                           '<ellipse cx="486" cy="238" rx="36" ry="19" transform="rotate(-6 486 238)" fill="url(#redSkin)"/>')
    beans = ('<g fill="#FF9AA6" stroke="#C9505E" stroke-width="1.2">'
             '<circle cx="400" cy="208" r="4.6"/><circle cx="416" cy="198" r="4.6"/><circle cx="432" cy="190" r="4.6"/>'
             '<circle cx="470" cy="236" r="4.6"/><circle cx="487" cy="231" r="4.6"/><circle cx="504" cy="228" r="4.6"/></g>')
    dragon = (ground(330, 352, 200, 0.45) + tail("M462,306 C512,312 548,296 556,268 C560,250 552,236 542,230", puff=(544, 208))
              + feet_up + beans
              + ink("Red", '<ellipse cx="340" cy="306" rx="130" ry="50" fill="url(#redSkin)"/>')
              + ink("Dark", '<path d="M330,262 C340,236 366,228 384,236 C376,246 378,256 386,260 Z" fill="url(#wingG)"/>')
              + f'<g transform="translate(-20,34)">{head_front(look=(-2, 12), mood="excited")}</g>'
              + paw(150, 322) + paw(306, 326, claws="left")
              + handheld(228, 334, w=170, angle=0))
    scene = (ground(960, 262, 210, 0.4) + cartridge(800, 170, s=1.0, angle=-12) + cartridge(900, 190, s=0.9, angle=10, label="#5FB0E6")
             + disc(1024, 156, r=52) + cartridge(1120, 204, s=0.75, angle=-6, label="#E0A23A")
             + star(710, 80, 9) + star(960, 60, 7))
    return field(380) + at(330, 146, 0.72, dragon) + scene


def apps():
    """Apps and desktop: three-quarter, pointing up at the windows he has open."""
    dragon = sitting_three_quarter(
        arm("M180,288 C168,296 162,304 160,312") + arm("M300,290 C334,282 356,258 368,236")
        + paw(158, 316) + paw(372, 232, claws="left"),
        look=(12, -6), mood="calm")
    scene = (window(640, 46, 270, 160) + window(830, 104, 280, 156, accent="#5FB0E6", tiles=True)
             + cursor(760, 150, s=0.9, angle=-8))
    return field(400) + scene + at(380, 160, 0.72, dragon)


def troubleshooting():
    """Known issues: in profile, leaning in with a magnifying glass over a little bug, the bug
    big in the lens; a results card and a warning on a handheld behind."""
    dragon = (ground(230, 398, 120) + tail("M180,370 C130,388 96,372 92,340 C90,320 100,306 112,300", puff=(110, 276))
              + arm("M292,306 C318,314 340,318 358,318")
              + wings(0.1) + body(dx=26) + feet()
              + head_profile(look=(16, 10)))
    lx, ly, lr = 566, 190, 46
    lens = (f'<clipPath id="lensView"><circle cx="{lx}" cy="{ly}" r="{lr - 4}"/></clipPath>'
            f'<circle cx="{lx}" cy="{ly}" r="{lr - 4}" fill="#2A3042"/>'
            f'<g clip-path="url(#lensView)">{bug(lx, ly + 6, s=1.2)}</g>'
            f'<circle cx="{lx}" cy="{ly}" r="{lr - 4}" fill="#A6E4FF" fill-opacity="0.14"/>'
            + ink("Silver", f'<circle cx="{lx}" cy="{ly}" r="{lr}" fill="none" stroke="url(#steelG)" stroke-width="10"/>')
            + f'<path d="M{lx - 30},{ly - 18} A34,34 0 0 1 {lx - 6},{ly - 34}" stroke="#FFFFFF" stroke-opacity="0.8" '
              'stroke-width="5" fill="none" stroke-linecap="round"/>'
            + ink("Dark", f'<path d="M{lx - lr * .72},{ly + lr * .62} L{lx - lr * 1.7},{ly + lr * .98}" stroke="#6B3A1E" '
                          'stroke-width="14" stroke-linecap="round"/>'))
    puzzle = ('<text x="300" y="44" font-family="DejaVu Sans, Arial, sans-serif" font-size="40" font-weight="bold" '
              'fill="#FFE7A0" transform="rotate(-10 300 44)">?</text>'
              '<text x="334" y="30" font-family="DejaVu Sans, Arial, sans-serif" font-size="26" font-weight="bold" '
              'fill="#FFE7A0" fill-opacity="0.7" transform="rotate(12 334 30)">?</text>')
    scene = (checklist(780, 50, w=230) + handheld(1086, 196, w=170, screen="warn", angle=4)
             + ground(612, 266, 34, 0.55) + bug(612, 244, s=0.7))
    return (field(330) + scene + at(380, 160, 0.72, dragon) + lens
            + at(380, 160, 0.72, paw(362, 318, claws="left")) + puzzle)


def benchmarking():
    """Benchmarking: in profile, holding a stopwatch out in front, beside a bar chart."""
    dragon = (ground(230, 398, 120) + tail("M180,370 C130,388 96,372 92,340 C90,320 100,306 112,300", puff=(110, 276))
              + arm("M290,306 C312,308 334,304 352,294")
              + wings(0.1) + body(dx=26) + feet()
              + head_profile(look=(14, 4))
              + stopwatch(404, 280, s=0.75, angle=14) + paw(356, 292, claws="left"))
    scene = (bars(660, 250, [70, 110, 90, 150, 190]) + '<path d="M650,252 H880" stroke="#5B6070" stroke-width="4" stroke-linecap="round"/>'
             + handheld(1030, 160, w=230, screen="steam"))
    return field(360) + at(330, 160, 0.72, dragon) + scene


def building():
    """Building Steamling: hard hat on, wrench up, among gears and packages."""
    dragon = (ground() + tail("M288,381 C330,392 380,382 392,350 C398,334 392,318 384,312", puff=(386, 300))
              + wings(0.2) + body() + feet()
              + arm("M180,288 C150,280 128,260 118,236")
              + arm("M300,288 C312,296 318,304 320,312")
              + head_front(look=(6, 8), mood="happy")
              + hardhat(240, 92, s=1.05)
              + wrench(100, 180, s=1.1, angle=-24) + paw(114, 232) + paw(320, 316, claws="left"))
    scene = (gear(760, 120, r=60, angle=10) + gear(850, 200, r=40, color="#5B6070", angle=4)
             + ground(1030, 262, 110, 0.5)
             + box(980, 220, s=1.0, angle=-4) + box(1080, 226, s=0.8, angle=6) + box(1030, 150, s=0.8, angle=-10))
    return field(380) + at(380, 160, 0.72, dragon) + scene


def about():
    """About: flying, wings out, waving hello."""
    dragon = (tail("M200,370 C160,400 110,396 90,370 C78,352 84,334 96,326", puff=(96, 302))
              + wings(1.0) + body() + feet()
              + arm("M180,288 C150,276 124,250 112,222")
              + arm("M300,288 C312,296 318,304 320,312")
              + head_front(look=(4, 4), mood="happy", tilt=8)
              + paw(108, 216) + paw(320, 316, claws="left")
              + '<path d="M70,180 q-14,22 -4,46 M52,196 q-8,14 -2,30" stroke="#FFE7A0" stroke-width="5" fill="none" stroke-linecap="round"/>')
    trail = puffs([(250, 236, 16), (200, 250, 12), (160, 260, 9), (128, 266, 6.5), (104, 270, 4.5)])
    scene = (heart(760, 110, 2.4) + heart(850, 190, 1.5, "#D7262E") + heart(960, 140, 1.1, "#FFB3C1")
             + star(1040, 80, 12) + star(1100, 200, 9) + star(690, 230, 7))
    return field(420, 860) + trail + at(430, 140, 0.7, ground(240, 436, 80, 0.22) + dragon) + scene


def docs():
    """The docs index: sitting face-on like the logo, but reading a book instead of playing."""
    dragon = (ground() + tail() + wings(0) + body() + feet()
              + head_front(look=(0, 14))
              + arm("M180,288 C168,296 162,304 160,312") + arm("M300,288 C312,296 318,304 320,312")
              + book(240, 316, s=0.95)
              + paw(154, 320) + paw(326, 320, claws="left"))
    stack = (ground(880, 252, 120, 0.55)
             + closed_book(880, 236, 190, 30, "#3F6FB5", "#FFE7A0")
             + closed_book(872, 206, 170, 28, "#7E1220", "#E0A23A", angle=-2)
             + closed_book(888, 178, 150, 26, "#5BA36A", "#FBFBF7", angle=3)
             + book(880, 118, s=0.62, angle=-6))
    scene = stack + star(700, 80, 9) + star(1060, 70, 11) + star(1040, 230, 6)
    return field(380, 880) + at(380, 160, 0.72, dragon) + scene


def packages():
    """The package repo: three-quarter view, sending a parcel off to the handhelds."""
    dragon = sitting_three_quarter(
        arm("M180,288 C168,296 162,304 160,312") + arm("M300,290 C330,290 352,280 366,266")
        + paw(158, 316) + box(404, 250, s=0.95, angle=-6) + paw(368, 264, claws="left"),
        look=(12, 8), mood="happy")
    belt = ('<rect x="560" y="236" width="620" height="18" rx="9" fill="#3B3E46"/>'
            + "".join(f'<circle cx="{580 + i * 44}" cy="245" r="6" fill="#1C1D21"/>' for i in range(14)))
    scene = (belt + box(640, 208, s=0.8, angle=-4) + box(760, 212, s=0.7, angle=5) + box(860, 206, s=0.85)
             + seal(860, 146, s=0.8) + handheld(1060, 190, w=190, screen="steam")
             + '<path d="M940,200 q24,-14 48,0" stroke="#FBFBF7" stroke-opacity="0.4" stroke-width="5" fill="none" stroke-linecap="round"/>'
             + star(700, 70, 9) + star(1120, 80, 8) + star(980, 50, 6))
    return field(380) + at(370, 160, 0.72, dragon) + scene


def base():
    """The frozen base: in profile, perched on a stack of ice blocks and keeping warm."""
    dragon = (ground(240, 398, 100, 0.35) + tail("M180,370 C130,388 96,372 92,340 C90,320 100,306 112,300", puff=(110, 276))
              + arm("M290,304 C306,306 318,302 330,298")
              + wings(0.2) + body(dx=26) + feet()
              + head_profile(look=(14, 4), mood="happy")
              + paw(332, 296, claws="left"))
    blocks = (ground(400, 300, 190, 0.5) + ice_block(255, 244, 140, 56) + ice_block(405, 244, 140, 56)
              + ice_block(330, 190, 140, 52))
    scene = (ground(880, 290, 200, 0.45)
             + ice_block(750, 214, 120, 66) + ice_block(880, 214, 120, 66) + ice_block(1010, 214, 120, 66)
             + ice_block(815, 152, 120, 60) + ice_block(945, 152, 120, 60) + ice_block(880, 94, 120, 56)
             + snowflake(660, 90, 13) + snowflake(1150, 110, 16) + snowflake(700, 170, 8) + snowflake(1110, 46, 9)
             + snowflake(580, 64, 9))
    return field(400, 880) + scene + blocks + at(400, 104, 0.52, dragon)


SCENES = {
    "docs": docs,
    "install": install, "devices": devices, "updating": updating, "governor": governor,
    "emulation": emulation, "apps": apps, "troubleshooting": troubleshooting,
    "benchmarking": benchmarking, "building": building, "about": about,
    "packages": packages, "base": base,
}
