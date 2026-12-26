# Compatibility

## Origin and license

Rustematica is a **native Rust port of [Litematica](https://modrinth.com/mod/litematica) by masa** to Horizon. The reference source is the Litematica Ornithe 1.12.2 port, version `0.40.1`. Litematica's design, `.litematic` format and schematic-rendering architecture (chunk-section meshes, placements, layers, verification, Easy Place, material list, schematic capture) are the origin of this project.

The project is licensed under the **GNU Lesser General Public License v3.0 (`LGPL-3.0-only`)**, the same license as Litematica. See [LICENSE](LICENSE) and the `ported_from` entry in `horizon-mod.toml` (`id = "litematica"`, `version = "0.40.1"`, `license = "LGPL-3.0-only"`).

## Verified environment

| Component | Version / commit | Status |
|-----------|------------------|--------|
| Mod version | `1.4.1` | Local build |
| Horizon Launcher | `0.2.137` | Tested |
| Horizon game | Minecraft Java Edition `26.4.1` | Tested |
| Horizon commit (native) | `0342a42bd8279d6d5ba4b06ef6f3271b797f5667` | Pinned in manifest |
| Mixins commit | `4b21053b491513f3991272cca1898e39889de06c` | Pinned in manifest |
| Content API | `0.2` | Manifest |
| Upstream project | Litematica (by masa), Ornithe 1.12.2 `0.40.1` | Port origin |
| License | `LGPL-3.0-only` (same as Litematica) | Manifest + LICENSE |

`horizon-mod.toml` pins the Dec 25 Horizon commit (Nightly `2026-12-25 · 0342a42`). Build with launcher 0.2.137:

```sh
horizon-launcher native-build --trust-native-code --version nightly-2026-12-25-0342a42 <path-to-mod-folder>
```

Then install `dist/rustematica-1.4.1.hmod` (or `rustematica.hmod`) into `horizon-native-mods` and restart the game. Put `.litematic`/`.schem` files into `%APPDATA%\rustematica\schemas\` (or use the **Import...** button on the Schemas tab; **Open folder** opens that directory in the file manager). The folder is auto-refreshed about every 2 seconds (new/changed files reload, deleted files unload with their placements), and **Reload** / `/rustematica reload` forces an immediate refresh.

## Schematic format compatibility

Supported input:

- Litematica `.litematic` (any `Version` / `MinecraftDataVersion`; palette states are normalized on load). Output uses Litematica format version 6.
- Sponge `.schem` v2 and v3 (WorldEdit 7.x).

Horizon runtime: **Minecraft Java Edition 26.4.1**.

Supported schematic content: all Minecraft Java Edition releases from **1.20 through 26.4.1** — 1.20, 1.20.1, 1.20.2, 1.20.3, 1.20.4, 1.20.5, 1.20.6, 1.21, 1.21.1, 1.21.2, 1.21.3, 1.21.4, 1.21.5, 1.21.6, 1.21.7, 1.21.8, 1.21.9, 1.21.10, 1.21.11, 26.1, 26.1.1, 26.1.2, 26.2, 26.3, 26.4.1. Normalization in `src/version_compat.rs`:

- Block id renames such as `grass` to `short_grass` (1.20.3), `chain` to `iron_chain` (1.21.9), plus legacy aliases.
- `creaking_heart` property history (`creaking`/`active` to `creaking_heart_state`).
- Missing properties introduced in newer versions are filled from the running game's block metadata at runtime (`block_state_id` + `block_state_string`); properties the running version no longer accepts are dropped. No vanilla default-state table is bundled.
- Block models, sprites and colours come from the player's selected resources at runtime. Huge placements use `block_sprites` (baked model faces + atlas sprite names); small placements resolve candidate standalone models through `standalone_models` / `RenderAssets::model`.
- Blocks unknown to the running game are shown as a solid-colour fallback cube.

## Saved schematics

Schematics created with `/rustematica save-schema <name>` are written as Litematica format version 6 (`.litematic`, GZip NBT) with full canonical block states and metadata (`Name`, `Author`, `Description`, timestamps). They can be loaded by Rustematica and by Litematica-compatible tools that support format version 6.

## Known compatibility notes

- **Huge placements (>512 blocks)**: drawn as full-detail textured block faces inside chunk section meshes through `add_section_geometry`, using the player's own baked block models and sprites (`block_sprites`). They render in the terrain pass and are visible within the loaded chunks (render distance). Section quads blend by texture alpha only (Horizon's terrain vertex alpha is reserved for HDR light tiers), so the placement opacity setting is not applied to huge placements; they look like solid real blocks (Litematica-style).
- **Small placements (≤512 blocks)**: drawn through `WorldDrawContext::draw_model_instances` with `ModelInstance::color` (placement opacity and status colour, engine terrain-model materials). Overlays use world lines; fallback quads use the shared 4,096-quad budget.
- Shader packs/resource packs that replace block models or world rendering may alter mod appearance.
- `export_unloaded_mode`: `0` refuses saving when selected chunks are not loaded; `1` explicitly writes unloaded chunks as air.
