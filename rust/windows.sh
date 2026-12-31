#!/bin/bash
# Builds Waraq for Windows on Linux: three programs (64-bit, 32-bit, ARM) and one installer that picks the right one.
# Needs: rustup, gcc-mingw-w64, nsis, python3. For ARM it fetches llvm-mingw once, into target/.
set -euo pipefail
cd "$(dirname "$0")"; mkdir -p out target; V="$(sed -n 's/^version = "\(.*\)"/\1/p' app/Cargo.toml | head -1)"; L=llvm-mingw-20251216-ucrt-ubuntu-22.04-x86_64
if [ ! -d "target/$L" ]; then
  curl -fsSL --retry 3 -o target/llvm.txz "https://github.com/mstorsjo/llvm-mingw/releases/download/20251216/$L.tar.xz"
  echo "db561734a05eb4a0695d5e901aadd6c1cda74bba4c9e102b677f81c6fd59849a  target/llvm.txz" | sha256sum -c --quiet; tar xf target/llvm.txz -C target; rm target/llvm.txz
fi
rustup target add --toolchain stable aarch64-pc-windows-gnullvm >/dev/null 2>&1; cargo --version >/dev/null
one() { cargo build --release --locked -p waraq --bin waraq --target "$1-pc-windows-gnu" --target-dir "target/win-$1"; cp "target/win-$1/$1-pc-windows-gnu/release/waraq.exe" "out/$1.exe"; }
arm() {
  PATH="$PWD/target/$L/bin:$PATH" CARGO_TARGET_AARCH64_PC_WINDOWS_GNULLVM_LINKER=aarch64-w64-mingw32-clang RUSTFLAGS="-C target-feature=+crt-static" \
    cargo +stable build --release --locked -p waraq --bin waraq --target aarch64-pc-windows-gnullvm --target-dir target/win-arm; cp target/win-arm/aarch64-pc-windows-gnullvm/release/waraq.exe out/aarch64.exe
}
one x86_64 & a=$!; one i686 & b=$!; arm & c=$!; wait $a; wait $b; wait $c
python3 -I app/licences.py x86_64-pc-windows-gnu > out/licences.txt
python3 -I app/windows/check-imports.py out/x86_64.exe out/i686.exe
makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$V" -DOUT="$PWD/out" app/windows/installer.nsi
ls -l out/Waraq-Windows.exe
