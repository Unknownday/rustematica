# Changelog

All notable changes to Rustematica are documented here.

## [1.4.8] - 2026-12-31

### Fixed
- **Correct blocks no longer flagged red on rotated or mirrored placements**: the expected block-state handle cache was keyed by the address of a temporary transformed palette entry, so every block after the first compared against the first block's state. It is now keyed by the canonical state string.
- **Lag when placing/breaking blocks inside a schematic**: incremental comparison updates no longer change the whole-scene key (which previously forced a full scene rebuild, cleared all section layouts, and remeshed all loaded terrain). Per-section layout cache rebuilds are limited to placements overlapping the changed section.

### Tests
- 165 unit tests passing (2 ignored); added a regression test for rotated expected-state caching.

## [1.4.7] - 2026-12-30

### Changed
- **Updated for Horizon Nightly `nightly-2026-12-29-fbf1ec3`**: pinned Horizon commit `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` (Minecraft Java Edition `26.4.1`, mixins `4b21053b491513f3991272cca1898e39889de06c`).
- Updated manifests, documentation and project metadata to version `1.4.7` and the new SDK pin. Native build verified with **Horizon Launcher 1.0.16**. Release package: `dist/rustematica-1.4.7.hmod`.

### Tests
- 164 unit tests passing (2 ignored) against the `fbf1ec3` SDK.

## [1.4.6] - 2026-12-29

### Fixed
- **Block-state rotation and mirror now match vanilla exactly**: validated every one of the game's 37,840 block states against the prepared `structure-blocks.json` rotate/mirror tables. Fixes stair shapes under mirror, chest type, door hinges, anvil facing, crafter/jigsaw orientation, fire and chorus plant identity, and related oriented blocks so mirrored or rotated placements no longer mark correctly placed blocks red as wrong state.

### Tests
- 164 unit tests passing (2 ignored); added exact-transform cases for stairs, doors, anvils, chests, crafters and fire.

## [1.4.5] - 2026-12-29

### Changed
- Section geometry caches a static per-section block layout (faces, tints, outlines, occluders). A block change now only re-applies live comparison statuses to that cache and publishes the section, with no per-change block lookup loop or host model/tint queries.
- Layouts are invalidated whenever the full scene key changes, so rotation, mirror, config and layer changes rebuild them safely.

### Tests
- 163 unit tests passing (2 ignored).

## [1.4.4] - 2026-12-29

### Fixed
- **Lag when placing or breaking blocks**: block changes no longer rebuild the whole section-geometry scene or call `refresh_biome_colors` (which remeshed every loaded terrain section). Only the changed 16x16x16 section is rebuilt and published; the engine's normal block-update remesh picks it up.
- **Remote (friend) block changes**: comparison updates now apply immediately for server updates too, without waiting for a debounced full-scene rebuild, so correctly placed blocks stop showing red while a friend is building.
- Comparison report updates and cell fingerprint updates are now O(1) per changed block instead of rescanning all cells. Section geometry building caches resolved block visuals and handles sections independently.

### Tests
- 163 unit tests passing (2 ignored); added incremental report/fingerprint tests.

## [1.4.3] - 2026-12-29

### Added
- **Per-placement lock**: `Placement.locked` is saved in the per-world state, with a `Lock: ON/OFF` button on the Places tab and `/rustematica lock [on|off]`. While locked, Move, shift buttons, Alt+arrows, crosshair binding, To player and move commands are refused for that placement only.
- **Show/hide placements at the player**: hotkey `J` (rebindable in Controls) and `/rustematica inside [on|off]` toggle visibility of placements whose bounds contain the player; the Places Show/Hide button still controls the selected placement.
- **Oriented block states follow placement rotation and mirror**: stairs, trapdoors, doors, fence gates, logs, signs, rails, fences, walls, panes, chests and buttons remap facing, axis, connections, shape, hinge and sign rotation consistently with the schematic transform.

### Changed
- **Compare/highlight rendering**: correctly placed blocks are no longer drawn as ghosts (the real block shows), unplaced blocks keep their normal ghost textures, and only wrong blocks/states are highlighted red. Applies to small placements and huge section-geometry placements.
- **Wrong-block highlight toggle**: Settings tab has a `Wrong: ON/OFF` button (also `/rustematica set show_wrong on|off`) that hides red wrong-block/wrong-state ghosts while keeping verification counts, so temporary blocks like chests do not look like placement mistakes.
- **Event-driven verification**: the periodic 2-second auto scan is removed. Statuses update on initial scan, on `client_block_changed` for blocks inside a placement, and when **Save state** is pressed; a changed block updates only its cell in cached comparisons.
- Updated version metadata to `1.4.3`. Release package: `dist/rustematica-1.4.3.hmod`.

### Tests
- 161 unit tests passing (2 ignored) against the `a397cae` SDK; native build verified with Horizon Launcher 1.0.14 on Nightly 2026-12-28 (`a397cae`). Checked with `Japanese_Estate_Complete.litematic` (122x41x124, 62,750 blocks) rotated 90 degrees, lock and inside-visibility hotkey in game.

## [1.4.2] - 2026-12-29

### Changed
- **Updated for Horizon Nightly `2026-12-28-a397cae`**: pinned Horizon commit `a397caeaceaf33013856fcc42e439022effa5edb` (Minecraft Java Edition `26.4.1`, mixins `4b21053b491513f3991272cca1898e39889de06c`) and verified with **Horizon Launcher 1.0.14**. The previous Dec 25 pin is no longer downloadable.
- The source builds unchanged against the content API `0.2` surface; manifests, documentation and release packaging now reference version `1.4.2`. Release package: `dist/rustematica-1.4.2.hmod`.
- Tested in the game on Nightly `2026-12-28-a397cae`: mod screen, schematic capture and save, placement, ghost blocks (small model-instance path), huge placement section geometry, verification and materials.

### Tests
- 155 unit tests passing (2 ignored) against the `a397cae` SDK; native build installed and loaded by Horizon Launcher 1.0.14 on Nightly 2026-12-28 (`a397cae`).

## [1.4.1] - 2026-12-26

### Changed
- **Updated for the latest Horizon launcher and Nightly**: pinned Horizon commit `0342a42bd8279d6d5ba4b06ef6f3271b797f5667` (Nightly `2026-12-25 · 0342a42`, Minecraft Java Edition `26.4.1`, mixins `4b21053b491513f3991272cca1898e39889de06c`) and verified with **Horizon Launcher 0.2.137**.
- The mod source builds unchanged against the updated content API `0.2` surface; docs, manifests and release packaging now reference version `1.4.1` and the new SDK pin. Release package: `dist/rustematica-1.4.1.hmod`.

### Tests
- 155 unit tests passing (2 ignored) against the `0342a42` SDK; native build verified with Horizon Launcher 0.2.137 on Nightly 2026-12-25 (`0342a42`).

## [1.4.0] - 2026-12-24

### Added
- **Block icons in the Materials tab**: every material row now shows the block's real item icon, rendered by the game (`DrawContext::item`) from the runtime item registry (`item_key`). Blocks whose item id differs from the block id (wall signs, wall torches, banners, crops, fluids, etc.) are matched through `item_candidates`; blocks without an item get a map-colour fallback swatch. No Minecraft/Mojang game-data tables are embedded.
- **Localized block names**: material names come from the game's applied language (`block.<namespace>.<path>` via `translate`, refreshed after resource reloads and language changes), with a readable humanized fallback for untranslated/modded ids.
- **Count formatting**: material totals are grouped by thousands (comma in English: `×47,363`; space in Russian: `×39 138`).

### Changed
- **Simplified Materials tab**: rows now contain only a fixed icon slot, the block name and a right-aligned count (`×6 773`) with subtle alternating stripes. Removed the row numbers, raw `minecraft:` ids and `x` prefix; the header shows a compact source name and localized type count (`2b2t-jesus · 9 типов`, with Russian plural forms) and the footer is reduced to `1-6 / 9`. Scrolling with the wheel or Up/Down is unchanged.

### Tests
- 155 unit tests passing (2 ignored); added tests for humanized block ids, count grouping and Russian plural forms, the simplified Materials layout (icons/presentation, localized names, clean counts, compact subtitle/footer, no raw ids) and row truncation/bounds. Live-verified in Horizon 26.4.1 in English and Russian with the `2b2t-jesus` placement: all 9 block icons render (including wall sign, snow, torches) and scrolling works.

## [1.3.0] - 2026-12-24

### Added
- **Russian localization of the mod menu**: every tab, button, row, hint, status line and preview label is translated into Russian (`src/i18n.rs`). The effective language follows the game language automatically when `config.json` has `"language": "auto"` (default), and `"en"` / `"ru"` override it. A `Language: RU` / `Язык: EN` button on the **Settings** tab switches the interface language immediately and saves the choice to `config.json`.
- **Long-hover tooltips**: hovering an actionable control for 650 ms shows a localized help box describing what it does (all six tabs, every button and row, steppers, layer modes, movement, shifts, toggles, language switch, close button); disabled buttons explain what is needed to enable them. Moving to another control, clicking or leaving the window hides the tooltip and restarts the delay. The box wraps to the screen width and is clamped inside the screen.
- **Larger floating menu**: the centred draggable window grew from ~371 x 208 to ~410 x 224 GUI pixels at the default screen size (clamped to 320..600 x 206..400 and kept inside the screen), with a compact 14 px placement button height so all rows of the **Places** tab fit without overflow.

### Changed
- Settings tab rows are laid out as three buttons per row (outline toggles, then Save state / Reload schemas / Language) so Russian and English labels are shown in full without truncation.
- Removed the diagnostic info block from the bottom of the **Settings** tab (`Storage: ...`, `World schematics: ...`, `Schemas: ... | Placements: ... | In world: ... | Dimension: ...`, `Keys: ...`, `Defaults: ...`); the tab now contains only the mod's controls and summaries.

### Tests
- 153 unit tests passing (2 ignored); added tests for language detection/override, localized labels, tooltip coverage for every `GuiAction`, long-hover delay and reset, tooltip wrapping/clamping, Russian/English layout fit at the default window size and absence of the removed Settings diagnostic lines.

## [1.2.2] - 2026-12-24

### Fixed
- **Full-schematic preview**: the isometric preview (`render/preview.rs`) no longer stops after 24,000 blocks in y-order, which cut off the upper half of tall builds such as the 47,363-block `2b2t-jesus` statue and showed only its base. The collection cap is now 1,000,000 blocks so the whole statue is drawn in the Schemas preview panel.

### Tests
- 145 unit tests passing (2 ignored); added a regression test with a 25,600-block build whose top layer was invisible under the old cap.

## [1.2.1] - 2026-12-24

### Added
- **Floating menu window**: the mod menu is no longer full-screen. It opens as a centred draggable window (~371 x 208 GUI pixels at the default 427 x 240 GUI scale) over a dimmed world, with a title bar, close button (`X`) and the same six tabs inside; the window position is clamped on screen while dragging.
- **Block outline on every block**: when `Block outline` is enabled, every visible schematic block of both small and huge placements is outlined. Outlines are baked into the section-mesh scene as thin strips around each exposed model face (offset outward, section-boundary strips moved to the neighbouring section), so they cover the whole build instead of being capped by the 4,096-line per-frame budget or limited to unplaced blocks. Toggling the option rebuilds the scene with the usual debounced remesh.

### Fixed
- Schemas tab header no longer overlaps the Import/Open folder buttons in the narrower floating window; footer text shortened to fit.

### Tests
- 144 unit tests passing (2 ignored).

## [1.2.0] - 2026-12-24

### Added
- **Block outline toggle in the menu**: Settings tab now has a dedicated **Block outline: ON/OFF** button (`show_block_outline`). Besides the small-placement ghost edges it now also draws thin outlines around huge section-mesh schematic blocks near the camera (nearest blocks first, shared frame line budget, neutral light-blue colour with Compare off and status colours with Compare on).
- **Schematic preview in the menu**: the Schemas tab reserves a right-side preview panel that shows an isometric z-buffered preview of the selected schematic, coloured from the running game's block map colours (`block_state_map_color`) and cached as one `horizon/modimage` upload (rebuilt only when the selected schema changes, re-uploaded after resource reloads).
- **Per-world placements**: placed schematics and selections are saved in `<world>/rustematica/schematics.json` inside the world folder (local/integrated worlds) instead of the global `state.json`; opening another world no longer shows the previous world's placements. External servers get a per-server file under `%APPDATA%\rustematica\worlds\<server>-<hash>\rustematica\schematics.json` because they have no local world folder. Legacy global placements are migrated once into the first world opened after the update and cleared from global state.
- Settings tab shows the current world-state file (`World schematics: ...`), and the world-ready status line shows the world label (`saves/<folder>` or `server <address>`).

### Tests
- 141 unit tests passing (2 ignored), including per-world isolation, one-time legacy migration, preview rasterisation, huge-outline generation and Schemas preview layout tests.

## [1.1.1] - 2026-12-24

### Fixed
- Huge-placement section renderer no longer makes holes in walls around snow layers, slabs, stairs, torches, signs and other partial or see-through blocks. Face culling now hides a face only when the neighbouring cell is an opaque full cube (`faces_occlude` checks whole non-cutout, non-translucent base faces on every side); previously any occupied cell culled the neighbour's entire face, even a 1-layer snow block that covers only 1/8 of the cell.
- Added a unit test covering full cubes, partial faces, cutout/translucent cubes and grass-style multi-layer faces (134 tests passing).

## [1.1.0] - 2026-12-24

### Added
- Schemas tab: **Import...** button opens the system file dialog, copies the chosen `.litematic` / `.schem` into `%APPDATA%\rustematica\schemas\` (with safe collision handling: identical files are reused, different files get a ` (2)` suffix), reloads the folder immediately and selects the imported schema. **Open folder** opens the schemas folder in the desktop file manager.

### Documentation and license
- Rustematica is documented as a **native Rust port of Litematica** (by masa; reference: Litematica Ornithe 1.12.2 `0.40.1`) for Horizon, with `ported_from` metadata in `horizon-mod.toml` (`id = "litematica"`, `version = "0.40.1"`, `license = "LGPL-3.0-only"`).
- License changed from MIT to **GNU LGPL v3.0 (`LGPL-3.0-only`)**, the same license as Litematica; `LICENSE` now contains the LGPL v3 text verbatim.
- Refreshed `README.md` (English and Russian), `COMPATIBILITY.md` and `docs/` (`architecture.md`, `api-gaps.md`, `test-plan.md`, `format.md`, `user-guide.md`) for 1.1.0: Litematica-style section-mesh rendering, Import/Open folder buttons, budgeted auto-verify, 133 tests and 26.4.1 support.

### Compatibility
- Updated for Horizon Launcher `0.2.117` and Minecraft Java Edition `26.4.1` (Horizon commit `fe2aeab55844548807f4d4569ef6d4eae54906b1`, mixins `4b21053b491513f3991272cca1898e39889de06c`). Supported schematic content now covers all releases from 1.20 through 26.4.1.

### Rendering
- Huge placements (>512 blocks) now render as full-detail textured block faces inside chunk section meshes (`add_section_geometry`), using the player's own block models (`block_sprites`): no downsampling, real textures/biome tints, multi-layer faces, slabs, torches and torches' small cuboid models. This replaces the earlier coarse LOD/custom-pipeline experiments that dropped one-block-thick shell details.
- Small placements keep the per-frame textured model path with opacity and status colours.

### Performance
- Huge schematics stay smooth: each placement now keeps a spatial render index (16×16×16 sections) that is built once per schematic content and updated automatically after edits or reloads. Every frame only the sections near the camera are queried, and ghost blocks are limited by the frame's instance/quad budget (at most 16,384 blocks), so large builds no longer scan the whole schematic or rebuild maps each frame.
- Automatic world verification now runs step by step across ticks (bounded cells and ~1 ms per tick instead of one long full scan), keeping the previous comparison cache until the new scan finishes. Manual **Verify** and comparison commands stay synchronous with unchanged results.
- Verification compares block states by cached handles instead of parsing state strings per block; sparse regions are handled incrementally.
- Outline rendering deduplicates block edges with a compact per-region bitset and a fast hasher; block model lookups and tint queries are cached per block state.
- Added regression tests and synthetic benchmarks for large placements (index build/collection, outline generation, budgeted scanning).

## [1.0.4] - 2026-12-23

### Added
- Automatic refresh of the schematics folder `%APPDATA%\rustematica\schemas\`: about every 2 seconds Rustematica detects new, changed and deleted `.litematic` / `.schem` files. New files appear in Schemas without pressing Reload; changed files reload and update existing placements in place (their comparison cache resets); deleted files unload their schematics and remove their placements.
- Failed automatic reloads keep the previous cached schema and show the error in the status bar (the file is retried after its next change). Manual **Reload** / `/rustematica reload` still forces an immediate full refresh.

### Changed
- `save-schema` now reloads through the folder sync so placements referencing the overwritten schema update automatically; Schemas/Settings GUI and chat messages mention automatic folder refresh.

## [1.0.3] - 2026-12-23

### Fixed
- Schematic storage folder restored to `%APPDATA%\rustematica\` (`C:\Users\<name>\AppData\Roaming\rustematica\schemas\`); drop `.litematic` / `.schem` files into `%APPDATA%\rustematica\schemas\`.
- Automatic migration from the mistaken `%APPDATA%\rustematic\` folder (1.0.2) and the older `%APPDATA%\horizon_schematic\` folder on first launch.
- README, mod manifest description, registry description and in-game messages point to `%APPDATA%\rustematica\schemas\`.

## [1.0.2] - 2026-12-23

### Changed
- Schematic storage folder renamed from `%APPDATA%\rustematica\` to `%APPDATA%\rustematic\`; drop `.litematic` / `.schem` files into `%APPDATA%\rustematic\schemas\` (`C:\Users\<name>\AppData\Roaming\rustematic\schemas\`). Existing data from `%APPDATA%\rustematica\` (and the older `%APPDATA%\horizon_schematic\`) is migrated automatically on first launch.
- README, in-game messages, mod manifest description and registry project page now state the exact schematics folder and reload steps immediately.
- In-game `/rustematica schemas` and `/rustematica reload` messages show the full schematics directory path.

## [1.0.1] - 2026-12-22

### Changed
- Author metadata and MIT copyright now name `Unknownday` (`horizon-mod.toml`, `Cargo.toml`, `LICENSE`, registry entry).
- Default hotkeys avoid vanilla Minecraft bindings: `O` screen, `N` next placement, `R` rotate, `M` mirror, `]`/`[` layer up/down, `K` Easy Place, `C` verify, `G`/`H` selection points, `V` move toggle. All remain rebindable under Controls.
- Supported schematic versions are listed explicitly: all Minecraft Java Edition releases from 1.20 through 26.3 (1.20, 1.20.1, 1.20.2, 1.20.3, 1.20.4, 1.20.5, 1.20.6, 1.21, 1.21.1, 1.21.2, 1.21.3, 1.21.4, 1.21.5, 1.21.6, 1.21.7, 1.21.8, 1.21.9, 1.21.10, 1.21.11, 26.1, 26.1.1, 26.1.2, 26.2, 26.3).

### Performance
- `BlockModelResolver::resolve_render_state` caches a complete resolved render record per block-state string (block id, host block-state handle, model handles and precomputed part transforms); repeated frames skip blockstate parsing, model lookups, part-list cloning and transform setup. The cache clears on model bake/resource reload and stale-model refresh.

## [1.0.0] - 2026-12-20

First public release.

### Added
- Native Rust mod for Horizon 0.2.0 / Minecraft Java Edition 26.3.
- Litematica `.litematic` and Sponge `.schem` v2/v3 loading with Minecraft 1.20-26.3 block-state normalization.
- Textured ghost rendering of block models (stairs, slabs, doors, fences, walls, glass, panes, etc.) from the player's own block models, sprites and blockstate resources at runtime, drawn through `RenderAssets` model handles and `ModelInstance` batches.
- Working placement opacity and status colour on every face via `ModelInstance::color` (including translucent terrain-model rendering), depth-tested ghost geometry and far-to-near ordering by the engine.
- Automatic world verification: solid green highlight for installed blocks, translucent outlined ghosts for missing blocks, bright-red full-cube silhouettes for wrongly installed blocks (`WrongBlock` / `WrongState`).
- Six-tab GUI (Schemas, Places, Layers, Verify, Mats, Settings), scrollable lists, persistent settings.
- Placement transforms: rotate, mirror, move, layers, opacity, render styles, comparison modes.
- Free placement and Crosshair binding movement modes.
- Easy Place: automatic hotbar slot selection, automatic transfer of the required item from the main inventory into the selected hotbar slot, and normal player `key.use` placement. Stays enabled while the item is missing.
- Schematic creation from a two-point world selection (`/rustematica sel1`, `sel2`, `save-schema`) with full block states, atomic writes, overwrite confirmation and `.bak` backups.
- Chat commands `/rustematica ...` and short alias `/rtm ...`.
- Rebindable key mappings registered under `Settings > Controls > Rustematica`.
- `en_us` and `ru_ru` localization files.
- Bilingual English/Russian README, user guide, architecture, format, API notes and test plan.

### Runtime data policy
- The `.hmod` package contains no Minecraft/Mojang game-data tables. Block-state defaults, blockstate definitions, baked model geometry and sprites are read from the player's running game and selected resource packs.
- `standalone_models` asks the host to bake model ids derived from block naming rules for the registered blocks; `submit_custom_geometry` resolves blockstate JSON with `ResourcesHost::resource`, default/valid states with `block_state_id`/`block_state_string`, and model handles with `RenderAssets::model` and `ModelInstance` at runtime.

### Fixed
- Air in loaded chunks is classified as `Missing` instead of `WrongBlock` during verification.
- Matched blocks stay visible at night through green highlight instead of disappearing.
- Ghost blocks are processed through the engine's depth-tested terrain-model path instead of showing through solid world blocks.
- Extra real blocks inside schematic bounds no longer render as overlapping marker cubes.
- Easy Place no longer silently disables itself when a required item is missing from the hotbar.

### Known limitations
- Schematic capture stores blocks and full block states; entities and block entities are not captured yet.
- Blocks whose model files do not follow the naming rules used to request standalone bakes (or blocks from resource packs that rename every model) fall back to coloured cubes until candidates are covered.
- Double slabs whose full-block model is not derived from the slab id fall back to the coloured cube path.
- Shader packs/resource packs that replace world rendering may affect model output.
