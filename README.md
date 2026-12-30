# ورق (Waraq)

An Arabic screenwriting app for macOS 10.15 and later, and for Windows 10 and 11. The Mac app is native Swift: AppKit for the page, SwiftUI around it. The Windows app runs the same Swift engine, compiled to WebAssembly, so both break pages the same way.

The page format is defined in [docs/STANDARD.md](docs/STANDARD.md).

## Install

**Windows:** download **Waraq-Windows.exe** from the [latest release](../../releases/latest) and run it. It isn't signed, so Windows may warn you: choose **More info**, then **Run anyway**.

**Mac:** for Intel and Apple silicon Macs on macOS 10.15 Catalina or later. Download **Waraq.dmg** from the [latest release](../../releases/latest), drag the app to Applications, then right-click it and choose **Open**.

This is an early version. Keep a copy of anything important.

## Import

Word (docx), PDF, Final Draft (fdx), Fountain, Hekaya and plain text. A PDF is read by the shape of its letters where a program stored the wrong ones behind them, which is common with Arabic. Scanned pages, files with a password and old .doc files can't be read, and Waraq says so. Underline and strikethrough don't come through from a PDF.

## Build

On the Mac, with Apple's Command Line Tools installed (`xcode-select --install`):

```bash
./scripts/build-app.sh
```

This creates `build/Waraq.app`. `swift test` runs the tests, and needs the full Xcode.

### Windows

In `windows/app`: `npm ci`, then `npm start` to run it, `npm test` to test it (needs Playwright) or `npm run dist` for the installer. After changing `Sources/WaraqCore`, rebuild the engine with `windows/engine/build.sh`.

## Keys

On Windows, use Ctrl for ⌘ and Alt for ⌥.

| | |
|---|---|
| Return / Tab | Next element. The bar at the bottom shows where each one leads |
| Shift-Return | New line inside the same element |
| ⌘1 to ⌘8 | Choose an element directly |
| ⌘K / ⇧⌘K | Checker / fix everything it is sure about |
| ⌘B / ⌘U / ⇧⌘X | Bold, underline, strikethrough |
| ⇧⌘B, ⌘] , ⌘[ | Bookmark, next, previous (Windows: Ctrl+F2, F2, Shift+F2) |
| ⌘\\ | Split view |
| ⌥⌘U, ⌘L, ⌘T | Statistics, scene list, title page |
| ⌥⌘1 / ⌥⌘2 | Write / cards |
| ⇧⌘D | Focus mode (Esc leaves it) |
| ⇧⌘I / ⌘E | Import / export PDF |

## Layout

- `Sources/WaraqCore`: the standard, pagination, checker, autocomplete, and Word, PDF, Final Draft and Fountain/Hekaya conversion. No AppKit, so it builds and tests on Linux too.
- `Sources/Waraq`: the Mac app.
- `windows`: the Windows app, and the bridge to the shared engine.

Fonts are under the SIL Open Font License; the licences are in `Resources/Fonts`.
