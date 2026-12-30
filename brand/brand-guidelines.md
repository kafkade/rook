# rook — Brand Guidelines

rook is a kafkade app. It shares the kafkade app system with its siblings
[brega](https://github.com/kafkade/brega/blob/main/brand/brand-guidelines.md),
[toku](https://github.com/kafkade/toku/blob/main/brand/brand-guidelines.md),
[fond](https://github.com/kafkade/fond/blob/main/brand/brand-guidelines.md), and
[ldgr](https://github.com/kafkade/ldgr/blob/main/brand/brand-guidelines.md): the
Flexoki palette, Space Grotesk and IBM Plex, a flat mark on the rounded tile, and the
ember dot as the family signature. Each app owns one colour; rook's is blue.

Open [preview.html](preview.html) in a browser to see every variation side by side. The
concept rounds that led here are archived in
[kafkade/brand](https://github.com/kafkade/brand/tree/main/explorations/rook).

## The mark

The start-repeat sign from music notation: a bar, then two rings, one above the other.
The open ring is the earlier attempt; the ring below holds the ember dot, the latest
one, done. Begin again: we remain eternal rookies, always learning.

- **The bar** is one vertical stroke of the family's 96 units with round caps, exactly as
  tall as the two circles. It always comes first, on the left.
- **The two rings** are identical: outer radius 156, 36 units wide. One marker, empty
  and filled.
- **The tint.** Solid is now; a tint is what came before, what comes next, or the surface
  underneath. Here it is what came before: the open ring, the earlier attempt, is the
  glyph colour at 50 % opacity, so every appearance stays one ink. The bar, the lower
  ring, and the dot stay solid.
- **The dot** (radius 100) is the kafkade signature, set into the lower ring with a
  20-unit cut-out between them, as in toku and fond. The cut shows whatever is behind,
  so one geometry serves light, dark, and tinted; ember on blue is only 1.0 : 1, so
  the dot is never drawn straight on the tile.
- Gaps are 56 units between the rings and between the bar and the rings, so nothing
  merges at small sizes. The mark spans 172–852 on the 1024 grid.
- The mark isn't tied to one kind of training. It works for strength today and for runs
  or races later.

## Name

- Always lowercase: **rook**, including the wordmark, the app's display name, and the
  start of a sentence.
- The endorsement line is **by kafkade**, set in IBM Plex Mono.
- The name needs no explanation to work; its story (eternal rookies) is for the about
  screen and the website, not the icon.

## Colour

| Name | Hex | Role |
| --- | --- | --- |
| Blue | `#205EA6` | Light tile. rook's own colour (Flexoki blue-600). |
| Light blue | `#92BFDB` | Glyph on the dark tile (Flexoki blue-200). |
| Ember | `#AF3029` | The dot in light. |
| Ember, dark | `#D14D41` | The dot in dark. |
| Night | `#1C1B1A` | Dark tile; wordmark on light backgrounds. |
| Paper | `#FFFCF0` | Glyph on blue; light background; wordmark on dark. |

Paper on blue is 6.4 : 1. Light blue on night is 8.8 : 1. The earlier ring's tint is
2.8 : 1 on blue, 3.2 : 1 on night, and 2.9 : 1 in the tinted appearance. Blue keeps the dot the one warm
colour in the mark. rook's blue is Flexoki blue-600, the same hue as ldgr's navy
(blue-800) but much lighter; its dark glyph is blue-200, lighter than ldgr's blue-300, so
the two stay apart in dark mode too. Figures come from `tools/contrast.py`; every app's
tile colour and measured contrast are in the [colour registry](https://github.com/kafkade/brand/blob/main/docs/colour-registry.md).

## Typography

- **Wordmark:** Space Grotesk SemiBold, tracking −0.02em, outlined in the SVGs so it
  renders without the font installed.
- **Display:** Space Grotesk. **Body:** IBM Plex Sans. **Labels and code:** IBM Plex
  Mono.
- In the app, use the platform system fonts for interface text and keep the brand faces
  for marketing surfaces.

## Variations

| Use | File |
| --- | --- |
| App icon, light (default) | `assets/rook-icon-light.svg` |
| App icon, dark | `assets/rook-icon-dark.svg` |
| App icon, tinted | `assets/rook-icon-tinted.svg` |
| App icon, dimensional finish (marketing only) | `assets/rook-icon-dimensional.svg` |
| Single-colour glyph (menu bar, templates, favicons on busy backgrounds) | `assets/rook-glyph.svg` |
| Wordmark only | `assets/rook-wordmark.svg` |
| Horizontal lockup, light backgrounds | `assets/rook-lockup-horizontal-paper.svg` |
| Horizontal lockup, dark backgrounds (blue icon) | `assets/rook-lockup-horizontal-night.svg` |
| Horizontal lockup, on blue | `assets/rook-lockup-horizontal-blue.svg` |
| Stacked lockup, light / dark | `assets/rook-lockup-stacked-paper.svg`, `assets/rook-lockup-stacked-night.svg` |
| GitHub social preview | `social/banner-github-1280x640.png` (upload in repository settings) |

`rook-icon-*.svg` include the rounded tile and are for documents, websites, and
presentations. Use the full-bleed sources below for the real app icon.

## App icon

`assets/app-icon/` holds full-bleed squares with no rounded corners and no transparency;
iOS applies the mask:

- `rook-appicon-{light,dark,tinted}-1024.svg` and `.png`: one 1024×1024 image per iOS 26
  appearance.
- `layers/ring-earlier.svg`, `layers/bar.svg`, `layers/ring-latest.svg`, and
  `layers/dot.svg`: separate foreground layers for Icon Composer (`.icon`), with blue
  `#205EA6` as the background fill. The earlier ring is drawn as an opaque tint
  (`#90ADCB`); for the dark appearance, recolour it `#576D7A` and the other paper layers
  `#92BFDB`. Let the system add the Liquid Glass highlights; don't bake shadows or
  gradients into the layers.
- `rook.icon`: the Icon Composer document the app ships, built from those layers with
  the colours above. Dark uses the night tile, the dark tint and light blue, and the
  bright ember dot; tinted draws the glyph `#D6D4CC` at 82 % with the earlier ring at
  half that (`#6B6A66`) and the dot `#F4F2EA`, so the dot stays brightest. Group
  translucency is off, so the glyph keeps its contrast on the tile.

## Clear space and minimum size

- Keep at least one dot diameter clear around the icon and around any lockup.
- The icon holds down to 16 px, where the earlier ring softens and the bar and dot lead.
  Below 24 px in a lockup, drop "by kafkade".

## Don't

- Move the bar to the right (that is the end-repeat sign, and reads as `:|`), swap the
  ring and the dot, or close the gaps.
- Fill the upper ring, take the dot out of its ring, close the cut-out, or add a third
  mark.
- Draw the earlier ring at full strength, or tint the bar, the lower ring, or the dot.
- Recolour the dot.
- Put the light icon on a blue background (use the dark icon, as in the blue lockup).
  On night and other dark backgrounds, lockups use the blue icon.
- Use brega's yellow, toku's teal, fond's olive, or ldgr's navy as rook's tile, or
  ldgr's light blue `#66A0C8` as its dark glyph.
- Set the wordmark in another typeface, in capitals, or with a capital R.
- Stretch, rotate, outline, or add effects to any asset.

## Rollout

In the app: the Icon Composer app icon (light, dark, and tinted, with the earlier ring
as its own layer) and the lowercase display name and copy are applied;
`bash scripts/app-icon.sh` copies `rook.icon` to `apple/Rook/AppIcon.icon` and
`--check` verifies they match. Preview an appearance without building:

```sh
"$(xcode-select -p)/../Applications/Icon Composer.app/Contents/Executables/ictool" \
  apple/Rook/AppIcon.icon --export-image --output-file /tmp/icon.png \
  --platform iOS --rendition Dark --width 1024 --height 1024 --scale 1
```

The interaction tint is the brand blue (blue-600 in
light, blue-200 in dark; ADR 0014), and the README opens with the horizontal lockup,
paper or night to match the reader's theme. Still to do elsewhere: the website in
[kafkade/app-sites](https://github.com/kafkade/app-sites). Rules shared by every kafkade app live in
[kafkade/brand](https://github.com/kafkade/brand).

## Regenerating

Every SVG, `preview.html`, and `fonts/` are generated by [build.py](build.py). It holds
rook's mark, colours, and copy; the tile, wordmark, lockups, app icons, banner, and
preview come from the shared
[`kafkade_brand`](https://github.com/kafkade/brand/tree/main/kafkade_brand) generator,
pinned by commit in `requirements.txt`. Edit `build.py` rather than the outputs, then
run from the repository root:

```sh
python3 -m venv /tmp/rook-brand
/tmp/rook-brand/bin/pip install -r brand/requirements.txt
/tmp/rook-brand/bin/python brand/build.py
```

PNGs are exported from the SVGs at their native size (1024×1024 for app icons, 1280×640
for the banner) with any SVG renderer, for example
`rsvg-convert -w 1024 in.svg -o out.png`.

## Licensing

- The code is licensed AGPL-3.0-only. The rook name, mark, wordmark, lockups and app
  icon aren't part of that licence; [`TRADEMARKS.md`](../TRADEMARKS.md) says how they
  may be used.
- The fonts in `fonts/` are distributed under the SIL Open Font License 1.1
  (`fonts/OFL-*.txt`).
