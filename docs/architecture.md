# Architecture

## Overview

Rustematica is a native Rust mod for Horizon (`horizon-mod-api`, content API `0.2`). It is compiled as a native library (`cdylib` + `rlib`) and loaded by Horizon from an `.hmod` package.

```text
SchematicHooks (src/lib.rs)
├── state: ModState / ConfigState / EasyPlaceState
└── ghost_renderer: BlockModelResolver + caches

schematic/     pure format core: NBT, palette, regions, litematic, sponge, capture
placement/     placement transforms, layers, selection
compare/       world block provider, scan, comparison statuses/report
render/        ghost collection, runtime blockstate/model resolver, status helpers
interaction/   Easy Place state, inventory helpers, reach
editor/        schematic-only edit operations, undo/redo
commands.rs    chat commands /rustematica and /rtm
gui.rs         immediate-mode mod screen layout and rendering
persistence.rs atomic JSON/state/config/schema storage
version_compat.rs  host-independent aliases + runtime default-state normalization
```

## Data flow

1. **Loading and auto-refresh**: `.litematic` / `.schem` bytes -> NBT -> `Schematic` (palette + packed regions). Host-independent aliases and property-history rewrites run during parsing; when a client host is available, `normalize_schematic_with_host` asks the running game's block metadata to fill new defaults, drop removed properties and canonicalize values before the `Arc<Schematic>` is stored. `sync_schemas_from_folder` compares file size + modification time from `schemas/`: new/changed files reload, deleted files unload with their placements, and placements pointing at a reloaded schema swap to the new `Arc` with their comparison cache cleared. `client_tick_pre` calls this in auto mode every 40 ticks (~2 s); manual Reload / `client_setup` / `client_level_load` force a full reload. A failed file reload keeps the previous cached schema and reports the error in the status bar.
2. **Placement**: `Schematic` + origin/rotation/mirror/layer/opacity/style -> `Placement`.
3. **Verification**: `HostWorldProvider` reads level block states (`level.block_state` + `block_state_string`) -> `scan_placement_detailed` -> `CellStatus` per cell + `ComparisonReport`. Auto-verification runs in `client_tick_pre` for all placements in the current dimension, even with `Compare: off`.
4. **Model registration**: `standalone_models` reads `RegistrationContext::registry("minecraft:block")` and loaded schemas, derives candidate model ids from naming rules and asks the host to bake them from the player's resources. No model/sprite/default-state tables are included in the mod.
5. **Ghost rendering**:
   - `collect_placement_blocks` builds visible ghost blocks, applying layer/style/comparison filters and hiding matched blocks depending on mode.
   - In `submit_custom_geometry`, `BlockModelResolver::resolve_render_state` returns a cached per-state render record: block id, host block-state handle, resolved model handles and precomputed part transforms. On a cache miss it parses the runtime blockstate JSON, selects variants/multipart parts and resolves `ModelRef` handles through `RenderAssets::model`; repeated frames reuse the record until a bake/reload clears it.
   - Each cached part becomes a `ModelInstance` with runtime biome tint (`block_tint_color`, with a small fallback heuristic) and `color` combining status tint and ghost alpha. Copies are grouped by model and submitted through `WorldDrawContext::draw_model_instances`; the engine handles depth testing and translucent sorting.
   - Wrong-block/wrong-state markers, air markers, blocks beyond the instance budget and blocks whose parts cannot be resolved fall back to coloured `WorldQuad` cubes. Model caches are cleared on `model_baking_completed` and resource reloads.
6. **Easy Place**: `interaction_key_mapping_triggered` intercepts the player's use action. It finds the schematic cell adjacent to the crosshair hit, checks reach, selects a hotbar slot with the required item, or swaps it from the main inventory with a normal `menu.click(Swap)`. The vanilla `key.use` path performs the placement; the mod does not emit its own use clicks.
7. **Schematic creation**: `/rustematica sel1|sel2` + `/rustematica save-schema <name>` reads the selected world cuboid via `HostWorldProvider`, validates loaded chunks, builds a `RegionInfo` with full block states, writes `.litematic` through a temporary file with confirmation/backup handling, then forces a schema reload; placements bound to the overwritten schema update with it (auto-refresh also picks it up without a manual action).

## Threading and state

- Hooks run on the game/render threads and synchronize through `Arc<Mutex<...>>` / `Arc<RwLock<...>>`.
- `ModState` holds loaded schematics, placements (`RwLock<Placement>`), comparison cache, selection points, UI state and persistent storage handle.
- Storage lives in `%APPDATA%\rustematica\` (`state.json`, `config.json`, `schemas/`, `schema_index.json`); put `.litematic`/`.schem` files into `%APPDATA%\rustematica\schemas\`. The folder is auto-refreshed about every 2 s while in a world (file snapshot is kept in `ModState::schema_file_stamps`). Legacy `%APPDATA%\rustematic\` and `%APPDATA%\horizon_schematic\` data is copied once on first launch.
