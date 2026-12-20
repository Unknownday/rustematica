# Compatibility

## Verified environment

| Component | Version / commit | Status |
|-----------|------------------|--------|
| Mod version | `1.0.0` | Release |
| Horizon Launcher | `0.2.0` | Tested |
| Horizon game | Minecraft Java Edition `26.3` | Tested |
| Horizon commit (native) | `c666da0ce8ba97d5542e9d321d40f9df10455e29` | Pinned in manifest |
| Mixins commit | `c666da0ce8ba97d5542e9d321d40f9df10455e29` | Pinned in manifest |
| Content API | `0.2` | Manifest |
| Previous Horizon nightly | `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (Dec 13) | Used for local unit-test SDK |

`horizon-mod.toml` pins the Dec 20 Horizon commit. Build with launcher 0.2.0:

```sh
horizon-launcher native-build --trust-native-code --version nightly-2026-12-20-c666da0 <path-to-mod-folder>
```

Then install `dist/rustematica-1.0.0.hmod` (or `rustematica.hmod`) into `horizon-native-mods` and restart the game.

## Schematic format compatibility

Supported input:

- Litematica `.litematic` (objectively any `Version` / `MinecraftDataVersion`; palette states are normalized on load).
- Sponge `.schem` v2 and v3 (WorldEdit 7.x).

Supported schematic content: **Minecraft 1.20 through 26.3** (1.20.x, 1.21.x, 26.x). Normalization in `src/version_compat.rs`:

- Block id renames such as `grass` → `short_grass` (1.20.3), `chain` → `iron_chain` (1.21.9), plus legacy aliases.
- `creaking_heart` property history (`creaking`/`active` → `creaking_heart_state`).
- Missing properties introduced in newer versions are filled with 26.3 defaults from `src/version_defaults_gen.rs` (for example `waterlogged`, `powered`, `ominous`, new note-block instruments).
- Newer blocks (copper/tuff, pale oak, resin, shelves, copper chains, poplar/sulfur/cinnabar blocks in 26.x, etc.) render through the 26.3 model table.
- Blocks unknown to 26.3 and not covered by a rename are shown as a translucent fallback cube.

## Saved schematics

Schematics created with `/rustematica save-schema <name>` are written as Litematica format version 6 (`.litematic`, GZip NBT) with full canonical block states and metadata (`Name`, `Author`, `Description`, timestamps). They can be loaded by Rustematica and by Litematica-compatible tools that support format version 6.

## Known compatibility notes

- `ModelInstance` tint alpha in Horizon applies only to faces with a tint index; Rustematica therefore renders ghost blocks through its own per-sprite render pipelines (`rustematica:tex_*`) from quads captured in `modify_baking_result`.
- Custom pipeline quads share Horizon's per-view budget of 4096 quads. For very large visible schematic areas, nearest blocks are rendered first and remaining ones fall back to model instances.
- Shader packs/resource packs that replace world rendering or custom pipeline shaders may alter or disable mod rendering.
- `export_unloaded_mode`: `0` refuses saving when selected chunks are not loaded; `1` explicitly writes unloaded chunks as air.
