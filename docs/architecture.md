# Architecture

## Overview

Rustematica is a native Rust mod for Horizon (`horizon-mod-api`, content API `0.2`). It is compiled as a native library (`cdylib` + `rlib`) and loaded by Horizon from an `.hmod` package.

```text
SchematicHooks (src/lib.rs)
├── state: ModState / ConfigState / EasyPlaceState
├── ghost_renderer: model cache + BlockModelResolver
├── baked_quads: quads captured during modify_baking_result
├── textured_pipelines: sprite -> RenderPipelineRef
└── pipeline_handle: untextured ghost pipeline (flat status/fallback)

schematic/     pure format core: NBT, palette, regions, litematic, sponge, capture
placement/     placement transforms, layers, selection
compare/       world block provider, scan, comparison statuses/report
render/        ghost collection, baked quads, pipelines, model cache, overlays
interaction/   Easy Place state, inventory helpers, reach
editor/        schematic-only edit operations, undo/redo
commands.rs    chat commands /rustematica and /rtm
gui.rs         immediate-mode mod screen layout and rendering
persistence.rs atomic JSON/state/config/schema storage
version_compat.rs + version_defaults_gen.rs  1.20–26.3 normalization
```

## Data flow

1. **Loading**: `.litematic` / `.schem` bytes → NBT → `Schematic` (palette + packed regions), normalized by `version_compat`.
2. **Placement**: `Schematic` + origin/rotation/mirror/layer/opacity/style → `Placement`.
3. **Verification**: `HostWorldProvider` reads level block states (`level.block_state` + `block_state_string`) → `scan_placement_detailed` → `CellStatus` per cell + `ComparisonReport`. Auto-verification runs in `client_tick_pre` for all placements in the current dimension, even with `Compare: off`.
4. **Ghost rendering**:
   - `collect_placement_blocks` builds visible ghost blocks, applying layer/style/comparison filters and hiding matched blocks depending on mode.
   - `modify_baking_result` captures baked standalone model quads (positions, UVs, sprites, tint index, shade, cullface, facing) for all vanilla block models into `BakedQuadCache`.
   - `register_render_pipelines` registers one textured pipeline per sprite used by loaded schematics (`rustematica:tex_<sprite>`) plus the flat `rustematica:ghost` pipeline.
   - `submit_custom_geometry` resolves blockstate parts, culls shared faces with neighbor full-face masks, applies status colors/alpha, offsets faces along normals to avoid z-fighting, sorts all quads back-to-front and submits `pipeline_quads` runs. Unsupported blocks fall back to `ModelInstance` or slightly expanded colored cubes.
5. **Easy Place**: `interaction_key_mapping_triggered` intercepts the player's use action. It finds the schematic cell adjacent to the crosshair hit, checks reach, selects a hotbar slot with the required item, or swaps it from the main inventory with a normal `menu.click(Swap)`. The vanilla `key.use` path performs the placement; the mod does not emit its own use clicks.
6. **Schematic creation**: `/rustematica sel1|sel2` + `/rustematica save-schema <name>` reads the selected world cuboid via `HostWorldProvider`, validates loaded chunks, builds a `RegionInfo` with full block states, writes `.litematic` through a temporary file with confirmation/backup handling, then reloads the schema cache.

## Threading and state

- Hooks run on the game/render threads and synchronize through `Arc<Mutex<...>>` / `Arc<RwLock<...>>`.
- `ModState` holds loaded schematics, placements (`RwLock<Placement>`), comparison cache, selection points, UI state and persistent storage handle.
- Storage lives in `%APPDATA%\rustematica\` (`state.json`, `config.json`, `schemas/`, `schema_index.json`). Legacy `%APPDATA%\horizon_schematic\` data is copied once on first launch.
