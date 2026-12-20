# Changelog

All notable changes to Rustematica are documented here.

## [1.0.0] - 2026-12-20

First public release.

### Added
- Native Rust mod for Horizon 0.2.0 / Minecraft Java Edition 26.3.
- Litematica `.litematic` and Sponge `.schem` v2/v3 loading with Minecraft 1.20–26.3 block-state normalization.
- Textured ghost rendering of block models (stairs, slabs, doors, fences, walls, glass, panes, etc.) through captured baked quads and per-sprite render pipelines.
- Working placement opacity, back-to-front deterministic draw order, neighbor face culling and depth-tested ghost geometry.
- Automatic world verification: solid green highlight for installed blocks, translucent outlined ghosts for missing blocks, bright-red full-cube silhouettes for wrongly installed blocks (`WrongBlock` / `WrongState`).
- Six-tab GUI (Schemas, Places, Layers, Verify, Mats, Settings), scrollable lists, persistent settings.
- Placement transforms: rotate, mirror, move, layers, opacity, render styles, comparison modes.
- Free placement and Crosshair binding movement modes.
- Easy Place: automatic hotbar slot selection, automatic transfer of the required item from the main inventory into the selected hotbar slot, and normal player `key.use` placement. Stays enabled while the item is missing.
- Schematic creation from a two-point world selection (`/rustematica sel1`, `sel2`, `save-schema`) with full block states, atomic writes, overwrite confirmation and `.bak` backups.
- Chat commands `/rustematica ...` and short alias `/rtm ...`.
- Rebindable key mappings registered under `Settings → Controls → Rustematica`.
- `en_us` and `ru_ru` localization files.
- Bilingual English/Russian README, user guide, architecture, format, API notes and test plan.

### Fixed
- Transparency and status tinting no longer rely on `ModelInstance::tint` alpha (which Horizon applies only to tinted faces).
- Air in loaded chunks is classified as `Missing` instead of `WrongBlock` during verification.
- Matched blocks stay visible at night through green highlight instead of disappearing.
- Ghost blocks no longer show through solid world blocks.
- Shared faces of adjacent full blocks, slabs and stairs are culled; mid-plane slab/stair faces are offset along their normals to avoid z-fighting and flicker.
- Extra real blocks inside schematic bounds no longer render as overlapping marker cubes.
- Easy Place no longer silently disables itself when a required item is missing from the hotbar.

### Known limitations
- Schematic capture stores blocks and full block states; entities and block entities are not captured yet.
- Shader mods/resource packs that replace world rendering may affect custom pipeline or model output.
