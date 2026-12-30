"""Generate the rook brand assets and the preview page.

Run from the repository root (see brand/brand-guidelines.md, "Regenerating"):

    python3 -m venv /tmp/rook-brand
    /tmp/rook-brand/bin/pip install -r brand/requirements.txt
    /tmp/rook-brand/bin/python brand/build.py

The shared tile, wordmark, lockups, app icons, banner, and preview come from the
kafkade_brand package (kafkade/brand); this file holds only rook's mark, colours, and copy.
Writes SVGs to brand/assets/ and brand/social/, brand/preview.html, and brand/fonts/, and
the Icon Composer document brand/assets/app-icon/rook.icon that scripts/app-icon.sh copies
into the app.
"""
import json
import pathlib

from kafkade_brand import App, C, TILE, build, circle_path

C = {**C, "blue": "#205EA6", "blueLight": "#92BFDB",
     "tint": "#90ADCB",       # paper at TINT over blue, drawn opaque for the Icon Composer layer
     "tintDark": "#576D7A"}   # light blue at TINT over night, the same layer in dark

# Start-repeat geometry on the 1024 grid (see brand-guidelines.md, "The mark").
SW = 96          # the bar: the family stroke
DOT, INSET = 100, 20   # ember dot radius; cut-out ring between dot and its ring (as toku, fond)
RING_W = 36            # both rings; the dot is set into the lower one
R = DOT + INSET + RING_W                          # outer radius of both rings (156)
TINT = 0.5             # the open ring, the earlier attempt: the glyph colour at half opacity
GAP = 56         # between the rings, and between the bar and the rings (under 1 px at 16 px)
CX = 512 + (R + GAP + SW + R) / 2 - R             # ring centres; glyph centred on its box
BX = CX - R - GAP - SW / 2                        # bar centre line
YT, YB = 512 - R - GAP / 2, 512 + R + GAP / 2     # open ring above, the dot's ring below
BY0, BY1 = YT - R + SW / 2, YB + R - SW / 2       # bar cap centres, flush with the rings

h = SW / 2
BAR = (f"M{BX - h:.1f} {BY0:.1f} A{h} {h} 0 0 1 {BX + h:.1f} {BY0:.1f} V{BY1:.1f} "
       f"A{h} {h} 0 0 1 {BX - h:.1f} {BY1:.1f} Z")


def ring(y):
    return " ".join(circle_path(CX, y, r) for r in (R, R - RING_W))   # even-odd


EARLIER, LATEST = ring(YT), ring(YB)   # they never touch, so the tint needs no mask
SIGN = (f'<path d="{EARLIER}" fill-rule="evenodd" opacity="{TINT}"/><path d="{BAR}"/>'
        f'<path d="{LATEST}" fill-rule="evenodd"/>')
DOT_PATH = circle_path(CX, YB, DOT)


def glyph(ink, dot, ink_opacity=1.0, shadow=False):
    """One geometry for every appearance: the inset gap shows whatever is behind."""
    f = ' filter="url(#lift)"' if shadow else ""
    return (f'<g{f}><g fill="{ink}" opacity="{ink_opacity}">{SIGN}</g>'
            f'<path d="{DOT_PATH}" fill="{dot}"/></g>')


CONSTRUCTION = f'''<svg viewBox="0 0 1024 1024" role="img" aria-label="Construction grid of the rook glyph">
        <path d="{TILE}" fill="{C["paper2"]}" stroke="{C["hair"]}" stroke-width="3"/>
        <g stroke="{C["ember"]}" stroke-width="2" stroke-dasharray="8 8" opacity=".7" fill="none">
          <line x1="0" y1="512" x2="1024" y2="512"/><line x1="512" y1="0" x2="512" y2="1024"/>
          <circle cx="{CX:.0f}" cy="{YB:.0f}" r="{DOT + INSET}"/>
          <line x1="{BX - SW / 2:.0f}" y1="{YT - R - 30:.0f}" x2="{CX + R:.0f}" y2="{YT - R - 30:.0f}"/>
          <line x1="{BX - SW / 2:.0f}" y1="{YB + R + 30:.0f}" x2="{CX + R:.0f}" y2="{YB + R + 30:.0f}"/>
        </g>
        {glyph(C["blue"], C["ember"])}
        <g font-family="IBM Plex Mono" font-size="26" fill="{C["muted"]}">
          <text x="{BX - SW / 2:.0f}" y="{YT - R - 46:.0f}">bar 96 · gaps 56</text>
          <text x="{CX + R:.0f}" y="{YB + R + 70:.0f}" text-anchor="end">rings 36 · inset 20 · dot r 100 · tint {TINT:.0%}</text>
        </g>
      </svg>'''

RULES = "\n        ".join([
    "<li><b>The bar</b><span>One vertical bar of the family's 96-unit stroke with round caps, as tall as the two circles. It comes first: the start-repeat sign, begin again.</span></li>",
    "<li><b>Two attempts</b><span>Two identical rings: the open one above is the earlier attempt; the one below holds the ember dot, the latest one, done. Solid is now; the tint is what came before, so the earlier ring is the glyph colour at 50 %.</span></li>",
    "<li><b>The dot</b><span>The kafkade signature, set into the lower ring with a 20-unit cut-out between them, as in toku and fond. The cut shows whatever is behind, so the same shapes serve light, dark, and tinted.</span></li>",
])

build(App(
    name="rook",
    root=pathlib.Path(__file__).parent,
    glyph=glyph,
    tile=C["blue"],
    tile_light=C["blueLight"],
    tile_name="blue",
    dimensional=("#2A6CB8", "#1A4F8C", "#0A1E36"),
    lockups=[
        ("horizontal-paper", "light", C["ink"], C["muted"], False),
        ("horizontal-night", "light", C["paper"], "#878580", False),
        ("stacked-paper", "light", C["ink"], C["muted"], True),
        ("stacked-night", "light", C["paper"], "#878580", True),
        ("horizontal-blue", "dark", C["paper"], "#C6DDE8", False),
    ],
    layers={
        "bar.svg": f'<path d="{BAR}" fill="{C["paper"]}"/>',
        "ring-earlier.svg": f'<path d="{EARLIER}" fill-rule="evenodd" fill="{C["tint"]}"/>',
        "ring-latest.svg": f'<path d="{LATEST}" fill-rule="evenodd" fill="{C["paper"]}"/>',
        "dot.svg": f'<path d="{DOT_PATH}" fill="{C["ember"]}"/>',
    },
    tinted_body=(
        f'<g style="fill:var(--tfg,#D6D4CC)" opacity=".82">{SIGN}</g>'
        f'<path d="{DOT_PATH}" style="fill:var(--tfg,#D6D4CC);filter:brightness(1.12)"/>'),
    swatches=[
        ("Blue", C["blue"], "Light tile. rook's own colour", "paper"),
        ("Light blue", C["blueLight"], "Glyph on dark", "ink"),
        ("Ember", C["ember"], "The kafkade dot · light", "paper"),
        ("Ember, dark", C["emberDark"], "The kafkade dot · dark", "paper"),
        ("Night", C["night2"], "Dark tile", "paper"),
        ("Paper", C["paper"], "Ground · wordmark on dark", "ink"),
    ],
    tints=[("Graphite", "#D6D4CC", "#2B2A29"), ("Ember", "#E8857B", "#2E1513"),
           ("Blue", "#9BC1E8", "#111C2C"), ("Ochre", "#E8C25A", "#2A2108"), ("Olive", "#B5C46E", "#1E2602")],
    tagline="Your training record. Always learning. Always yours.",
    ascender="k",
    descender="rok",
    hero="Your training record, always learning. The mark is the start-repeat sign from music notation: a bar, then two attempts, the earlier one open and fading, the latest one done. Begin again; we remain eternal rookies.",
    hero_alt="rook app icon: a paper bar, then a faded open ring above a paper ring holding an ember dot, on a blue tile",
    hero_shadow="rgba(10,30,54,.3)",
    clear_gradient=("#4385BE", "#AF3029", "#1A4F8C"),
    appear_lead="One mark, four renderings. Light is the default. Dark turns the glyph light blue and the dot bright ember; the geometry never changes. Tinted is drawn by the system from luminance, so the dot stays the brightest element; pick a tint to see it. Clear sits on the wallpaper as glass.",
    light_caption="blue tile · paper glyph",
    dark_caption="night tile · light-blue glyph",
    sizes_lead="A bar, two rings, and a dot, with 56-unit gaps, so nothing merges as the icon shrinks. At 16 px the earlier ring softens and the bar and dot lead. Sizes in points, from App Store down to the menu bar.",
    construction=CONSTRUCTION,
    rules=RULES,
    palette_lead="Taken from kafkade's Flexoki colours. Blue (Flexoki blue-600) belongs to rook, signal yellow to brega, deep teal to toku, deep olive to fond, navy (blue-800) to ldgr, and ember to kafkade; everything else stays neutral. Paper on blue reads at 6.4 : 1; ember on blue is only 1.0 : 1, which is why the dot is held inside a paper ring. The earlier ring's tint reads at 2.8 : 1 on blue and 3.2 : 1 on night. The dark glyph is blue-200, lighter than ldgr's, so the two stay apart in dark mode.",
))

# --- Icon Composer document (#148) ----------------------------------------------
# The layers above, with fills per appearance matching rook-appicon-{light,dark,tinted}.
# The earlier ring is its own layer, drawn opaque at the tint (the glyph colour at TINT over
# the tile) so Liquid Glass can't show the bar or the tile through it. The system adds the
# highlights; group translucency stays off so the glyph keeps its contrast on the tile.
# Tinted matches the tinted master: the glyph at 0.82 on black, the dot brightest.
TINTED_INK, TINTED_DOT, TINTED_OPACITY = "#D6D4CC", "#F4F2EA", 0.82
TINTED_EARLIER = "#" + "".join(f"{round(int(TINTED_INK[i:i + 2], 16) * TINT):02X}" for i in (1, 3, 5))
LAYERS = pathlib.Path(__file__).parent / "assets/app-icon/layers"
ICON = LAYERS.parent / "rook.icon"


def solid(hex_colour):
    r, g, b = (int(hex_colour[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return {"solid": f"srgb:{r:.5f},{g:.5f},{b:.5f},1.00000"}


def layer(name, dark, tinted):
    return {
        "name": name,
        "image-name": f"{name}.svg",
        "fill-specializations": [
            {"appearance": "dark", "value": solid(dark)},
            {"appearance": "tinted", "value": solid(tinted)},
        ],
        "opacity-specializations": [{"appearance": "tinted", "value": TINTED_OPACITY}],
    }


dot = layer("dot", C["emberDark"], TINTED_DOT)
del dot["opacity-specializations"]   # the dot stays the brightest element when tinted
(ICON / "Assets").mkdir(parents=True, exist_ok=True)
for name in ("dot", "ring-latest", "bar", "ring-earlier"):
    (ICON / "Assets" / f"{name}.svg").write_bytes((LAYERS / f"{name}.svg").read_bytes())
(ICON / "icon.json").write_text(json.dumps({
    "fill-specializations": [
        {"value": solid(C["blue"])},
        {"appearance": "dark", "value": solid(C["night2"])},
    ],
    "groups": [{
        "name": "mark",
        "layers": [   # topmost first
            dot,
            layer("ring-latest", C["blueLight"], TINTED_INK),
            layer("bar", C["blueLight"], TINTED_INK),
            layer("ring-earlier", C["tintDark"], TINTED_EARLIER),
        ],
        "shadow": {"kind": "neutral", "opacity": 0.5},
        "translucency": {"enabled": False, "value": 0.5},
    }],
    "supported-platforms": {"squares": "shared"},
}, indent=2) + "\n")
