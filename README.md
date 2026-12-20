# Fola XML Designer

A **Material 3 Expressive UI design program**: design UI in XML, animate it in
XML, and edit everything on a **Figma-style canvas**. Documents are `.fxd` XML
files - open, edit and save them either visually or as raw XML, in any order,
at any time.

Built in Rust with [egui](https://github.com/emilk/egui), buildable for
**Windows, Linux and macOS** from the same codebase.

## Highlights

| Feature | Description |
| :--- | :--- |
| **Design in XML** | The UI is XML: `.fxd` is the project format (Open / Save), while designs export to plain **`.xml`** and import back - `File > Import XML` loads any `.xml` UI file straight onto the canvas. |
| **Figma-style canvas** | Pan (Space/MMB/H), zoom with **Ctrl + scroll** (pinch works too), marquee select, 8-handle resize, z-ordering, groups, undo/redo (Ctrl+Z / Ctrl+Shift+Z). |
| **Smart alignment** | While dragging, elements snap to artboard and element edges/centers - a full-length guide line appears, and matching centers are marked with a red **`+` cross**. X / Y / Z are always live in the inspector. |
| **Material 3 Expressive** | Pre-installed component library (buttons, FABs, text fields, cards, chips, switch, checkbox, radio, slider, progress, app bars, nav bar/rail, dialogs, snackbars, tooltips, badges, dividers...) styled with the exact M3 **Baseline** and **Expressive** color schemes FolaMC renders with. Signature expressive shapes included: **squircle, cookie (9/12), soft burst, star, polygon**. |
| **Animations in XML** | `<Animate target="..." token="expressive_default_spatial" opacity="0:1" offset_y="24:0"/>` - the same M3 Expressive motion tokens FolaMC's screens use, springs' overshoot and all. Timeline panel with live easing-curve preview and playback. |
| **Components** | Make any group into a reusable component, drop instances anywhere, detach to edit. |
| **XML examiner** | A separate popup window with a live, editable XML view of the open design: validation with line-numbered diagnostics and one-click apply. |
| **Cross-platform** | One Rust codebase; builds with the same `cargo` command on Windows, Linux and macOS (CI builds all three). |

## Getting started

**Prerequisites:** Rust (latest stable via [rustup](https://rustup.rs)).

```bash
git clone https://github.com/Fola-Org/Fola-XML-Designer.git
cd Fola-XML-Designer
cargo run --release
```

The app opens with a bundled sample (`assets/samples/landing.fxd`) so the
canvas is alive immediately. The sample uses the same motion tokens and
Material 3 Expressive shapes as [FolaMC](https://github.com/Fola-Org/FolaMC),
this project's sibling launcher.

### Files: .fxd is the project, .xml is the interchange

| Command | Extension | What it does |
| :--- | :--- | :--- |
| `File > Open` (`Ctrl+O`) | `.fxd` | Opens a saved Fola design project. |
| `File > Import XML...` (`Ctrl+I`) | `.xml` | Loads a plain XML UI file **directly onto the canvas** - a full `<FXD>` document, a bare `<Design>`, or loose elements under any root (`<UI>`, `<App>`, ...). |
| `File > Save` / `Save As...` (`Ctrl+S` / `Ctrl+Shift+S`) | `.fxd` | Saves the design in the project format. |
| `File > Export as XML...` (`Ctrl+Shift+E`) | `.xml` | Writes the design as a portable XML file. |
| `File > Examine XML` (`Ctrl+E`) | - | Opens the **popup** XML examiner for the current design (it is a viewer/editor, not a file loader). |

### Build per platform

| Platform | Command |
| :--- | :--- |
| **Windows** (PowerShell / cmd) | `cargo build --release` → `target\release\fola-xml-designer.exe` |
| **Linux** | `cargo build --release` → `target/release/fola-xml-designer` |
| **macOS** | `cargo build --release` → `target/release/fola-xml-designer` |

Linux notes:

- File dialogs use the XDG desktop portal, so they work on any desktop
  environment without extra libraries.
- The binary loads `libxkbcommon-x11` at runtime (standard on desktop
  installs). On a minimal VM/container install it with
  `sudo apt install libxkbcommon-x11-0` (or the equivalent for your distro).

### Tests

```bash
cargo test
```

46 unit tests cover the XML round-trip, motion tokens, smart-guide math,
expressive shape triangulation, the component library and the document model.

## The `.fxd` format (short tour)

```xml
<?xml version="1.0" encoding="UTF-8"?>
<FXD version="1.0">
  <Design name="Landing" width="1280" height="720"
          background="SURFACE" scheme="expressive" mode="light"/>
  <Motion>
    <Token name="expressive_fast_spatial" duration="350"
           bezier="0.42,1.67,0.21,0.90" spring="350,0.80"/>
  </Motion>
  <Components>
    <Component id="c_btn_filled" name="Filled Button" width="150" height="40">
      <Rect id="cf1" x="0" y="0" z="1" w="150" h="40" tonal="PRIMARY" radius="full"/>
      <Text id="cf2" x="8" y="10" z="2" w="134" h="20" text="Get started"
            on="ON_PRIMARY" role="LabelLarge" align="center"/>
    </Component>
  </Components>
  <Elements>
    <Text id="title" x="96" y="120" z="3" w="640" role="DisplayLarge"
          text="FolaMC" on="ON_SURFACE" weight="semibold"/>
    <Instance id="cta" x="96" y="290" z="3" w="150" h="40" component="c_btn_filled"/>
  </Elements>
  <Animate id="a1" target="title" token="expressive_default_spatial"
           opacity="0:1" offset_y="24:0"/>
</FXD>
```

- Colors are **M3 roles** (`tonal="PRIMARY"`, `on="ON_SURFACE"`, hex also allowed)
- Text sizes are **M3 type roles** (`role="DisplayLarge"`, or custom `fontSize`)
- Animations are `from:to` **spans** along **motion tokens**
  (`expressive_fast_spatial` 350ms, `expressive_default_spatial` 500ms,
  `expressive_slow_spatial` 650ms, `expressive_fast_effects` 150ms - the FolaMC
  curves, overshoot included)

Full reference: [docs/XML_SPEC.md](docs/XML_SPEC.md).

## Keyboard shortcuts

| Keys | Action |
| :--- | :--- |
| `V`/`M`, `H`, `R`, `O`, `T`, `L` | Move, Hand, Rect, Ellipse, Text, Line tools |
| Space / middle-drag | Pan - **Ctrl + scroll** zooms toward the cursor, plain scroll pans |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / Redo |
| `Ctrl+C` / `Ctrl+V` / `Ctrl+D` | Copy / Paste / Duplicate |
| `Ctrl+G` / `Ctrl+Shift+G` | Group / Ungroup |
| `Ctrl+Shift+K` | Make component from group |
| Arrows (+Shift) | Nudge 1px (10px) |
| `Enter` | Play all animations |
| `F` | Zoom to fit - `Del`/`Esc` delete / deselect |
| `Ctrl+S` / `Ctrl+Shift+S` | Save `.fxd` / Save As... |
| `Ctrl+O` / `Ctrl+I` | Open `.fxd` / Import `.xml` |
| `Ctrl+Shift+E` / `Ctrl+E` | Export as XML / Examine XML popup |

## Repository layout

```none
src/
├── main.rs / app.rs          # entry + application shell (commands, undo, playback)
├── document.rs / element.rs  # the design model: hierarchy, z, hit-testing
├── xml.rs                    # .fxd + .xml load / save / import / export (quick-xml)
├── library.rs                # pre-installed M3 Expressive components
├── motion.rs                 # M3E motion tokens + cubic-bezier sampler
├── color.rs / m3data.rs      # M3 Baseline + Expressive schemes (generated)
├── typography.rs             # M3 type roles
├── shapes.rs                 # squircle / cookie / burst / star / polygon + ear clipping
├── canvas.rs                 # the canvas: paint, tools, drag, snap, resize
├── guides.rs                 # smart alignment (snap + cross + lines)
├── animation.rs              # animation model, spans, playback
└── ui/                       # menubar, layers, library, inspector, timeline, XML examiner
assets/samples/landing.fxd    # bundled sample design (landing.xml = exported .xml copy)
assets/fonts/                 # Liberation Sans Bold (SIL OFL) for bold text
scripts/extract-m3-colors.py  # regenerates m3data.rs from gpui-kit-material
docs/XML_SPEC.md              # the .fxd format reference
```

## Credits

- The Material 3 Baseline / Expressive color data is extracted from
  [gpui-kit-material](https://github.com/mizorewww/gpui-kit-material) (MIT,
  (c) 2025 floor), resolved from Google's Material 3 (md3.io and the official
  Material 3 Figma kit) - the same scheme data [FolaMC](https://github.com/Fola-Org/FolaMC)
  renders with.
- Motion tokens and the cubic-bezier sampler mirror FolaMC's
  `src/lib/ui-kit/src/xml/motion.rs` (GPL-3.0).
- Bold font: Liberation Sans (SIL OFL 1.1).
- UI by [egui](https://github.com/emilk/egui) (MIT/Apache-2.0).

## License

GPL-3.0 - see [LICENSE](LICENSE).
