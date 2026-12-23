# Schematic formats

Rustematica is a native Rust port of Litematica (by masa; reference: Litematica Ornithe 1.12.2 v0.40.1) for Horizon, licensed under LGPL-3.0-only (the same license as Litematica). Its schematic formats, normalization and capture behavior follow Litematica; no Minecraft/Mojang game-data tables are bundled.

## Litematica `.litematic`

Rustematica reads and writes GZip-compressed NBT `.litematic` files in Litematica's format (version 6 for written files).

Root compound produced by `Schematic::to_nbt()`:

```text
Root (Compound)
├── MinecraftDataVersion (Int)
├── Version (Int)                       # 6 for written files
├── Metadata (Compound)
│   ├── Name (String)
│   ├── Author (String)
│   ├── Description (String)
│   ├── TimeCreated (Long, unix seconds)
│   ├── TimeModified (Long, unix seconds)
│   ├── EnclosingSize (Compound { x, y, z })
│   ├── RegionCount (Int)
│   ├── TotalBlocks (Int)
│   └── TotalVolume (Int)
└── Regions (Compound)
    └── <RegionName> (Compound)
        ├── Position (Compound { x, y, z })
        ├── Size (Compound { x, y, z })
        ├── BlockStatePalette (List of Compound)
        │   └── { Name: String, Properties: Compound<String, String> }
        ├── BlockStates (LongArray, packed palette ids)
        ├── TileEntities (List, empty on capture)
        ├── Entities (List, empty on capture)
        ├── PendingBlockTicks (List)
        ├── PendingFluidTicks (List)
        └── DataVersion (Int)
```

- Block ids use canonical namespaced ids (`minecraft:oak_stairs`).
- Block properties are stored as a compound of string values (`facing=east`, `half=top`, `shape=straight`, `waterlogged=false`, etc.).
- `BlockStates` uses Litematica's packed long array (bits per entry depend on palette length; ids are not cross-long aligned).
- Region local index order matches Litematica: `(y * size_z + z) * size_x + x`.
- Loading accepts older/newer Litematica versions and normalizes block states through `version_compat`. Supported schematic content covers all Minecraft Java Edition releases from 1.20 through 26.4.1: 1.20, 1.20.1, 1.20.2, 1.20.3, 1.20.4, 1.20.5, 1.20.6, 1.21, 1.21.1, 1.21.2, 1.21.3, 1.21.4, 1.21.5, 1.21.6, 1.21.7, 1.21.8, 1.21.9, 1.21.10, 1.21.11, 26.1, 26.1.1, 26.1.2, 26.2, 26.3, 26.4.1.

## Sponge `.schem`

Read support for Sponge v2 and v3 (GZip NBT or uncompressed NBT accepted where applicable):

- v2: `Palette`, `BlockData`, `Width`, `Height`, `Length`.
- v3: `Blocks.Palette`, `Blocks.Data`, `Width`, `Height`, `Length`.
- Varint-encoded palette ids are decoded into `RegionInfo`.

## World capture format

`/rustematica save-schema <name>` captures a cuboid `(min_x, min_y, min_z)..(max_x, max_y, max_z)` into one region positioned at `(0,0,0)` with size `width × height × length`. Every non-air world block state is stored verbatim (canonicalized property order), including stairs `facing`/`half`/`shape`, slabs `type` (`top`/`bottom`/`double`), glass and pane connection/waterlogged flags, carpets, and tripwire `attached`/`disarmed`/cardinal/powered properties.

Saving rules:

- Unloaded chunks are detected with `LevelRef::is_loaded` before reading.
- With `export_unloaded_mode = 0` (default) saving is refused if any selected chunk is unloaded; with `1` those chunks are explicitly written as air.
- Existing target files require `confirm`; a `.bak` copy is created before replacement.
- Writes go to `<name>.litematic.tmp` and are atomically renamed into place.
