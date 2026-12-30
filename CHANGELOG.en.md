# Changelog

All notable changes to this project are documented in this file. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

[Русский](CHANGELOG.md) | **English**

## [0.1.1-alpha] — 2026-12-31

UI and DL1 editor update: cosmetics, save swap, item-name language toggle and typed skill levels.

### Added

- **DL1 · “Cosmetics”:** an “Inventory” section to unlock and lock player outfits and buggy paint jobs individually or with “Unlock all” (the save's `SgAppearances` / `SgVehicleAppearances` lists in section 102).
- **DL1 · RU/EN name language:** a toggle in “Inventory”; strings are read from `DataEn.pak` / `DataRu.pak` of the installed game and also apply to the item editor.
- **Save swap:** exchange the contents of two `.sav` slots when in-game slots are limited; labels follow the content and both files are backed up.
- **Typed skill counts:** number inputs instead of drop-down selectors for branches and the “Legend” level (0…250), with clamping.

### Changed

- “Storage and inventory” renamed to **“Inventory”** and redesigned: “All”, “Backpack”, “Storage”, “Equipment”, “Quick slots”, “Cosmetics” sections, item cards, search and editor.
- Settings grouped into compact cards with icons.
- Application version bumped to **0.1.1**.

### Verified

- `cargo test --workspace --locked` — 30 tests: 12 in `dl-app-core`, 7 in `dl-core`, 8 in `dl-formats`, 3 integration round-trips.
- Round-trips on copies of real DL1, DL2 and The Beast saves with `DL_TEST_SAVE_*` variables.
- Headless Chrome UI mock (43 checks) and portable exe and NSIS installer builds for all three editors.

## [0.1.0-alpha] — 2026-12-30

The first public alpha. Three standalone editors for Windows: Dying Light, Dying Light 2: Stay Human and Dying Light: The Beast.

### Added

- **Three separate applications** (Rust + Tauri 2) sharing one core and frontend, but with their own name, icon, window, theme, data folder and backup folder.
- **DL1 editor:** an “Inventory” page with “All”, “Backpack”, “Storage”, “Equipment”, “Quick slots” and “Cosmetics” sections and an RU/EN name toggle (strings are read from `DataEn.pak`/`DataRu.pak` of the installed game) — quantity, condition, repairs, numeric ID and internal item name; duplicate and delete items; player fields (health, fury, inventory/storage cash, days elapsed, time of day); unlocking and locking player outfits and buggy paint jobs (individually or with “Unlock all”); skill editing as an in-game-style tree with switchable “Power”, “Agility”, “Survivor”, “Buggy” and “Legend” branches, connections and requirements, Russian names, a typed number of learned skills in a branch (for “Legend”, the 0…250 legend level), a quick 0/1 toggle, a 0…65535 level field, legendary skills and the “Level and legend” summary, matching skill buff sync.
- **DL2 / The Beast editor:** items in fixed slots — ID, level, seed, amount, durability; slot deletion with save integrity verification; base and legendary skill point editing.
- **Item List:** choose items and fields of the open save, Russian and English, two text formats (blocks of `Field: value` or one line per item), UTF-8 with BOM export, also available in read-only mode.
- **Presets** `.dlpreset.json`: a snapshot of item stats and applying it to a save of the same game; presets from another game are blocked.
- **Backups:** manual with a note, automatic before overwriting, installing to a slot and restoring; rotation, custom folder, restore, export and delete.
- **Safe writing:** atomic replacement via a temporary file, Save, Save As…, Install to Slot, **Save swap** (exchange the contents of two `.sav` slots when in-game slots are limited; labels follow the content and both files are backed up), free disk space check before writing.
- **Settings** are grouped into compact cards with icons; the navigation section is named “Inventory”.
- **Save list without confusion:** path deduplication, Steam nickname and account for every save from `userdata`. Steam player status (or local config) is checked, so `save_main_0.sav` from different accounts are labelled with different nicknames.
- **Save labels:** custom name and tags; local `labels.json` storage and optional embedding into the save's gzip header (FEXTRA, data and CRC unchanged). The label also carries the author (name and `steam:`/`github:` identifier), shown to other users of the editor.
- **Author profiles:** local profiles (name, Steam ID/link, GitHub) in the shared `profiles.json`; the local Steam account is filled in automatically on first launch; switch, create, edit and delete; the active profile signs new labels. No account login or network verification.
- **Version protection:** DL2/Beast open read-only when the version marker in the save does not match the supported one; DL1 blocks writing when the installed game version does not match; foreign and corrupted saves are rejected with a clear error.
- **Appearance:** dark themes for each game, cover from the user's local files (custom, Steam cache or installed game wallpapers) or a themed background.
- **Documentation:** README in Russian and English, distribution instructions, licenses, UI screenshots and CI for `cargo test`.

### Alpha limitations

- DL1 is edited through the proven MIT-licensed SteffenL converter (`tools/editor.exe`) plus native Rust patching of the cosmetic lists in section 102 of the save; there is no complete native DL1 parser.
- DL2 and The Beast support fixed slots only: adding, duplicating and moving items are not supported.
- Item icons are themed placeholders; DL1 names are read from the installed game's localization on your computer and are not bundled, while DL2/Beast use ID tables.
- Loading edited copies in game has not been automated: round-trips (open → edit → save → reopen), backups and restore are verified on copies of real saves.

### Verified

- `cargo test --workspace --locked` — 30 tests: 12 in `dl-app-core`, 7 in `dl-core`, 8 in `dl-formats`, 3 integration round-trips in `dl-formats/tests/engines.rs`.
- Round-trips on copies of real DL1, DL2 and The Beast saves with `DL_TEST_SAVE_*` variables.
- Portable exe and NSIS installer builds for all three editors; UI captured on real saves (see `docs/screenshots/`).

[0.1.1-alpha]: https://github.com/Skeltx/DyingLight-Save-Editors/releases/tag/v0.1.1-alpha
[0.1.0-alpha]: https://github.com/Skeltx/DyingLight-Save-Editors/releases/tag/v0.1.0-alpha
