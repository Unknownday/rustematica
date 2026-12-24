# Architecture

## Overview

Rustematica is a **native Rust port of Litematica (by masa)** for Horizon (`horizon-mod-api`, content API `0.2`, Minecraft Java Edition 26.4.1). The original Litematica Ornithe 1.12.2 source (`0.40.1`) is the reference for the schematic model, `.litematic` format, placement/layer semantics, verification, Easy Place, materials list and schematic capture. Rustematica is compiled as a native library (`cdylib` + `rlib`) and loaded by Horizon from an `.hmod` package, and is licensed under the same license as Litematica, **LGPL-3.0-only**.

```text
SchematicHooks (src/lib.rs)
├── state: ModState / ConfigState / EasyPlaceState
├── ghost_renderer: GhostRendererState (model-instance path, small placements)
├── section_sync: debounced snapshot rebuild for huge section-mesh placements
└── schema_files: OS file dialog + safe import copy + open folder

schematic/          pure format core: NBT, palette, regions, litematic, sponge, capture
placement/          placement transforms, layers, selection
compare/            world block provider, scan, comparison statuses/report
render/
  ghost.rs          small-placement model-instance collection and overlays
  block_models.rs   runtime blockstate/model resolver for small placements
  index.rs          spatial render index (16³ sections) for small placements
  section_geometry.rs  huge-placement full-detail textured chunk-section quads (Litematica-style)
  lod.rs            legacy/coarse LOD helpers retained from earlier experiments (unused by 1.3.0 rendering)
  overlays.rs       origin marker, region outline, selection/box lines
  baked.rs          status alpha/colours and tint helpers
schema_files.rs     file picker (worker thread), import copy with collision handling, open schemas folder
interaction/        Easy Place state, inventory helpers, reach
editor/             schematic-only edit operations, undo/redo
commands.rs         chat commands /rustematica and /rtm
gui.rs              immediate-mode mod screen layout, tooltips and rendering
i18n.rs             Russian/English UI strings and language resolution
persistence.rs      atomic JSON/state/config/schema storage
version_compat.rs   host-independent aliases + runtime default-state normalization
```

## Data flow

1. **Loading and auto-refresh**: `.litematic` / `.schem` bytes -> NBT -> `Schematic` (palette + packed regions). Host-independent aliases and property-history rewrites run during parsing; when a client host is available, `normalize_schematic_with_host` asks the running game's block metadata to fill new defaults, drop removed properties and canonicalize values before the `Arc<Schematic>` is stored. `sync_schemas_from_folder` compares file size + modification time from `schemas/`: new/changed files reload, deleted files unload with their placements, and placements pointing at a reloaded schema swap to the new `Arc` with their comparison cache cleared. `client_tick_pre` calls this in auto mode every 40 ticks (~2 s); manual Reload / `client_setup` / `client_level_load` force a full reload. A failed file reload keeps the previous cached schema and reports the error in the status bar.
2. **Schema import / open folder** (`schema_files.rs`):
   - **Import...** starts the system file dialog on a worker thread (`GetOpenFileNameW` with COM init on Windows; `osascript` on macOS; `zenity`/`kdialog` on Linux) so the game keeps rendering while it is open. The result is collected in `client_tick_pre`: the selected `.litematic` / `.schem` is copied into the schemas folder (already-present identical file is reused; a different file with the same name gets a ` (2)` suffix instead of overwriting), the folder is reloaded immediately, and the imported schema is selected for **Add placement**.
   - **Open folder** creates the schemas directory if needed and opens it with `explorer.exe` (Windows), `open` (macOS) or `xdg-open` (Linux).
3. **Placement**: `Schematic` + origin/rotation/mirror/layer/opacity/style -> `Placement`.
4. **Verification**: `HostWorldProvider` reads level block states (`level.block_state` + `block_state_string`) -> `scan_placement_detailed` -> `CellStatus` per cell + `ComparisonReport`. Automatic verification runs in `client_tick_pre` for all placements in the current dimension, even with `Compare: off`; it advances through a bounded `ScanProgress` (cell/time budget per tick) and publishes the cache only when a scan completes. Manual Verify stays synchronous.
5. **Ghost rendering**:
   - **Small placements (≤512 blocks)** use the per-frame model path. `collect_placement_blocks_indexed` queries the spatial render index near the camera with layer/style/comparison filters. In `submit_custom_geometry`, `BlockModelResolver::resolve_render_state` returns a cached per-state render record (block id, host block-state handle, resolved model handles, precomputed part transforms) from runtime blockstate JSON parsed from the player's resources. Each part becomes a `ModelInstance` with runtime biome tint (`block_tint_color`) and `color` combining status colour and placement alpha; copies are grouped by model and submitted through `WorldDrawContext::draw_model_instances`. Fallback quads cover air markers, wrong-block/state markers and blocks that cannot be resolved.
   - **Huge placements (>512 blocks)** use Litematica's chunk-section rendering model through `add_section_geometry`. `render/section_geometry.rs` builds a `SectionScene` snapshot from placement state and comparison cells: every exposed block face (culled against neighbouring blocks in the same placement) is emitted as a textured `SectionQuad` for its chunk section using the player's baked model metadata from `ClientHost::block_sprites` (atlas sprite key, layer rect, inset, UV transform, tint index, translucency, multi-layer faces). `HugeSectionGeometry` is registered once in `add_section_geometry`; meshing workers read the published immutable `Arc<SectionScene>` and add each section's quads to that section's own mesh, so they follow section visibility, sorting, shaders and unloads. No downsampling is done: hollow one-block-thick shells keep all blocks, snow layers render as thin slabs and torches as their small cuboid models. The snapshot is rebuilt in `client_tick_pre` when relevant state changes (debounced 120 ms, keyed by placement/dimension/comparison/sprites state). To make the engine remesh loaded sections with a new snapshot, the mod listens to `biome_colors` (flips a 1-LSB grass tint bit while a rebuild is requested) and calls `Host::refresh_biome_colors`; `client_resources_reloaded` marks the snapshot for rebuild.
   - Overlays (origin marker, region outline, selection box) are emitted as world lines in `submit_custom_geometry` for all placements. The legacy custom render pipelines (`rustematica:lod`, `rustematica:mesh`) are not registered; `render/lod.rs` remains only as unused helper code.
6. **Easy Place**: `interaction_key_mapping_triggered` intercepts the player's use action. It finds the schematic cell adjacent to the crosshair hit, checks reach, selects a hotbar slot with the required item, or swaps it from the main inventory with a normal `menu.click(Swap)`. The vanilla `key.use` path performs the placement; the mod does not emit its own use clicks.
7. **Schematic creation**: `/rustematica sel1|sel2` + `/rustematica save-schema <name>` reads the selected world cuboid via `HostWorldProvider`, validates loaded chunks, builds a `RegionInfo` with full block states, writes `.litematic` through a temporary file with confirmation/backup handling, then forces a schema reload; placements bound to the overwritten schema update with it (auto-refresh also picks it up without a manual action).

## Threading and state

- Hooks run on the game/render threads and synchronize through `Arc<Mutex<...>>` / `Arc<RwLock<...>>`. The section scene is published as `Arc<SectionScene>` behind a global `RwLock`; meshing workers only clone the `Arc` and read it, never call back into mod state.
- The schema file dialog runs on a short-lived worker thread and communicates its result through a static slot drained by `client_tick_pre`.
- `ModState` holds loaded schematics, placements (`RwLock<Placement>`), comparison cache, selection points, UI state and persistent storage handle.
- Global storage lives in `%APPDATA%\rustematica\` (`state.json` for global prefs, `config.json`, `schemas/`, `schema_index.json`); put `.litematic`/`.schem` files into `%APPDATA%\rustematica\schemas\` or use **Import...**. The folder is auto-refreshed about every 2 s while in a world (file snapshot is kept in `ModState::schema_file_stamps`). Legacy `%APPDATA%\rustematic\` and `%APPDATA%\horizon_schematic\` data is copied once on first launch.
- Placements and selections are per-world: `client_level_load` resolves the world folder from `client_session().client_server().save_folder` and `instance_dir()` and stores them in `<world>/rustematica/schematics.json` (shown in Settings as `World schematics`). External servers without a save folder use `%APPDATA%\rustematica\worlds\<server>-<hash>\rustematica\schematics.json`. Global `state.json` writes no placements; old global placements are migrated once into the first opened world. World change flushes and clears placements in `client_level_unload` / `exit_world`, so nothing carries between worlds.
- The menu is a centred draggable floating window (`gui.rs::window_rect`, ~411 x 224 GUI pixels at the default 427 x 240, clamped to 320..600 x 206..400) over a dimmed world; the title bar drags the window (`screen_mouse_dragged_pre`, clamped on screen) and the X button/ESC closes it. The window is built from one `build_layout` pass that serves drawing, hit testing and tooltip hit testing.
- **Localization** (`src/i18n.rs`): `Lang::{En, Ru}` plus `pick`/`either` helpers translate every menu string, control label, hint and status message in `gui.rs` and `lib.rs`. `config.json` stores `language` (`auto`, `en`, `ru`); on world load (`client_level_load`) and whenever the screen opens, `refresh_ui_language` resolves `auto` from `client_session().client_language()` and falls back to English. `client_setup` cannot reach the session (Setup phase) and only applies the configured `en`/`ru` override (`refresh_ui_language_from_config`). `GuiAction::ToggleLanguage` toggles the effective language, persists `en`/`ru` and updates the status line. Static keybind/lang metadata stays in `assets/rustematica/lang/`.
- **Long-hover tooltips**: `screen_render_post` calls `update_gui_hover`, which records the actionable element under the cursor and the time the hover started (`ModState::ui_hover_action` / `ui_hover_since`, including disabled buttons). After `TOOLTIP_DELAY_MS` (650 ms) `render_gui` draws `tooltip_text(lang, action)` wrapped to the screen width (`wrap_tooltip`) in a bordered box clamped inside the screen (`tooltip_rect`); changing control, clicking or leaving the window resets the timer.
- `render/preview.rs` rasterises the selected schematic isometrically (orthographic projection, software z-buffer, game `block_state_map_color` colours, 160x160 RGBA, up to 1,000,000 blocks (the full 47k-block 2b2t-jesus statue is rendered)) into `ModState::preview_cache`; `client_tick_pre` uploads it to the HUD atlas slot `horizon/modimage` when the Schemas tab is open and `render_gui` draws it with one `DrawContext::sprite` call.
- Block outlines are baked into the section-mesh snapshot (`render/section_geometry.rs`) for every placement when `show_block_outline` is on: each exposed model face gets four thin opaque strips offset 0.008 blocks outward (section-boundary strips move to the neighbouring section so every corner stays inside 0..16). This covers all visible blocks of both small and huge placements without the per-view 4,096-line limit; toggling the option triggers the same debounced remesh as other scene changes. Status outline colours apply when Compare is on (Match is always highlighted), otherwise the neutral schematic blue is used. The old `render/ghost.rs::block_outline_lines` helper remains for tests/compatibility.

## License

Rustematica is a port of Litematica (by masa) and is licensed under **LGPL-3.0-only**, the same license as the original. See [LICENSE](../LICENSE).
