# Third-party content

rook is licensed under AGPL-3.0-only (see [`LICENSE`](LICENSE)); its name, mark
and icon are covered by the [names policy](TRADEMARKS.md). This file lists what
in this repository came from elsewhere. Each item keeps its own terms. Rust
dependencies are fetched by Cargo, listed in `Cargo.lock`, and checked by
`deny.toml`; see [docs/dependencies.md](docs/dependencies.md).

## Fonts

- **IBM Plex** and **Space Grotesk**, subset by `brand/build.py` for the
  wordmark, lockups and `brand/preview.html`. They aren't in the app.
- **License**: SIL Open Font License 1.1, with the licence files alongside
  (`brand/fonts/OFL-IBMPlex.txt`, `brand/fonts/OFL-SpaceGrotesk.txt`).
- **Files**: `brand/fonts/`

## Spec Kit

- **Source**: [github/spec-kit](https://github.com/github/spec-kit) 1.5.0, a
  development tool for writing specifications.
- **Files**: the scripts, templates, workflows and skills listed in
  `.specify/integrations/speckit.manifest.json` and
  `.specify/integrations/claude.manifest.json` (under `.specify/` and
  `.claude/skills/`). They aren't part of the app.
- **License**: MIT, with this notice:

```text
MIT License

Copyright GitHub, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## kafkade's Spec Kit preset

- **Source**: [kafkade/agentkit](https://github.com/kafkade/agentkit), by
  kafkade, installed in `.specify/presets/kafkade/` and generated from there
  into `.specify/` and `.claude/skills/`. A development tool, not part of the
  app.
- **License**: MIT, as `.specify/presets/kafkade/preset.yml` declares.

## rook's own content

The starter exercise library (`crates/rook-core/data/`) was written for rook:
exercise names, aliases, equipment and muscle groups, with no descriptions,
images or videos copied from elsewhere (ADR 0004). Test data is made up for
rook. Both are under rook's licence.
