# StarCraft: Brood War Bot (Rust / BWAPI)

This repository implements an autonomous bot for StarCraft: Brood War (SC:BW) built using Rust, wapi-rs, and wapi-sys over the C ABI wrapper BWAPI-C, following the architecture outlined in [brain.md](brain.md).

---

## 🏗️ Architecture Stack

`
StarCraft.exe (32-bit Win32)
   ▲  Injected via BWAPI injector (BWAPI.dll)
   │
BWAPI (C++)
   ▲  Flat extern "C" ABI / opaque pointers
   │
BWAPI-C (C)
   ▲  Rust raw FFI bindings
   │
bwapi-sys (Rust)
   ▲  Idiomatic, safe Rust API (EventHandler, Game, Unit, Player)
   │
bwapi-rs (Rust)
   ▲
starcraft-bot (Rust cdylib) -> exports gameInit & newAIModule
`

---

## 📁 Repository Layout

- rain.md: Complete architectural guide and workflow specification.
- starcraft-bot/: Main bot crate (exports gameInit and 
ewAIModule, implements EventHandler).
- wapi-rs/: High-level idiomatic Rust wrapper crate for the StarCraft game state and unit controls.
- wapi-sys/: Raw FFI binding crate linked against the vendored BWAPIC 32-bit binaries.
- wapi-c/: Reference C headers and wrapper source code.
- uild.ps1: Automated build & packaging script producing ready-to-deploy .dll files in dist/bwapi-data/.
- dist/: Generated output containing the compiled bot DLL (StarCraftBot.dll / Dll.dll), BWAPIC.dll, and BWAPI.dll.

---

## 🚀 Building the Bot

### Prerequisites
1. **Rust toolchain** with the i686-pc-windows-gnu target:
   `powershell
   rustup target add i686-pc-windows-gnu
   `
2. **MinGW / LLVM-MinGW** (32-bit toolchain):
   Installed automatically via winget install MartinStorsjo.LLVM-MinGW.MSVCRT.

### Build Command
Simply run the automated build script:
`powershell
powershell -ExecutionPolicy Bypass -File .\build.ps1
`
Or with cargo:
`powershell
cargo build --package starcraft-bot --release --target i686-pc-windows-gnu
`

---

## 🎮 Deployment & Running

1. Copy the contents of dist/bwapi-data/ (StarCraftBot.dll, BWAPIC.dll, BWAPI.dll) into your StarCraft installation's wapi-data/ folder:
   `
   <StarCraft_Directory>/bwapi-data/
   ├── StarCraftBot.dll
   ├── BWAPIC.dll
   ├── BWAPI.dll
   └── bwapi.ini
   `
2. In <StarCraft_Directory>/bwapi-data/bwapi.ini, set:
   `ini
   [ai]
   ai = bwapi-data/StarCraftBot.dll
   `
3. Launch StarCraft using Chaoslauncher (with BWAPI Injector enabled) or via wheadless.exe / OpenBW:
   `powershell
   bwheadless.exe -e StarCraft.exe -l bwapi-data/BWAPI.dll --headful
   `
4. Observe the HUD overlay in the top-left corner displaying FPS, APM, and frame count, and watch your workers automatically gather minerals and depots train new workers!
