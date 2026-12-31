# rook brand files

These are rook's name, mark, and icons. They are generated files: kafkade draws them in
its private brand repository and copies them in here. Don't edit them in this repository;
ask the maintainer for a change to the mark. CI checks every file against
[`SHA256SUMS`](SHA256SUMS).

The mark is a stone tipping up off the ember dot: something big on its way up, and
something small doing it.

## What the files are

| Folder | Files |
| --- | --- |
| `assets/` | `rook-icon-{light,dark,tinted}.svg`: the icon on its rounded tile, for documents, websites, and presentations; `rook-glyph.svg`: the single-colour mark; `rook-wordmark.svg`: the name alone; `rook-lockup-horizontal-{paper,night,blue}.svg` and `rook-lockup-stacked-{paper,night}.svg`: mark and name together, for light, dark, and blue backgrounds |
| `assets/app-icon/` | `rook.icon`: the Icon Composer document the app ships, with flat layers (the system adds the shadows); `rook-appicon-{light,dark,tinted}-1024.svg` and `.png`: 1024 px full-bleed masters with the shadows drawn in, for the web and older asset catalogs; `layers/`: the seat, dot, and stone as separate layers, back to front |
| `social/` | `banner-github-1280x640.svg` and `.png`: the repository's social preview |
| `SHA256SUMS` | The checksum of every file above |

`bash scripts/app-icon.sh` copies `rook.icon` to `apple/Rook/AppIcon.icon`, and `--check`
verifies they match.

## Using the logo

Do:

- write the name in lowercase: **rook**;
- use the files as they are, with the lockup that suits the background;
- keep at least one dot diameter clear around the icon and any lockup.

Don't:

- level the stone, put ground under it, or move the ember dot out from under it;
- recolour the mark or the ember dot;
- put the light icon on a blue background (use the dark icon);
- stretch, rotate, mirror, outline, or add effects to any file;
- set the wordmark in another typeface, in capitals, or with a capital R;
- use another kafkade app's colour as rook's tile;
- use the name or logo to suggest that kafkade made or endorses something it didn't.

The code is licensed AGPL-3.0-only; the name, mark, wordmark, lockups, and app icon
aren't part of that licence. [`TRADEMARKS.md`](../TRADEMARKS.md) says how they may be used.
