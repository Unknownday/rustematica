# Horizon API gaps and design decisions

This project targets Horizon content API `0.2` (game 26.3, commit `c666da0ce8ba97d5542e9d321d40f9df10455e29`). The notes below record SDK limitations that influenced the implementation; they are intentional design decisions, not missing features.

## Rendering

### `ModelInstance::tint` alpha
Horizon applies a model instance tint's alpha only to faces that have a tint index, matching vanilla's model renderer. Most building blocks (stone, concrete, planks, stairs, etc.) have no tinted faces, so `draw_model_instances` cannot make them translucent or status-colored.

**Solution:** capture baked quad geometry in `modify_baking_result` and render it through per-sprite custom pipelines (`rustematica:tex_*`). Alpha and status color are applied per quad in the vertex color, which works for every face and every block model. `ModelInstance` remains only as a fallback for models whose quads or pipeline could not be captured.

### Pipeline geometry constraints
- Custom pipelines do not write depth. Translucent quads are therefore sorted back-to-front by centroid distance and shared faces of adjacent blocks are culled using per-model full-face masks.
- `pipeline_quads` shares the view's 4,096-quad budget with `WorldDrawContext::quads`. For very large visible schematic regions, nearest blocks are rendered first and the remainder falls back to opaque model instances.
- There is no polygon-offset setting. Ghost faces are nudged outward along their own normals (2% for installed/wrong overlays, 0.4% for translucent missing blocks) to avoid z-fighting, including mid-plane slab and stair faces.
- `WorldDepth::Tested` hides ghosts behind real world terrain/blocks; `ThroughWalls` is intentionally kept only for the region outline, origin marker and selection points.

### Sprites
`PipelineTexture::Sprite` binds one atlas sprite per pipeline. Pipelines are registered for all sprites used by the blocks present in schematics loaded at startup (`src/render/model_sprites_gen.rs`). Blocks added from a new schema during runtime can use the model-instance/cube fallback until restart/reload rebuilds the registered sprite set.

## Easy Place / inventory

### Client inventory access
Direct server menu reads (`container_menu`/`menu.slot`) are not reliable across SDK versions for reading client inventory changes, and hotbar slots must be selected with `select_hotbar_slot`.

**Solution:**
- Hotbar lookup scans slots with `select_hotbar_slot` + `local_held_stack`.
- Main inventory transfer uses the client menu's normal prediction path: `player.container_menu(host)` → `MenuRef::slot` (menu slots 9–35) and `MenuRef::click` with `MenuClick::Swap { slot, with: SwapWith::Hotbar(selected) }`.
- Placement itself is the player's normal `key.use` action. The mod intercepts it in `interaction_key_mapping_triggered`; it does not auto-spam `click_mapping("key.use")`.

## World access and schematic capture

- Block reading uses `LevelRef::block_state(host, [x,y,z])` + `ClientHost::block_state_string()`. `None` means unloaded/unavailable; loaded chunks returning air are handled explicitly as `Missing` during verification and as palette/air during capture.
- World entities and block-entity NBT are not captured by the selection exporter yet; the litematic writer supports entity lists, but capture leaves `Entities`/`TileEntities` empty. Config flags `export_entities` / `export_block_entities` are persisted for future use.
- There is no world-write API used by this mod. Schematic editing (`editor/`) only modifies in-memory schematics.
- Chunk validation uses `LevelRef::is_loaded` before capture; unloaded chunks are never silently treated as air unless `export_unloaded_mode = 1` is explicitly enabled.

## Background work

- World scanning runs synchronously in the client tick path (throttled: every 40 ticks, immediate retry every 10 ticks when a placement has no comparison cache yet). For normal schematics this is negligible; very large schematics may cause short spikes on verification ticks.
- Schematic parsing and litematic writing are synchronous and tested for moderate sizes. Render worker helpers in `src/render/worker.rs` hold snapshot state for future background integration.
