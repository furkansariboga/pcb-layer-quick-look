<img src="docs/icon.png" width="128" alt="">

# PCB Layer Quick Look

Select a Gerber or Excellon file in Finder, press Space, and see the layer of the
circuit board. Zoom in as far as you like, the drawing stays sharp. Free and open
source.

![A copper layer with traces, pads and areas, and a drill file with its table of tools](docs/preview.png)

[Türkçe](README.tr.md)

## Install

Needs macOS 10.15 or later on an Intel Mac, or macOS 11 or later on Apple silicon.
One app runs on both.

### With Homebrew

```bash
brew install --cask furkansariboga/tap/pcb-layer-quick-look
```

```bash
open "/Applications/PCB Layer Quick Look.app"
```

Open the app once after the install, as above, **and once after each `brew upgrade`**.
This tells macOS about the Quick Look extension. Homebrew does not run on macOS
10.15. There, use the zip.

The app is signed ad hoc and not notarized. The
[cask](https://github.com/furkansariboga/homebrew-tap) removes the quarantine mark of
the download from this app, so Gatekeeper does not check it. If you do not want this,
use the zip.

- Update: `brew upgrade --cask pcb-layer-quick-look`, then open the app once.
- Uninstall: `brew uninstall --cask pcb-layer-quick-look`

### With the zip

1. Download `PCBLayerQuickLook-….zip` from the [releases](../../releases) and open it.
2. Move **PCB Layer Quick Look** to your Applications folder.
3. Open the app. It is not notarized, because that needs a paid Apple account. If
   macOS refuses to open it, choose **Open Anyway** in System Settings > Privacy &
   Security, or run this in Terminal:

   ```bash
   xattr -dr com.apple.quarantine "/Applications/PCB Layer Quick Look.app"
   ```

### Open the app once

macOS finds the extension when the app is opened for the first time, and again after
each update. Then select a file in Finder and press Space. The app also says whether
the extension is active.

## What it shows

**Gerber** (RS-274X and X2):

- Lines, arcs, pads and areas, with dark and clear polarity
- All standard apertures and aperture macros, with holes, block apertures, step and
  repeat, mirroring, rotation and scaling
- Old commands that many files still have, such as `G54`, `G70`, `G90`, `IP`, `LN`, `MI` and `SF`
- The kind of layer, from the attributes in the file or from its name. Copper, solder
  mask, paste, silkscreen and outline have their own colors.
- Thin lines and areas, which stay visible when the drawing is small
- The size of the drawing, and the number of pads, lines and areas

**Excellon** drill files:

- Holes, slots (`G85`), routed paths with arcs, and repeated patterns
- A color for each tool, and a table with its diameter and its number of holes and slots
- Metric and inch files, with or without decimal points. Many files do not state their
  number format. Then the app works it out from comments and from the lengths of the
  numbers. If that is not certain, an orange note says so.

The position of the pointer is always shown in millimeters and inches. The preview
follows the light or dark look of macOS, and a button changes it. Finder also gets
thumbnails. The app is in English and Turkish.

## Controls

| | Trackpad | Mouse |
| --- | --- | --- |
| Move | Two fingers, or click and drag | Drag |
| Zoom | Pinch, or Option + two fingers | Wheel, or Option-drag |
| Show everything | Double-click, or double-tap with two fingers | Double-click |

The bar at the bottom has buttons for zoom, for the whole layer, and for the light or
dark look.

## File types

macOS gives a file to Quick Look by its extension.

| | |
| --- | --- |
| Gerber | `.gbr` `.ger` `.gerber` `.art` `.pho` `.gtl` `.gbl` `.gts` `.gbs` `.gto` `.gbo` `.gtp` `.gbp` `.gko` `.gm1` `.gml` `.g1` `.g2` `.g3` `.g4` |
| Excellon | `.drl` `.xln` `.exc` `.ncd` |

Some of these also belong to other files, such as `.art` to pictures and `.gml` to maps.
The app looks at the content. If it is not a Gerber or Excellon file, the preview says
so, and thumbnails keep the plain icon. If you have another preview for such files,
macOS decides which one it uses.

`.txt`, `.nc`, `.tap` and `.cnc` are not used, although some drill files have these
extensions. They mostly belong to other files. Rename a copy to `.drl` to see it.

## What it does not show

When something is missing from the picture, an orange note at the top says what.

- One preview shows one file. The layers of a board are not put on top of each other.
- The preview is no check of your fabrication data: it looks for no design rule errors,
  and it does not compare layers or nets.
- Routed paths of drill files have the width of the tool. Cutter compensation is not applied.
- The old format RS-274D, which keeps its apertures in a separate file, is not supported.
- Very detailed files, and files that take too long, are shown in part. Files over
  300 MB are not opened.

Do not use the preview as the only check before you order a board.

## If the preview does not appear

- Open the app. It says whether the extension is active.
- See which type macOS uses for the file:

  ```bash
  mdls -name kMDItemContentType board.gbr
  ```

  If the answer does not start with `io.github.furkansariboga`, another app gives the
  file its own type. Please open an issue that names it.
- Restart Quick Look:

  ```bash
  qlmanage -r
  ```

## Privacy and safety

The app does not use the network and changes no settings. The extensions run in the
macOS sandbox and can only read the file that is shown. The reader is written in Rust,
with unsafe code only at the border to C. Time and the number of shapes have limits,
and the tests read many damaged files.

## Build

Needs Xcode, CMake, Python 3 and Rust (with `rustup`).

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
```

```bash
scripts/build.sh
```

This builds, runs the tests, and writes the app and the zip to `dist/`. The tests of the
reader run with `cargo test` in `core/`. `scripts/install.sh` installs the app for your
user account. `scripts/uninstall.sh` removes it.

| Folder | What it holds |
| --- | --- |
| `core/` | Gerber and Excellon reader, camera and thumbnail drawing, in Rust |
| `mac/` | App, preview extension and thumbnail extension, in Objective-C++ and Metal |
| `packaging/icon/` | The app icon; `scripts/make-icon.sh` makes it |
| `tests/` | Tests of the app; `make_samples.py` writes the sample files |

`tests/verify_quicklook.py` checks the installed extension inside the system's Quick
Look. It needs a build with `-DPLQ_DIAGNOSTICS=ON`: then it checks that the picture stays
still. With `-DPLQ_SELF_TEST=ON` too, that build moves the view by itself, to check zoom
and move.

macOS 10.15 is the build target, but no test has run on a 10.15 machine yet. Reports are
welcome.

## Contact

Report problems in the [issues](../../issues), or write to furkansaribogaci@gmail.com.

## License

[MIT](LICENSE). The app includes some Rust libraries; see
[third_party/NOTICES.md](third_party/NOTICES.md). The same texts are in the app, in
`Contents/Resources/Licenses`.

Gerber Format is a registered trademark of Ucamco. Other names belong to their owners.
They only say which files the app can read. This app is independent. It is not affiliated
with these owners and not endorsed by them.
