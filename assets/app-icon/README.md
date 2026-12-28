# Alt-Xlsx app icon

The stable JEWEL icon is original Alt artwork. It uses a gold rim and header, a deep emerald field (#075D42) and a mint selected cell. The Windows ICO and Linux sizes are derived from the approved 512 px version. The macOS artwork uses an 824 px tile on a 1024 px canvas. The Nightly artwork retains its original dark green table design.

## Files and regeneration

- `alt-xlsx.svg` and `alt-xlsx-nightly.svg` are the vector masters.
- `alt-xlsx-1024.png` and `alt-xlsx-nightly.png` are the 1024 px and 256 px full-tile renders, respectively.
- `alt-xlsx-macos-512.png` and `alt-xlsx-nightly-1024.png` are padded macOS renders.
- Each ICO contains 16, 20, 24, 32, 40, 48, 64, 128 and 256 px frames.
- Each ICNS contains eleven PNG slots for standard and Retina densities.
- `hicolor/` contains stable PNG renders at 16, 24, 32, 48, 64, 128, 256 and 512 px, and a scalable copy of the stable SVG. Their basenames use the app ID `io.github.fukaminlab.altxlsx`.

`packaging/icons.sh` regenerates the stable set with resvg and, on macOS, iconutil. It also invokes `packaging/nightly-icons.py` to regenerate the Nightly set. The Nightly provenance file records the input and output hashes, renderer and padding. Verify the committed Nightly outputs with `python3 packaging/nightly-icons.py --check`.

This artwork is licensed under MIT OR Apache-2.0. See [LICENSE.txt](LICENSE.txt) for the upstream artwork notice.
