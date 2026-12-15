# wlrun

**wlrun** is a low-level Wayland runner and sub-pixel terminal compositor/renderer that executes Wayland client applications without requiring a full desktop environment, X11 session, or traditional window manager. Instead, it bridges low-level Wayland surfaces, buffers, and input events directly to a terminal emulator using Unicode sub-pixel cell encoding (**Octant**, **Sextant**, **Braille**) as well as a **1-bit monochrome** processing pipeline.

---

## Overview

Desktop graphical stacks typically couple Wayland clients to full display servers, compositor shells, and graphical seats. **wlrun** is designed for environments where you want to run Wayland clients and inspect or interact with their visual output directly inside a terminal (`stdout`/`stdin`)—such as headless Linux setups, minimal TTY/framebuffer sessions, remote/SSH terminals, or mobile terminal environments like **Termux**.

### Key Capabilities

- **Desktop-Free Execution:** Runs Wayland clients without requiring a desktop environment or graphical display manager.
- **Low-Level Wayland & Shim Layer:** Interacts with low-level Wayland surface buffers and presentation flow (including local shim/compositor components such as `anland` when present) and translates framebuffer output into terminal cells.
- **Sub-Pixel Unicode Glyph Encoding:**
  - **Octant (`2×4` sub-pixels per cell):** Maps `2×4` pixel blocks onto Unicode block and octant code points (`U+2580`–`U+259F`, `U+1CD00`–`U+1FBE7`), supporting fast `O(N)` fixed-point (`RECIP`) clustering as well as exact two-cluster evaluation.
  - **Sextant (`2×3` sub-pixels per cell):** Encodes `2×3` sub-pixel cells using Unicode sextant glyphs (`U+1FB00`–`U+1FB3B`).
  - **Braille (`2×4` sub-pixels per cell):** Encodes `2×4` sub-pixel patterns into Braille glyphs (`U+2800`–`U+28FF`) for broad terminal compatibility.
- **1-Bit Monochrome Pipeline:** Provides a high-contrast 1-bit rendering mode built around percentile auto-levels, `8×8` CLAHE local contrast enhancement, `8×8` Bayer ordered dithering, morphological black-hat and top-hat stroke extraction with Otsu thresholding and coherent stroke filtering, and `3×3` despeckling.
- **Terminal & Color Optimization:** Supports TrueColor (`24-bit`), 256-color, 16-color, and monochrome output with ANSI state caching, differential cell updates, and synchronized output (`?2026h` / `?2026l`) to minimize flicker and bandwidth.

---

## Architecture

```text
+-----------------------------------------------------------------------+
|                        Wayland Client / App                           |
+-----------------------------------------------------------------------+
                                   |
                     Wayland Protocol / Shim Layer
                  (Buffers, surfaces, and input events)
                                   v
+-----------------------------------------------------------------------+
|                      wlrun Core & Frame Pipeline                      |
|  - Buffer ingestion & grid scaling                                    |
|  - Sub-pixel mode selection (Octant 2x4 / Sextant 2x3 / Braille)     |
|  - Color clustering (Fast O(N) / Exact) or 1-Bit monochrome path     |
+-----------------------------------------------------------------------+
                                   |
                Differential ANSI + Synchronized Output
                                   v
+-----------------------------------------------------------------------+
|               Terminal Emulator (TTY / Termux / SSH)                  |
+-----------------------------------------------------------------------+
```

### Repository Structure

- `src/` — Rust source modules handling terminal rendering, color/monochrome pipelines, terminal input/events, and Wayland/shim integration.
- `Cargo.toml` & `Cargo.lock` — Rust package configuration and dependency lockfile.
- `run-termux.sh` — Launch helper script tailored for Termux environments.
- `LICENSE` — Project license (`CC BY 4.0`).

Local/untracked paths kept outside Git via `.gitignore`:

---

## Rendering Modes & Pipelines

### Sub-Pixel Cell Geometries

| Mode | Sub-Pixel Grid | Best Use Case |
| :--- | :---: | :--- |
| **Octant** | `2×4` | Sharpest general UI, window, and graphic rendering with balanced aspect ratio |
| **Sextant** | `2×3` | Compact `2×3` sub-cell grid for terminals/fonts tuned for sextants |
| **Braille** | `2×4` | High-density dot/line representation across terminals with wide Braille font support |

### Color vs. 1-Bit Monochrome

- **Color Pipeline:** Quantizes foreground/background colors per cell using fast `O(N)` fixed-point (`RECIP`) clustering by default for low latency, with an exact clustering mode when higher color accuracy is desired.
- **1-Bit Monochrome Pipeline:** Normalizes dynamic range via percentile stretching and `8×8` CLAHE, applies `8×8` Bayer dithering, extracts dark/light strokes via morphological black-hat/top-hat operations with Otsu thresholds and connected-component stroke filtering, and cleans isolated noise with a `3×3` filter.

---

## Building

### Prerequisites

- Rust toolchain (`rustc` and `cargo`)
- A UTF-8 terminal emulator with a font covering block elements, Braille, and Unicode octants/sextants for best visual fidelity
- Any platform/Wayland libraries required by your environment

### Build Commands

```bash
# Build debug binary
cargo build

# Build optimized release binary
cargo build --release
```

---

## Running

### Standard Run

```bash
./target/release/wlrun
```

### Termux Run

```bash
./run-termux.sh
```

## Help (`--help`)

```text
wlrun v0.2.1 — GYROING Wayland Text Graphic Buffer (@gyroing : github)

USAGE:
wlrun [OPTIONS]                       Open built-in fuzzel-style App Drawer
wlrun [OPTIONS] [--] <COMMAND> [ARGS...]

RENDER OPTIONS:
-r, --render <octant|sextant|braille> Sub-pixel glyph format (default: octant)
octant  = 2x4 subpixels (Unicode 16, 256 states)
sextant = 2x3 subpixels (Unicode 13, 64 states)
braille = 2x4 subpixels (Unicode Braille, 256 states)
-c, --color <24bit|256|16|mono> Terminal color backend (default: auto-detect)
mono = 1-bit C99 octant1bit algorithm (CLAHE + strokes)
--exact                    Use exhaustive optimal clustering (127/31 partitions)
--scale <1|2>              Logical Wayland scale factor (default: 1)
--nosplash, --no-splash    Skip the GYROING ASCII startup splash screen

INPUT & LANGUAGE OPTIONS:
-l, --lang <fa|ar>             Optional second keyboard language (default: English only)
When set, toggle English <-> Second Language with:
Alt+Shift (CSI u), Alt+Space, Alt+\, or Ctrl+Space
Direct UTF-8 input (phone/host keyboard) always works.
--hold-ms <MS>             Key hold duration for terminal games (default: 65)
--timezone <ZONE>          Set timezone (e.g. Asia/Tehran) for drawer & apps
--calendar <TYPE>          Drawer calendar: gregorian, shamsi, or ghamari

BACKEND & DIAGNOSTIC OPTIONS:
--x11                      Force app to use X11/XWayland backend
--no-xwayland              Do not launch Xwayland automatically
--log <FILE>               Save target app stderr to FILE (default: /tmp/wlrun-<pid>.log)
-applist, --applist        List graphical apps with icons and exit
-h, --help                     Show this comprehensive help message
-V, --version                  Show version information

RUNTIME HOTKEYS:
Alt+Shift+A                    Toggle App Drawer overlay (fuzzel-style)
Alt+Shift+N / P                Cycle Next / Previous open window
Alt+Shift+W                    Close active window
Alt+Shift+Q  or  Ctrl+]        Open Exit dialog (Confirm / Cancel / Reboot / Power Off)
Alt+Shift+L / Ctrl+Space       Switch English <-> Second Language (if --lang is set)
Alt+Shift+C / X / V            Copy / Cut / Paste
Alt+Shift+R                    Synthetic Right-Click at cursor

ENVIRONMENT VARIABLES:
WLRUN_RENDER=octant|sextant|braille  Default render format
WLRUN_COLOR=24bit|256|16|mono  Default color mode
WLRUN_EXACT=1                  Enable exact clustering by default
WLRUN_HOLD_MS=65               Default game key hold duration in ms
WLRUN_TIMEZONE=Asia/Tehran     Default timezone
WLRUN_CALENDAR=shamsi          Default drawer calendar (gregorian|shamsi|ghamari)

EXAMPLES:
wlrun chocolate-doom -iwad ~/doom1.wad
wlrun --render sextant --color 256 chocolate-doom -iwad ~/doom1.wad
wlrun --color mono --lang fa firefox
wlrun --lang fa foot
wlrun --x11 xterm
```


## License

This project is licensed under the **Creative Commons Attribution 4.0 International License (CC BY 4.0)**. See the [LICENSE](LICENSE) file for full license terms.
