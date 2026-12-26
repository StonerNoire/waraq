# ورق (Waraq)

An Arabic screenwriting app for macOS 12 and later. Native Swift: AppKit for the page, SwiftUI around it.

The page format is defined in [docs/STANDARD.md](docs/STANDARD.md).

## Install

For Intel Macs. Download **Waraq.dmg** from the [latest release](../../releases/latest), drag the app to Applications, then right-click it and choose **Open**.

This is an early version. Keep a copy of anything important.

## Build

On the Mac, with Apple's Command Line Tools installed (`xcode-select --install`):

```bash
./scripts/build-app.sh
```

This creates `build/Waraq.app`. `swift test` runs the tests, and needs the full Xcode.

## Keys

| | |
|---|---|
| Return / Tab | Next element. The bar at the bottom shows where each one leads |
| Shift-Return | New line inside the same element |
| ⌘1 to ⌘8 | Choose an element directly |
| ⌘K / ⇧⌘K | Checker / fix everything it is sure about |
| ⌘U, ⌘L, ⌘T | Characters, scene list, title page |
| ⌥⌘1 / ⌥⌘2 | Write / cards |
| ⇧⌘D | Focus mode (Esc leaves it) |
| ⇧⌘I / ⌘E | Import / export PDF |

## Layout

- `Sources/WaraqCore`: the standard, pagination, checker, autocomplete, and Word, Final Draft and Fountain/Hekaya conversion. No AppKit, so it builds and tests on Linux too.
- `Sources/Waraq`: the Mac app.

Fonts are under the SIL Open Font License; the licences are in `Resources/Fonts`.
