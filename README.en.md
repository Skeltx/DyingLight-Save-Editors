# Dying Light Family Save Editors

[Русский](README.md) | **English**

[![License: MIT](https://img.shields.io/badge/license-MIT-3da639?style=flat-square)](LICENSE)
[![Platform: Windows 10/11 x64](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078D4?style=flat-square)](https://github.com/Skeltx/DyingLight-Save-Editors/releases)
[![Rust](https://img.shields.io/badge/Rust-stable-CE422B?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![Status: alpha](https://img.shields.io/badge/status-alpha-F59E0B?style=flat-square)](CHANGELOG.en.md)

Three **standalone save editors** for Windows (Rust + Tauri 2) sharing one core and one UI, but with their own name, icon, theme, data folder and backup folder:

- **Dying Light — Save Editor** — `DyingLightSaveEditor.exe`
- **Dying Light 2 — Save Editor** — `DyingLight2SaveEditor.exe`
- **Dying Light: The Beast — Save Editor** — `DyingLightBeastSaveEditor.exe`

Each editor opens saves of its own game, edits items and skills, exports an **Item List** to `.txt`, and works with **presets** and **backups**. The distribution does not include saves, `.rpack` files, extracted icons, covers, localization tables or any other files from Techland games.

> **Alpha status `v0.1.2-alpha`.** The editors build and pass tests on copies of real saves (open → edit → save → reopen). Loading edited copies in the game itself has not been automated — always test a copy in game before relying on it.

## Download

Ready builds are on the **[Releases](https://github.com/Skeltx/DyingLight-Save-Editors/releases)** page. Each archive contains a portable `.exe`, an NSIS installer, instructions and licenses.

| Editor | Supported version | Archive |
|---|---|---|
| Dying Light | 1.55.0 · Steam build 24076292 | [DyingLight1_SaveEditor_v0.1.2-alpha.zip](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLight1_SaveEditor_v0.1.2-alpha.zip) |
| Dying Light 2: Stay Human | 1.31.0 · `Patch31_v142` · Steam build 27228168 | [DyingLight2_SaveEditor_v0.1.2-alpha.zip](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLight2_SaveEditor_v0.1.2-alpha.zip) |
| Dying Light: The Beast | 1.8.1 · `DLTB_Patch07_v220` · Steam build 26402545 | [DyingLightTheBeast_SaveEditor_v0.1.2-alpha.zip](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLightTheBeast_SaveEditor_v0.1.2-alpha.zip) |

Standalone executables (no archive): [DyingLightSaveEditor.exe](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLightSaveEditor.exe), [DyingLight2SaveEditor.exe](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLight2SaveEditor.exe), [DyingLightBeastSaveEditor.exe](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/DyingLightBeastSaveEditor.exe). For DL1, the `tools` folder with `editor.exe` is still required next to the exe — take it from the DL1 archive.

Archive checksums: [SHA256SUMS.txt](https://github.com/Skeltx/DyingLight-Save-Editors/releases/download/v0.1.2-alpha/SHA256SUMS.txt). Version history: [CHANGELOG.en.md](CHANGELOG.en.md).

**Requirements:** Windows 10/11 x64 and Microsoft Edge WebView2 Runtime (already present on Windows 10/11; the installer will add it if missing). Administrator rights are not required. For DL1, a `tools` folder containing `editor.exe` must sit next to `DyingLightSaveEditor.exe` — it is included in the archive.

## Screenshots

![Dying Light — inventory and storage](docs/screenshots/dl1-items.png)

| Dying Light | Dying Light 2 | Dying Light: The Beast |
|---|---|---|
| ![Dying Light — overview](docs/screenshots/dl1-overview.png) | ![Dying Light 2 — overview](docs/screenshots/dl2-overview.png) | ![The Beast — overview](docs/screenshots/beast-overview.png) |
| ![Dying Light — item card](docs/screenshots/dl1-item-edit.png) | ![Dying Light 2 — inventory](docs/screenshots/dl2-items.png) | ![The Beast — inventory](docs/screenshots/beast-items.png) |
| ![Dying Light — Item List](docs/screenshots/dl1-itemlist.png) | ![Dying Light 2 — Item List](docs/screenshots/dl2-itemlist.png) | ![The Beast — Item List](docs/screenshots/beast-itemlist.png) |

## Features

- **Opening saves:** list of detected slots (Steam `userdata`, Steam libraries, Documents) or manual file selection; Cyrillic paths are supported. Duplicate paths are deduplicated, and Steam saves show the **player nickname and account** — identical file names from different accounts are no longer confused.
- **Save labels:** a custom name and tags for every save. Stored locally (`labels.json` in the editor data folder) and optionally embedded into the save's **gzip header** (FEXTRA): compressed data and checksum are unchanged. The label also carries its **author** — a name and profile link (Steam/GitHub) — so another user of the editor can see who labelled the save.
- **Author profiles (local):** multiple profiles in `%LOCALAPPDATA%\DLFamilyEditors\profiles.json` (shared by all three editors) — name, Steam ID/link and GitHub. On first launch the default profile is filled from the local Steam account; the active profile signs new labels. This is not a login or ownership verification, just a declarative signature with links to public profiles.
- **DL1:** an “Inventory” page with “All”, “Backpack”, “Storage”, “Equipment”, “Quick slots” and “Cosmetics” tabs — rarity (`attributes.color`), blueprint (`craftPlan`), upgrade slots (`upgradeSockets`, up to 6), ammo (`ammoId`), quantity, condition, repairs, numeric ID and internal item name; replacing an item from the installed game's `validitemids.scr` catalog (2550 names, search and prototype picker); duplicate and delete items; an RU/EN name toggle (strings are read from `DataEn.pak`/`DataRu.pak` of your installed game); health, fury, inventory/storage cash, days elapsed, time of day. The “Cosmetics” tab unlocks or locks player outfits and buggy paint jobs individually or with “Unlock all” (the save's `SgAppearances` / `SgVehicleAppearances` lists). Skills are shown as an in-game-style skill tree: switchable “Power”, “Agility”, “Survivor”, “Buggy” and “Legend” branches with connections and requirements, Russian names, a typed number of learned skills in a branch (for “Legend”, the 0…250 legend level), a quick 0/1 toggle for regular skills, a 0…65535 level field, legendary skills and the “Level and legend” summary; editing also syncs the matching skill buff.
- **DL2 / The Beast:** items in fixed slots — ID within the slot size, level, seed, amount, durability; safe slot deletion with save integrity verification; base and legendary skill points.
- **Item List:** choose items and fields of the open save, RU/EN, two `.txt` formats (blocks of `Field: value` or one comma-separated line per item), UTF-8 with BOM. Export also works in read-only mode.
- **Presets** `.dlpreset.json`: a snapshot of the current save's item stats applied to a save of the same game. Presets from another game are marked and blocked.
- **Backups:** manual with a note and automatic before overwriting, installing into a slot and restoring; configurable rotation, custom folder, restore, export and delete.
- **Safe writing:** atomic replacement via a temporary file; Save, Save As…, Install to Slot, **Save swap** (exchange the contents of two `.sav` slots when in-game slots are limited; labels follow the content and both files are backed up); free disk space check before writing.
- **Version protection:** for DL2 and The Beast the version is read from the save header (`EVersion::…`). If it does not match the supported version, the save is opened **read-only** (editing, writing, installing to a slot and presets are blocked; Item List still works). For DL1 the version is determined from the installed game; if it differs from the verified one, writing is blocked. If the game is not found, the DL1 version is unknown and writing is allowed with a warning.
- **Interface:** each app has its own dark theme; the cover is taken from local files (custom → Steam `librarycache` cache → wallpapers from the game folder), otherwise a themed background is used. No covers are bundled.
- **Settings:** game folder/EXE, cover, auto backups, default Item List language and format — grouped into compact cards with icons.

## Alpha limitations

- **DL1 engine** is a wrapper around the proven MIT-licensed SteffenL converter (`editor.exe sample/update`); native Rust code reads localization/cosmetic definitions from the game's paks and patches the cosmetic lists in section 102 of the save after the converter. The adapter is isolated in `crates/dl-formats/src/dl1.rs`, `dl1_loc.rs` and `dl1_cosmetics.rs`.
- **DL2 / The Beast** — editing only in fixed slots, no adding, duplicating or moving items. The “level”, “seed” and “amount” fields may be service/bit fields — large values may not be accepted by the game. Deletion is not supported for every slot: after deletion the save is re-parsed and compared with the original; on mismatch the file is not changed.
- **Icons and item names** are themed placeholders; for DL1 names and descriptions are read from the installed game's localization (`DW/DataEn.pak`, `DW/DataRu.pak`) locally on your computer and are not bundled, while DL2/Beast use readable identifiers from ID tables. If the game folder is not found, DL1 shows internal names.
- **In-game verification** is not automated: tests check round-trip on copies of saves, backups and restore. After writing, load a test copy in game; Steam Cloud may overwrite the local file — disable sync while testing.
- **Windows x64 only.** Linux/macOS and mobile versions are not supported.

## Quick start

1. Close the game and download your editor's archive from [Releases](https://github.com/Skeltx/DyingLight-Save-Editors/releases).
2. Extract the whole archive (for DL1 — together with the `tools` folder) and run the `.exe` from that folder. The installer is only needed if WebView2 is missing or you want a shortcut.
3. On the Overview tab, pick a detected save or choose a file manually.
4. Make your edits and click Save (the original is backed up first), or Save As… to work on a copy. For testing it is safer to use Save As… and load the copy in game.
5. Check the edited save in game. If something goes wrong, restore the original from the Backups tab.

## Building from source

Requirements: Windows 10/11 x64, Rust stable (MSVC, `x86_64-pc-windows-msvc`), Node.js and `@tauri-apps/cli` 2.x (`tauri` command), WebView2 Runtime.

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

# Test and debug build of all crates
cargo test --workspace --locked
cargo build -p dl-app-dl1 -p dl-app-dl2 -p dl-app-beast

# Release build and NSIS installer (from the app crate folder)
cd crates\dl-app-dl1;  tauri build
cd ..\dl-app-dl2;      tauri build
cd ..\dl-app-beast;    tauri build
```

The frontend (`apps/ui`) is embedded into the `.exe` at build time (`frontendDist = "../../apps/ui"`). For DL1 the installer places `editor.exe` into `tools/editor.exe`. Release exes and installers appear in `target\release\`; the `dist\` folder is only used for local archive assembly and is not part of the repository.

## Tests

```powershell
# No real saves needed: 25 tests; DL_TEST_SAVE_* tests are skipped gracefully
cargo test --workspace --locked

# Full run on copies of real saves (originals are never modified)
$env:DL_TEST_SAVE_DL1   = "...\239140\remote\out\save\save_coop_0.sav"
$env:DL_TEST_SAVE_DL2   = "...\534380\remote\out\save\save_main_2.sav"
$env:DL_TEST_SAVE_BEAST = "...\3008130\remote\out\save\save_ft_0.sav"
$env:DL_TEST_ENV        = "1"   # also enables game/cover detection checks
cargo test --workspace --locked -- --test-threads=1
```

Covered: field limits and validation (including `NaN`/`Inf`), Item List rendering, presets and game binding, backups and rotation, atomic writing, low disk space, Cyrillic paths, rejection of garbage and foreign files, read-only mode for unknown versions, full app flow for all three games, and engine round-trips on copies of real saves.

## Repository layout

```text
apps/ui/                        shared frontend: index.html, styles.css, app.js, icons
crates/dl-core/                 models, limits, Item List, presets, backups, settings (no UI/Tauri)
crates/dl-formats/              engines: dl1.rs (SteffenL CLI), dl2beast_engine.rs + dl2beast/ (MIT Marcel-TO),
                                ID tables and bin/editor.exe
crates/dl-app-core/             Tauri commands (36), state, game/cover/version/Steam nickname/profile detection, flow tests
crates/dl-app-dl1/              DL1 Tauri app: config, icons, window, tools/editor.exe resource
crates/dl-app-dl2/              DL2 Tauri app
crates/dl-app-beast/            The Beast Tauri app
docs/screenshots/               UI screenshots for the README
tools/make_icons.py             original app icon generator
.github/workflows/ci.yml        CI: cargo test --workspace --locked on Windows
README.en.md                    English README
CHANGELOG.md / CHANGELOG.en.md  version history (Russian / English)
```

## Licenses and legal notices

- **Editor code** — MIT, see [LICENSE](LICENSE).
- **DL2/Beast parser and ID tables** are based on the MIT project by Marcel T.O ([DL2_Save_Editor](https://github.com/Marcel-TO/DL2_Save_Editor)); license text — [LICENSE-MIT-DL2-Save-Editor.txt](LICENSE-MIT-DL2-Save-Editor.txt) and `ЛИЦЕНЗИИ.txt` in distributions.
- **`editor.exe` for DL1** — MIT utility by SteffenL (Dying Light Save Editor v0.1.0, © 2020 Steffen André Langnes, https://www.steffenl.com/), shipped unmodified.
- **Tauri, Rust crates and WebView2** — under their own open licenses (MIT/Apache-2.0).
- **Dying Light, Dying Light 2 and Dying Light: The Beast** are trademarks of Techland. These editors are not official Techland products and contain no game files.

## Feedback

- [Issues](https://github.com/Skeltx/DyingLight-Save-Editors/issues) — bugs, questions and suggestions.
- [Releases](https://github.com/Skeltx/DyingLight-Save-Editors/releases) — builds and checksums.
- [CHANGELOG.en.md](CHANGELOG.en.md) - what changed between versions (English; [Russian version](CHANGELOG.md)).
