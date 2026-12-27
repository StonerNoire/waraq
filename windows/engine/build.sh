#!/bin/bash
# Builds app/engine.wasm from the same Swift sources as the Mac app.
# Needs the SwiftWasm 5.10 toolchain (github.com/swiftwasm/swift/releases): SWIFTWASM=/path/to/toolchain/usr/bin
set -euo pipefail
cd "$(dirname "$0")/../.."
"${SWIFTWASM:?set SWIFTWASM to the toolchain\'s usr/bin}/swiftc" -target wasm32-unknown-wasi -static-stdlib -O -wmo -parse-as-library -module-name WaraqEngine \
  Sources/WaraqCore/*.swift windows/engine/Bridge.swift \
  -Xclang-linker -mexec-model=reactor -Xlinker --export=waraq_alloc -Xlinker --export=waraq_call -Xlinker --strip-all \
  -o windows/app/engine.wasm
ls -l windows/app/engine.wasm
