# ورق (Waraq)

An Arabic screenwriting app for macOS 10.15 and later, Windows 7 and later, and Linux. The Mac app is native Swift: AppKit for the page, SwiftUI around it. The Windows and Linux app is native Rust and needs about 50 MB of memory on Windows and 20 MB on Linux. Both follow the same rules and break pages the same way.

The page format is defined in [docs/STANDARD.md](docs/STANDARD.md).

## Install

**Windows:** download **Waraq-Windows.exe** from the [latest release](../../releases/latest) and run it. It isn't signed, so Windows may warn you: choose **More info**, then **Run anyway**.

**Mac:** for Intel and Apple silicon Macs on macOS 10.15 Catalina or later. Download **Waraq.dmg** from the [latest release](../../releases/latest), drag the app to Applications, then right-click it and choose **Open**.

**Linux:** pick one from the [latest release](../../releases/latest). `x86_64` is an ordinary 64-bit PC, `i686` a 32-bit PC, `aarch64` 64-bit ARM, `armv7` 32-bit ARM, `riscv64` RISC-V.

| Your system | File | Install |
|---|---|---|
| Any, with Flatpak (64-bit) | `.flatpak` | `flatpak install --user ./Waraq-Linux-x86_64.flatpak` |
| Debian, Ubuntu, Mint | `.deb` | `sudo apt install ./Waraq-Linux-x86_64.deb` |
| Fedora | `.rpm` | `sudo dnf install ./Waraq-Linux-x86_64.rpm` |
| Arch, Manjaro | `.pkg.tar.zst` | `sudo pacman -U Waraq-Linux-x86_64.pkg.tar.zst` |
| Any, without installing | `.AppImage` | `chmod +x` it, then open it |
| Any, for you alone | `.tar.gz` | unpack it and run `./install.sh` |

It runs on systems from about Ubuntu 18.04 (2018) on. Print opens the script in your PDF viewer.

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

In `rust`: `cargo +stable run --release -p waraq` runs the app (on Linux too), `cargo +stable test --release` tests it, and `./windows.sh` makes the installer in `rust/out`, on Linux with `gcc-mingw-w64` and `nsis`. Rust stays at 1.77.2, the last version whose programs start on Windows 7; only the ARM build uses a newer one, since those PCs begin at Windows 10.

### Linux

In `rust`: `./linux.sh` makes every package in `rust/out/linux`, and `./linux.sh x86_64` those for one kind of processor. Its first lines list what it needs. The Linux programs are built with the current Rust and only need glibc; X11 and Wayland are loaded when the app starts.

## Keys

On Windows and Linux, use Ctrl for ⌘ and Alt for ⌥.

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
- `rust/core`: the same engine in Rust. `rust/app`: the Windows and Linux app.

## Licence

Waraq is free software, under the [GNU General Public License](LICENSE), version 3 or later. You can use, study, change and share it. If you share a changed version, share its source code under the same licence. It comes without any warranty. Scripts you write with it are entirely yours.

Fonts are under the SIL Open Font License; the licences are in `Resources/Fonts`. The Windows and Linux packages add the licences of the Rust libraries it uses.
