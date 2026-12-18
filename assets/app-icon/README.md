# Alt-Xlsx app icon

The icon places a three-column table with a tinted header and an active cell on a rounded green tile. The 512 × 512 field has a corner radius of 112. The centered motif uses a 320 × 288 region with a softly offset shadow. Windows and Linux use the full tile. On macOS the tile fills 824 of 1024 pixels, with transparent padding.

| Part | Stable | Nightly |
| --- | --- | --- |
| Field gradient | `#259D65` → `#116344` | `#176851` → `#0B4237` |
| Table body | `#F4FFF8` | `#F4FFF8` |
| Header | `#BCE9C9` | `#BCE9C9` |
| Grid | `#2C6B50` | `#2C6B50` |
| Active cell | `#D5F3DF` | `#D5F3DF` |
| Shadow | `#082B22` at 28% opacity | `#082B22` at 28% opacity |

## Files and regeneration

- `alt-xlsx.svg` and `alt-xlsx-nightly.svg` are the vector masters.
- `alt-xlsx-1024.png` and `alt-xlsx-nightly.png` are the 1024 px and 256 px full-tile renders, respectively.
- `alt-xlsx-macos-512.png` and `alt-xlsx-nightly-1024.png` are padded macOS renders.
- Each ICO contains 16, 20, 24, 32, 40, 48, 64, 128 and 256 px frames.
- Each ICNS contains eleven PNG slots for standard and Retina densities.
- `hicolor/` contains stable PNG renders at 16, 24, 32, 48, 64, 128, 256 and 512 px, and a scalable copy of the stable SVG. Their basenames use the app ID `io.github.fukaminlab.altxlsx`.

`packaging/icons.sh` regenerates the stable set with resvg and, on macOS, iconutil. It also invokes `packaging/nightly-icons.py` to regenerate the Nightly set. The Nightly provenance file records the input and output hashes, renderer and padding. Verify the committed Nightly outputs with `python3 packaging/nightly-icons.py --check`.

This artwork is licensed under MIT OR Apache-2.0. See [LICENSE.txt](LICENSE.txt) for the upstream artwork notice.
