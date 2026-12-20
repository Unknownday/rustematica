# Changelog

All notable changes to Rustematica are documented here.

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
