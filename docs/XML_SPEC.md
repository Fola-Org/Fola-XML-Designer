# The `.fxd` format - Fola XML Design

A `.fxd` file is a UTF-8 XML document whose root element is `<FXD>`. It
describes a UI design completely: the artboard, theming, motion tokens, a
component library, the element tree, and animations. Fola XML Designer opens
and saves this format; any other tool can read or generate it.

The vocabulary follows FolaMC's declarative XML screens: colors are Material 3
role names, text sizes are M3 type roles, and animations are `<Animate>`
entries with `from:to` property spans sampled along M3 Expressive motion
tokens.

## Document structure

```xml
<?xml version="1.0" encoding="UTF-8"?>
<FXD version="1.0">
  <Design .../>          <!-- artboard + theme, exactly one -->
  <Motion>...</Motion>   <!-- optional motion token table -->
  <Components>...</Components>  <!-- optional reusable components -->
  <Elements>...</Elements>      <!-- the element tree -->
  <Animate .../>         <!-- zero or more animations -->
</FXD>
```

### `<Design>`

| Attribute | Type | Default | Meaning |
| :-- | :-- | :-- | :-- |
| `name` | string | `Untitled` | Document / artboard name |
| `width` | number | `1280` | Artboard width in px |
| `height` | number | `720` | Artboard height in px |
| `background` | color | `SURFACE` | Artboard background |
| `radius` | number | `0` | Artboard corner radius (`full` allowed) |
| `scheme` | `baseline` \| `expressive` | `baseline` | M3 color scheme |
| `mode` | `light` \| `dark` | `light` | Light or dark scheme |

### `<Motion>` / `<Token>`

The motion token table. Tokens included in a document override the built-ins;
referenced by name from `<Animate token=...>`.

| Attribute | Meaning |
| :-- | :-- |
| `name` | Token name (e.g. `expressive_fast_spatial`) |
| `duration` | Curve duration in milliseconds |
| `bezier` | CSS-style control points `x1,y1,x2,y2` - values `> 1` create the expressive overshoot |
| `spring` | The spring the curve was resolved from: `response_ms,damping` |

Built-ins (always available, written into every saved document):

| token | bezier | duration | spring |
| :-- | :-- | :-- | :-- |
| `expressive_fast_spatial` | `0.42,1.67,0.21,0.90` | 350 ms | `350,0.80` |
| `expressive_default_spatial` | `0.38,1.21,0.22,1.00` | 500 ms | `500,0.80` |
| `expressive_slow_spatial` | `0.39,1.29,0.35,0.98` | 650 ms | `650,0.80` |
| `expressive_fast_effects` | `0.31,0.94,0.34,1.00` | 150 ms | `150,1.00` |
| `standard` | `0.2,0.0,0.0,1.0` | 300 ms | `300,1.0` |

### `<Components>` / `<Component>`

Reusable components. Children are elements with coordinates relative to the
component origin; ids only need to be unique within the document.

```xml
<Component id="c_btn" name="Filled Button" width="150" height="40">
  <Rect id="c1" x="0" y="0" z="1" w="150" h="40" tonal="PRIMARY" radius="full"/>
  <Text id="c2" x="8" y="10" z="2" w="134" h="20" text="Get started"
        on="ON_PRIMARY" role="LabelLarge" align="center"/>
</Component>
```

## Elements

Elements live under `<Elements>` (or inside `<Component>` / `<Group>`). The
tag name selects the kind: `Rect`, `Ellipse`, `Line`, `Text`, `Image`,
`Group`, `Instance`, `Squircle`, `Cookie`, `Burst`, `Star`, `Polygon`.
`Group` elements contain their children nested - child coordinates are
relative to the group.

### Common attributes

| Attribute | Type | Default | Meaning |
| :-- | :-- | :-- | :-- |
| `id` | string | auto | Unique element id (animation targets reference it) |
| `name` | string | kind | Layer name |
| `x`, `y` | number | `0` | Position, relative to the parent group |
| `z` | integer | auto | Paint order among siblings (ascending) |
| `w`, `h` | number | per kind | Size |
| `rotation` | number | `0` | Degrees, clockwise, around the element center |
| `opacity` | 0..1 | `1` | Paint opacity multiplier |
| `visible` | bool | `true` | Visibility (also inherited from parents) |
| `locked` | bool | `false` | Excludes the element from selection |
| `tonal` | color | per kind | Fill color |
| `stroke` | color | none | Outline color |
| `strokeWidth` | number | `0` | Outline width in px |
| `radius` | number \| `full` | `0` | Corner radius (Rect/Image) |

### Kind-specific attributes

| Kind | Attributes |
| :-- | :-- |
| `Text` | `text` (or element text content), `role` (M3 type role), `fontSize`, `weight` (`normal|medium|semibold|bold`), `bold`, `italic`, `on` (text color), `align` (`left|center|right`), `valign` (`top|center|bottom`), `lineHeight` |
| `Image` | `src` - path to a PNG/JPEG; missing files render a placeholder frame |
| `Instance` | `component` - the referenced `<Component id>` |
| `Squircle` | `exponent` - 2 = ellipse, 4 = classic squircle, higher = more expressive |
| `Cookie` | `sides` - scallop count (default 9; M3 also uses 12) |
| `Burst` | `sides` - soft spike count (default 12) |
| `Star` | `sides` - spike count (default 5) |
| `Polygon` | `sides` - edge count (default 3) |
| `Line` | `w` is the segment length; the element's `rotation` sets the direction, drawn through the bbox center |
| `Group` | nests child elements |

### Colors

Either an M3 role name in any spelling (`SURFACE`, `on-surface`,
`OnSurfaceVariant`, `surface_container_highest`) or a hex literal
(`#RRGGBB` / `#AARRGGBB`). Empty or `none` means transparent. Roles resolve
against the document's scheme + mode, so switching `scheme`/`mode` re-themes
the entire design.

### Type roles

`DisplayLarge`(57) `DisplayMedium`(45) `DisplaySmall`(36) `HeadlineLarge`(32)
`HeadlineMedium`(28) `HeadlineSmall`(24) `TitleLarge`(22) `TitleMedium`(16)
`TitleSmall`(14) `BodyLarge`(16) `BodyMedium`(14) `BodySmall`(12)
`LabelLarge`(14) `LabelMedium`(12) `LabelSmall`(11). Use `role="none"` (or
`fontSize` alone) for a custom size.

## Animations

Each `<Animate>` targets one element by `id` and animates every listed
property from `from` to `to` along a motion token - one animation, one
clock, exactly like FolaMC's XML screens.

```xml
<Animate id="a1" name="Title rise"
        target="title"
        token="expressive_default_spatial"
        duration="500"          <!-- optional: overrides the token duration -->
        delay="0"               <!-- ms before the curve starts -->
        trigger="onLoad"        <!-- onLoad | loop | onClick | onHover -->
        enabled="true"
        opacity="0:1"
        offset_y="24:0"
        scale="0.9:1"/>
```

Animatable properties (all written as `from:to`):

| Property | Unit | Notes |
| :-- | :-- | :-- |
| `opacity` | 0..1 | Multiplies the element's own opacity |
| `offset_x`, `offset_y` | px | Position offset (stacks on x/y) |
| `rotation` | degrees | Adds to the element rotation |
| `scale` | factor | Uniform size multiplier |
| `radius` | px | Corner radius morph (Rect/Image) |
| `width`, `height` | px | Size interpolation |

The eased progress overshoots past 1.0 on the expressive tokens - that
overshoot *is* the M3 Expressive bounce - and settles back to the `to` value.
`loop` triggers repeat forever (`onClick` / `onHover` are reserved for the
runtime host, like FolaMC's renderer).

## Example

See [`assets/samples/landing.fxd`](../assets/samples/landing.fxd) for a
complete document using components, instances, expressive shapes, and five
animations - it is the file the app loads on first run.
[`assets/samples/landing.xml`](../assets/samples/landing.xml) is the same
design exported as a plain `.xml` file, for trying `File > Import XML`.

## Files: .fxd and .xml

`.fxd` is the **project** format that `Open` reads and `Save` writes.
`.xml` is the interchange format that `Export as XML...` writes and
`Import XML...` reads. The XML content is the same; only the extension and
the entry point differ:

| Command | Extension | Behavior |
| :-- | :-- | :-- |
| `Open` (`Ctrl+O`) | `.fxd` | Loads an `<FXD>` document and links the file for saving. |
| `Import XML...` (`Ctrl+I`) | `.xml` | Loads the file **as a design onto the canvas** - never into the examiner. |
| `Save` / `Save As...` | `.fxd` | Writes the project file. |
| `Export as XML...` (`Ctrl+Shift+E`) | `.xml` | Writes a portable XML copy of the design. |
| `Examine XML` (`Ctrl+E`) | - | Opens a separate popup window that shows/edits the XML of the design currently open. |

`Import XML` is lenient on purpose. Any of the following loads as a design:

- a full `<FXD>` document (same as a `.fxd`),
- a bare `<Design>` root (with `<Elements>`, `<Components>`, `<Motion>`,
  `<Animate>` children),
- sections under any other root, e.g. `<UI><Elements>...</Elements></UI>`,
- loose elements under any root, e.g. `<UI><Rect/><Text/></UI>`,
- a single element document, e.g. `<Rect .../>`.

Attributes on a foreign root named `name`, `width`, `height`, `background`,
`radius`, `scheme` and `mode` configure the artboard. Unknown tags are kept
out of the design and reported as warnings.

## Tooling notes

- The parser reports unknown tags/attributes and malformed values as
  line-numbered diagnostics (the XML Examiner window shows them), but stays
  lenient: a document with warnings still opens.
- Saving pretty-prints with 2-space indentation and writes the full motion
  table, so files are diff-friendly.
- `m3data.rs` (the Baseline + Expressive schemes) is generated by
  `scripts/extract-m3-colors.py` from
  [gpui-kit-material](https://github.com/mizorewww/gpui-kit-material)'s theme
  data - the same colors FolaMC renders with.
