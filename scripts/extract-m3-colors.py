#!/usr/bin/env python3
"""Extract Material 3 Baseline + Expressive color schemes from gpui-kit-material
(the library FolaMC renders with) into a generated Rust data file.

Data source: https://github.com/mizorewww/gpui-kit-material (MIT, (c) 2025 floor),
itself resolved from the Google Material 3 (md3.io) and the official Material 3
Design Kit (Figma). Run from anywhere; writes src/m3data.rs into the repo root.
"""
import json
import re
import sys
import urllib.request
from pathlib import Path

COMMIT = "8c8f858c37d347209861c225febd68b4b0bef223"
BASE = f"https://raw.githubusercontent.com/mizorewww/gpui-kit-material/{COMMIT}"
DATA_URL = f"{BASE}/crates/color/src/themes/data.rs"
FIGMA_URL = f"{BASE}/crates/color/tests/fixtures/figma-baseline-colors.json"

# ThemeId::ALL order in crates/color/src/themes/mod.rs
THEMES = ["autumn", "baseline", "brownbeige", "content", "desert", "expressive",
          "fidelity", "forest", "fruitsalad", "highcontrast", "monochrome", "neutral",
          "ocean", "rainbow", "sageivory", "spring", "summer", "sunset", "tealcaramel",
          "vibrant"]
# ColorRole::REFERENCE_ROLES order (mod.rs), snake_case names
ROLES = ["error", "error_container", "info", "inverse_on_surface", "inverse_primary",
         "inverse_surface", "on_error", "on_error_container", "on_info", "on_primary",
         "on_primary_container", "on_primary_fixed", "on_primary_fixed_variant",
         "on_secondary", "on_secondary_container", "on_secondary_fixed",
         "on_secondary_fixed_variant", "on_success", "on_surface", "on_surface_variant",
         "on_tertiary", "on_tertiary_container", "on_tertiary_fixed",
         "on_tertiary_fixed_variant", "on_warning", "outline", "outline_variant",
         "primary", "primary_container", "primary_fixed", "primary_fixed_dim", "scrim",
         "secondary", "secondary_container", "secondary_fixed", "secondary_fixed_dim",
         "shadow", "success", "surface", "surface_bright", "surface_container",
         "surface_container_high", "surface_container_highest", "surface_container_low",
         "surface_container_lowest", "surface_dim", "surface_variant", "tertiary",
         "tertiary_container", "tertiary_fixed", "tertiary_fixed_dim", "warning"]


def fetch(url: str) -> str:
    with urllib.request.urlopen(url) as r:
        return r.read().decode()


def hexes(text: str):
    return [int(m, 16) for m in re.findall(r"0x([0-9a-fA-F]{6})\b", text)]


def main() -> None:
    data_rs = fetch(DATA_URL)
    values = hexes(data_rs)
    assert len(values) == len(THEMES) * 2 * 3 * len(ROLES), len(values)

    def chunk(theme: str, dark: bool) -> list[int]:
        base = THEMES.index(theme) * 6 * len(ROLES)
        off = (3 if dark else 0) * len(ROLES)
        return values[base + off: base + off + len(ROLES)]

    schemes = {
        "BASELINE_LIGHT": chunk("baseline", False),
        "BASELINE_DARK": chunk("baseline", True),
        "EXPRESSIVE_LIGHT": chunk("expressive", False),
        "EXPRESSIVE_DARK": chunk("expressive", True),
    }

    # The Figma Material 3 kit outranks md3.io for every baseline role it defines
    # (same override gpui-kit-material applies at runtime for ThemeId::Baseline).
    try:
        figma = json.loads(fetch(FIGMA_URL))
        rows = figma["rows"] if isinstance(figma, dict) and "rows" in figma else figma
        for row in rows:
            if row.get("theme") != "baseline":
                continue
            if row.get("contrast", "standard") != "standard":
                continue
            mode = row.get("mode", row.get("themeMode", ""))
            key = "BASELINE_DARK" if mode == "dark" else "BASELINE_LIGHT"
            for role, value in row.get("colors", {}).items():
                name = role.replace("-", "_").lower()
                if name in ROLES:
                    idx = ROLES.index(name)
                    v = int(value.lstrip("#"), 16)
                    schemes[key][idx] = v
        print("applied figma baseline overrides")
    except Exception as e:  # noqa: BLE001
        print(f"figma override skipped: {e}", file=sys.stderr)

    out = []
    out.append("//! GENERATED FILE - do not edit by hand.")
    out.append("//! Regenerate with scripts/extract-m3-colors.py.")
    out.append("//!")
    out.append("//! Material 3 Baseline and Expressive color schemes, role order")
    out.append("//! `ROLES`. Extracted from gpui-kit-material (MIT, (c) 2025 floor),")
    out.append("//! resolved from Google's Material 3 (md3.io + official Figma kit).")
    out.append("")
    out.append(f"pub const ROLES: [&str; {len(ROLES)}] = [")
    for r in ROLES:
        out.append(f'    "{r}",')
    out.append("];")
    out.append("")
    for name, vals in schemes.items():
        out.append(f"pub const {name}: [u32; {len(vals)}] = [")
        for i in range(0, len(vals), 8):
            out.append("    " + " ".join(f"0x{v:06x}," for v in vals[i:i + 8]))
        out.append("];")
        out.append("")

    dest = Path(__file__).resolve().parents[1] / "src" / "m3data.rs"
    dest.write_text("\n".join(out))
    print(f"wrote {dest} ({dest.stat().st_size} bytes)")

    # sanity print of a few key roles
    for name, scheme in schemes.items():
        m = {r: scheme[ROLES.index(r)] for r in
             ("primary", "on_primary", "surface", "on_surface", "primary_container")}
        print(name, {k: f"#{v:06x}" for k, v in m.items()})


if __name__ == "__main__":
    main()
