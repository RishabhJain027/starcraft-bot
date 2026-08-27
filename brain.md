# StarCraft: Brood War Bot — Build Algorithm & Workflow (Rust / C / BWAPI-C)

> Source basis: "A bot for Starcraft in Rust, C or any other language" (Habr, humbug/Roman Proskuryakov,
> translation of original by Roman Proskuryakov / Halt, 2019). This file distills that article into an
> actionable algorithm + workflow + reference code you can feed to an agent (e.g. "Antigravity") to
> reproduce the project. Original repos referenced throughout — clone them for full, current source:
> - https://github.com/bwapi/bwapi (the base C++ API + injector)
> - https://github.com/RnDome/bwapi-c (C wrapper over BWAPI)
> - https://github.com/RnDome/bwapi-sys (raw Rust FFI bindings, generated w/ bindgen)
> - https://github.com/RnDome/bwapi-rs (idiomatic/high-level Rust API)
> - http://openbw.com/ (open-source reimplementation, needed for non-Windows builds)

---

## 0. Mental model — why this is hard

StarCraft: Brood War (SC:BW) is a ~20-year-old closed-source Windows game with no native
scripting API. All bot frameworks work by **injecting a DLL into the game process** at
runtime. That DLL implements a small set of callback functions the game calls every frame
("module" style bots) or connects to via named pipes ("client" style bots — not covered here).

The stack, bottom-up:

```
StarCraft.exe (or OpenBW)
   ▲  loaded via BWAPI injector (BWAPI.dll)
   │
BWAPI (C++)         <- reversed engine hooks: unit control, vision, pathing, game state
   ▲  extern "C" opaque-pointer wrapper
   │
BWAPI-C (C)         <- 554 wrapped methods, opaque pointers, C vtable trick
   ▲  bindgen-generated raw FFI
   │
bwapi-sys (Rust)    <- unsafe extern "C" fn declarations only, no ergonomics
   ▲  hand-written idiomatic wrapper
   │
bwapi-rs (Rust)     <- safe(ish) structs/enums/traits, e.g. EventHandler, Game::get()
   ▲
Your bot logic      <- EventHandler impl: on_frame(), on_start(), give_orders(), etc.
```

You can stop at any layer (write directly against BWAPI-C in C, or go all the way up to
idiomatic Rust). The algorithm below builds the stack top-down conceptually but you implement
it bottom-up.

---

## 1. High-level algorithm (language-agnostic)

```
ALGORITHM: build_and_run_bwapi_bot()

1. ACQUIRE FFI SURFACE
   a. If target language is C++          -> use BWAPI directly, skip to step 4.
   b. If target language is C            -> use/extend BWAPI-C (opaque-pointer C API).
   c. If target language is Rust/Python/  -> generate FFI bindings on top of BWAPI-C
      Ruby/PHP/Java/etc. via a *-sys crate/module using bindgen (or your language's
      C-binding generator), because BWAPI-C already exports a flat, mangling-free,
      cdecl C ABI.

2. GENERATE / WRITE LOW-LEVEL BINDINGS (the "*-sys" layer)
   a. Concatenate all BWAPI-C headers into one entry header (e.g. BWAPI.h).
   b. Run bindgen (or equivalent) against it:
        bindgen BWAPI.h -o lib.rs \
          --opaque-type ".+_" \
          --blacklist-type "std.*|__.+|.+_$|Game_v(Send|Print|Draw).*|va_list|.+_t$" \
          --no-layout-tests \
          --no-derive-debug \
          --raw-line "#![allow(improper_ctypes, non_snake_case)]" \
          -- -I<path-to-bwapi-c>/include
   c. Post-process opaque pointer typedefs (e.g. via a `sed` pass turning
      `typedef struct Foo_ Foo;`-style forward decls into clean opaque marker structs).
   d. Set up a build script (`build.rs` in Rust) that either:
        - downloads a prebuilt BWAPIC.dll for Windows targets, or
        - builds BWAPI-C from source (against OpenBW) for non-Windows targets.

3. WRAP THE RAW BINDINGS IN AN IDIOMATIC API (the "*-rs" / high-level layer)
   a. Value types (structs with no identity, e.g. Color, Position) -> convert with
      `From`/`Into` between the `#[repr(C)]` FFI struct and an idiomatic enum/struct.
   b. Opaque/reference types (Player, Unit, Game) -> wrap the raw pointer in a
      newtype struct, e.g. `struct Player(*mut sys::Player);`, and implement methods
      that call the corresponding `Xxx_getYyy(self_: *mut Xxx)` FFI function inside
      an `unsafe {}` block, converting the result with `.into()`.
   c. Provide a global accessor, e.g. `Game::get()`, backed by the pointer set in
      `gameInit`.
   d. Define an `EventHandler` trait (or equivalent interface) mirroring the C vtable's
      onXXXX callback names.

4. IMPLEMENT THE MODULE ENTRY POINTS
   Every BWAPI module (regardless of language) must export exactly two C-ABI functions:
     - `gameInit(void* game)`   -> stash the game pointer globally (BWAPIC_setGame).
     - `newAIModule() -> void*` -> allocate your module object, attach a vtable of
       onXXXX callbacks, and return a pointer BWAPI can call back into.

5. IMPLEMENT BOT LOGIC INSIDE THE CALLBACKS
   Minimum viable bot:
     - on_start   -> send a chat message / log to confirm injection worked.
     - on_frame   -> called every game frame; this is your main loop. Read game
       state (units, resources, enemies) and issue orders (move/attack/train/build).
   Typical "economy bot" loop inside on_frame:
     for each unit you own:
       if unit is a worker (SCV / Drone / Probe):
         if idle:
           if carrying resources -> return_cargo()
           else -> right_click(nearest mineral patch)
       if unit is a resource-producing structure (Command Center / Nexus / Hatchery):
         train(matching worker type)

6. CROSS-COMPILE FOR WINDOWS (SC:BW is Win32-only; commonly built on Linux via MinGW)
     C example:
       i686-w64-mingw32-gcc -mabi=ms -shared -o Dll.dll Dll.c -I<bwapi-c>/include \
         -L. -lBWAPIC
     Rust example:
       cargo build --example dll --target=i686-pc-windows-gnu

7. DEPLOY & RUN
     cp Dll.dll  <StarCraft-install>/bwapi-data/
     cd <StarCraft-install>
     wine bwheadless.exe -e StarCraft.exe -l bwapi-data/BWAPI.dll --headful
   (drop `wine` on native Windows). BWAPI.dll is the actual injector; your Dll.dll is
   the AI module it loads.

8. ITERATE
   Add more onXXXX handlers, build order logic, scouting, combat micro, etc. Test via
   local play, then against BWAPI ladder bots or the SSCAIT/AIIDE tournament formats.
```

---

## 2. Key implementation techniques (the "tricks" that make cross-language bots possible)

### 2.1 `extern "C"` — defeating C++ name mangling
Wrapping C++ declarations in `extern "C" { ... }` forces the compiler to emit unmangled,
cdecl-compatible symbol names, so other languages' FFI can call them directly.

### 2.2 Opaque pointers — hiding C++ layout/inheritance from C
Declare a type in the public C header without its definition; only pointers to it are legal.
The real struct/class stays fully defined in the `.cpp` file.

```c
// C header — caller only ever sees a pointer, never the layout
extern "C" {
    typedef struct Foo_ Foo;      // opaque
    int Foo_get_bar(Foo* self);
}
```

```cpp
// C++ implementation file
int Foo_get_bar(Foo* self) {
    return reinterpret_cast<cpp::Foo*>(self)->get_bar();
}
```

This pattern is applied ~554 times across BWAPI-C to cover BWAPI's full class surface.

### 2.3 The AIModule vtable trick — calling into C/Rust from C++ virtual dispatch
BWAPI expects `newAIModule()` to return a pointer to a C++ object with a virtual method
table (onStart, onFrame, onUnitCreate, …). To let plain C (or Rust) supply that object:

1. Define a struct whose **first field** is a pointer to a table of plain function pointers
   (mirroring the virtual table's layout/order exactly):

```c
typedef struct ExampleAIModule {
    const AIModule_vtable* vtable_;   // MUST be first field — mimics a C++ vptr
    const char* name;
} ExampleAIModule;

static AIModule_vtable module_vtable = {
    onStart, onEnd, onFrame, onSendText, onReceiveText, onPlayerLeft,
    onNukeDetect, onUnitDiscover, onUnitEvade, onUnitShow, onUnitHide,
    onUnitCreate, onUnitDestroy, onUnitMorph, onUnitRenegade,
    onSaveGame, onUnitComplete
};
```

2. A small C++ shim (`createAIModuleWrapper`, `wrap_handler` in Rust) allocates a *real*
   C++ object whose virtual methods simply forward each call to the corresponding entry
   in your plain function table, then hands BWAPI that C++ object's pointer.

This is the mechanism that lets a bot be written in C, Rust, or any language with a
C-compatible calling convention — no C++ knowledge required from the bot author.

### 2.4 The two required exported entry points

```c
DLLEXPORT void gameInit(void* game) {
    BWAPIC_setGame(game);          // stash pointer to the running Game
}

DLLEXPORT void* newAIModule(void) {
    ExampleAIModule* module = malloc(sizeof(ExampleAIModule));
    module->name = "ExampleAIModule";
    module->vtable_ = &module_vtable;
    return createAIModuleWrapper((AIModule*) module);
}
```

Rust equivalent:

```rust
#[no_mangle]
pub unsafe extern "C" fn gameInit(game: *mut c_void) {
    bwapi_sys::BWAPIC_setGame(game as *mut bwapi_sys::Game);
}

#[no_mangle]
pub unsafe extern "C" fn newAIModule() -> *mut c_void {
    let module = ExampleAIModule { name: String::from("ExampleAIModule") };
    wrap_handler(Box::new(module))
}
```

`#[no_mangle]` in Rust plays the same role as `extern "C"` in C++: guarantee a stable,
unmangled symbol name that BWAPI's loader can find.

---

## 3. Reference bot logic (worker/economy micro)

Rust, using the idiomatic `bwapi-rs`-style API and an `EventHandler` trait:

```rust
struct ExampleAIModule {
    name: String,
}

impl ExampleAIModule {
    fn draw_stat(&mut self) {
        let game = Game::get();
        let msg = format!("Frame {}", game.frame_count());
        game.draw_text(CoordinateType::Screen, (10, 10), &msg);
    }

    fn give_orders(&mut self) {
        let player = Game::get().self_player();

        for unit in player.units() {
            match unit.get_type() {
                UnitType::Terran_SCV | UnitType::Zerg_Drone | UnitType::Protoss_Probe => {
                    if !unit.is_idle() { continue; }
                    if unit.is_carrying_gas() || unit.is_carrying_minerals() {
                        unit.return_cargo(false);
                        continue;
                    }
                    if let Some(mineral) = Game::get()
                        .minerals()
                        .min_by_key(|m| unit.distance_to(m))
                    {
                        unit.right_click(&mineral, false);
                    }
                }
                UnitType::Terran_Command_Center => unit.train(UnitType::Terran_SCV),
                UnitType::Protoss_Nexus         => unit.train(UnitType::Protoss_Probe),
                UnitType::Zerg_Hatchery
                | UnitType::Zerg_Lair
                | UnitType::Zerg_Hive           => unit.train(UnitType::Zerg_Drone),
                _ => {}
            }
        }
    }
}

impl EventHandler for ExampleAIModule {
    fn on_start(&mut self) {
        Game::get().send_text(&format!("Hello from Rust! My name is {}", self.name));
    }
    fn on_frame(&mut self) {
        self.draw_stat();
        self.give_orders();
    }
    fn on_end(&mut self, _is_winner: bool) {}
    fn on_send_text(&mut self, _text: &str) {}
    fn on_receive_text(&mut self, _player: &mut Player, _text: &str) {}
    fn on_player_left(&mut self, _player: &mut Player) {}
    fn on_nuke_detect(&mut self, _target: Position) {}
    fn on_unit_discover(&mut self, _unit: &mut Unit) {}
    fn on_unit_evade(&mut self, _unit: &mut Unit) {}
    fn on_unit_show(&mut self, _unit: &mut Unit) {}
    fn on_unit_hide(&mut self, _unit: &mut Unit) {}
    fn on_unit_create(&mut self, _unit: &mut Unit) {}
    fn on_unit_destroy(&mut self, _unit: &mut Unit) {}
    fn on_unit_morph(&mut self, _unit: &mut Unit) {}
    fn on_unit_renegade(&mut self, _unit: &mut Unit) {}
    fn on_save_game(&mut self, _game_name: &str) {}
    fn on_unit_complete(&mut self, _unit: &mut Unit) {}
}
```

Equivalent pseudocode summary (language-agnostic, for adapting to any binding):

```
on_frame():
    draw_debug_stats()
    for unit in my_units():
        if unit.type in {WORKER_TYPES}:
            if not unit.idle: continue
            if unit.carrying_resources: unit.return_cargo(); continue
            nearest = closest(unit, all_visible_minerals())
            unit.right_click(nearest)
        elif unit.type in {RESOURCE_DEPOT_TYPES}:
            unit.train(matching_worker_type)
```

---

## 4. Project scaffolding checklist (Rust track, most common ask)

```
1. cargo new --bin my-bot-sys        # or a lib crate for the *-sys layer
2. Add libc / bindgen as build-time dependency in Cargo.toml
3. Vendor or submodule bwapi-c (C headers + prebuilt/self-built lib)
4. Write build.rs:
     - on Windows target: fetch/link prebuilt BWAPIC
     - on other targets:  build BWAPI-C from source against OpenBW
5. Generate raw bindings with bindgen -> src/lib.rs of the *-sys crate
6. Create a second crate (e.g. my-bot-rs) that depends on my-bot-sys and adds:
     - newtype wrappers (Player, Unit, Game, Position, ...)
     - enum <-> #[repr(C)] struct conversions (Color, UnitType, ...)
     - EventHandler trait + wrap_handler()/createAIModuleWrapper glue
7. Write your bot as an EventHandler impl in an example/binary crate that exports
   gameInit + newAIModule with #[no_mangle] pub unsafe extern "C" fn.
8. cargo build --example dll --target=i686-pc-windows-gnu
9. Copy resulting .dll into <StarCraft>/bwapi-data/ as Dll.dll (or your chosen name)
10. Run via: wine bwheadless.exe -e StarCraft.exe -l bwapi-data/BWAPI.dll --headful
```

---

## 5. Notes, caveats, and open problems (worth keeping in mind while building)

- Ownership/aliasing safety is *not* solved: BWAPI's C++ object graph doesn't guarantee
  unique references, so simultaneous `&mut` and `&` to the same underlying object across
  the FFI boundary can cause undefined behavior in Rust. No clean idiomatic-borrow-checker
  solution exists yet in the referenced projects — treat mutable access carefully and avoid
  holding overlapping references across frames.
- `rust-bindgen` cannot usefully process the raw BWAPI C++ headers directly (virtual
  members, `std::string` in public API, mangling/ABI fragility across compiler versions).
  This is *why* the whole BWAPI-C indirection layer exists — always bind against BWAPI-C,
  not BWAPI itself, when working outside C++.
- For non-Windows dev, use OpenBW as the backing engine; BWAPI-C must be built from source
  against it rather than downloading the prebuilt Windows BWAPIC.
- Two viable strategies for shipping generated bindings: commit the generated `lib.rs` to
  the repo, or regenerate on every build. Both are used in real projects; regenerating is
  more correct but slower/more fragile (toolchain-dependent), committing is faster but can
  drift from the headers.
- `AIModule` is the one class in BWAPI-C you cannot treat as a "plain data + free
  functions" opaque pointer — it needs the full vtable-substitution trick described in
  §2.3 because BWAPI calls into it polymorphically every frame.

---

## 6. Suggested Antigravity task breakdown

If handing this to an autonomous coding agent, split into these discrete tasks so each is
independently checkable:

1. `setup-toolchain`: install Rust + MinGW cross target (or GCC for pure C), clone
   bwapi-c/bwapi-sys/bwapi-rs (or fresh equivalents) as reference.
2. `bind-sys-layer`: run/verify bindgen output against BWAPI-C headers; get it compiling
   with zero warnings-as-errors on the target platform.
3. `wrap-idiomatic-layer`: implement newtypes + trait `EventHandler` + `Game::get()`
   singleton + conversions for the handful of value types the bot actually needs
   (Color, Position, UnitType at minimum).
4. `implement-bot`: write `gameInit`/`newAIModule` exports + an `EventHandler` impl with
   at least `on_start` and `on_frame` (economy loop from §3).
5. `cross-compile`: produce a Windows DLL from a non-Windows host (or native build).
6. `deploy-and-smoke-test`: place the DLL, run via `bwheadless.exe`/wine, confirm the
   "Hello from ..." chat message appears and workers start mining within N frames.
7. `iterate`: add combat/build-order logic incrementally, one onXXXX handler at a time.
