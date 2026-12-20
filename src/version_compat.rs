//! Совместимость палитр схем из Minecraft 1.20+ с текущей версией игры (26.3).
//!
//! Форматы `.litematic` и `.schem` хранят block state строками, поэтому
//! структурно схемы 1.20+ уже читаются. Здесь выполняется семантическая
//! нормализация: переименования блоков, изменения свойств block state и
//! заполнение свойств, появившихся в более новых версиях, значениями по
//! умолчанию текущей версии.

use std::collections::BTreeMap;

use crate::schematic::litematic::Schematic;
use crate::schematic::palette::PaletteEntry;
use crate::version_defaults_gen::vanilla_default_state;

/// Минимальная поддерживаемая версия схем (включительно).
pub const MIN_SUPPORTED_MINECRAFT: &str = "1.20";

/// Переименования block id, произошедшие в версиях после 1.20.
pub fn canonical_block_id(block_id: &str) -> String {
    let with_ns = if block_id.contains(':') {
        block_id.to_string()
    } else {
        format!("minecraft:{block_id}")
    };
    match with_ns.as_str() {
        // 1.20.3: grass -> short_grass
        "minecraft:grass" => "minecraft:short_grass".to_string(),
        // 1.21.9: chain -> iron_chain
        "minecraft:chain" => "minecraft:iron_chain".to_string(),
        // Старые переименования (на случай схем до 1.20):
        "minecraft:grass_path" => "minecraft:dirt_path".to_string(),
        "minecraft:sign" => "minecraft:oak_sign".to_string(),
        "minecraft:wall_sign" => "minecraft:oak_wall_sign".to_string(),
        _ => with_ns,
    }
}

fn normalise_creaking_heart(props: &mut BTreeMap<String, String>) {
    // 1.21.3: creaking=disabled|dormant|active
    // 1.21.4: active=true|false
    // 1.21.5+: creaking_heart_state=uprooted|dormant|awake
    if let Some(value) = props.remove("creaking") {
        let mapped = match value.as_str() {
            "active" => "awake",
            "disabled" | "dormant" => "dormant",
            other => other,
        };
        props
            .entry("creaking_heart_state".to_string())
            .or_insert_with(|| mapped.to_string());
    }
    if let Some(value) = props.remove("active") {
        let mapped = match value.as_str() {
            "true" => "awake",
            "false" => "dormant",
            other => other,
        };
        props
            .entry("creaking_heart_state".to_string())
            .or_insert_with(|| mapped.to_string());
    }
    if let Some(value) = props.get("creaking_heart_state").cloned() {
        let mapped = match value.as_str() {
            "active" | "awake" => "awake",
            "disabled" | "dormant" => "dormant",
            "uprooted" => "uprooted",
            _ => "dormant",
        };
        props.insert("creaking_heart_state".to_string(), mapped.to_string());
    }
}

/// Нормализовать одну запись палитры к block state текущей версии.
pub fn normalize_entry(entry: &mut PaletteEntry) {
    if entry.is_air() {
        // air / cave_air / void_air не меняются, но id без namespace нормализуем.
        if !entry.block_id.contains(':') {
            entry.block_id = format!("minecraft:{}", entry.block_id);
        }
        return;
    }
    let block_id = canonical_block_id(&entry.block_id);
    let mut props: BTreeMap<String, String> = entry.properties.iter().cloned().collect();

    if block_id == "minecraft:creaking_heart" {
        normalise_creaking_heart(&mut props);
    }

    // Для ванильных блоков текущей версии: убираем несуществующие свойства
    // и заполняем недостающие (появившиеся в новых версиях) значениями по умолчанию.
    if let Some(default_state) = vanilla_default_state(&block_id) {
        if let Some(default_entry) = PaletteEntry::parse_state_string(default_state) {
            let defaults: BTreeMap<String, String> =
                default_entry.properties.iter().cloned().collect();
            props.retain(|key, _| defaults.contains_key(key));
            for (key, value) in defaults {
                props.entry(key).or_insert(value);
            }
        }
    }

    entry.block_id = block_id;
    entry.properties = props.into_iter().collect();
    entry.canonicalize();
}

/// Нормализовать палитры всех регионов схемы (после загрузки из файла).
pub fn normalize_schematic(schematic: &mut Schematic) {
    for region in &mut schematic.regions {
        for entry in region.palette.entries_mut() {
            normalize_entry(entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(state: &str) -> PaletteEntry {
        PaletteEntry::parse_state_string(state).unwrap()
    }

    #[test]
    fn renames_blocks_after_1_20() {
        let mut e = entry("minecraft:grass");
        normalize_entry(&mut e);
        assert_eq!(e.block_id, "minecraft:short_grass");

        let mut e = entry("minecraft:chain[axis=x,waterlogged=false]");
        normalize_entry(&mut e);
        assert_eq!(e.block_id, "minecraft:iron_chain");
        assert_eq!(
            e.properties,
            vec![
                ("axis".to_string(), "x".to_string()),
                ("waterlogged".to_string(), "false".to_string())
            ]
        );
    }

    #[test]
    fn fills_properties_added_in_newer_versions() {
        let mut barrier = entry("minecraft:barrier");
        normalize_entry(&mut barrier);
        assert!(barrier
            .properties
            .contains(&("waterlogged".to_string(), "false".to_string())));

        let mut head = entry("minecraft:player_head[rotation=3]");
        normalize_entry(&mut head);
        assert!(head
            .properties
            .contains(&("powered".to_string(), "false".to_string())));
        assert!(head
            .properties
            .contains(&("rotation".to_string(), "3".to_string())));

        let mut spawner = entry("minecraft:trial_spawner[trial_spawner_state=active]");
        normalize_entry(&mut spawner);
        assert!(spawner
            .properties
            .contains(&("ominous".to_string(), "false".to_string())));
        assert!(spawner
            .properties
            .contains(&("trial_spawner_state".to_string(), "active".to_string())));
    }

    #[test]
    fn maps_creaking_heart_property_history() {
        let mut old_enum = entry("minecraft:creaking_heart[axis=x,creaking=active]");
        normalize_entry(&mut old_enum);
        assert_eq!(
            old_enum
                .properties
                .iter()
                .find(|(k, _)| k == "creaking_heart_state")
                .map(|(_, v)| v.as_str()),
            Some("awake")
        );
        assert!(!old_enum.properties.iter().any(|(k, _)| k == "creaking"));

        let mut old_bool = entry("minecraft:creaking_heart[active=true,axis=y,natural=true]");
        normalize_entry(&mut old_bool);
        assert_eq!(
            old_bool
                .properties
                .iter()
                .find(|(k, _)| k == "creaking_heart_state")
                .map(|(_, v)| v.as_str()),
            Some("awake")
        );
        assert!(!old_bool.properties.iter().any(|(k, _)| k == "active"));

        let mut dormant = entry("minecraft:creaking_heart[active=false,axis=z]");
        normalize_entry(&mut dormant);
        assert_eq!(
            dormant
                .properties
                .iter()
                .find(|(k, _)| k == "creaking_heart_state")
                .map(|(_, v)| v.as_str()),
            Some("dormant")
        );
    }

    #[test]
    fn unknown_block_keeps_its_properties() {
        let mut e = entry("mymod:custom_block[foo=bar]");
        normalize_entry(&mut e);
        assert_eq!(e.block_id, "mymod:custom_block");
        assert_eq!(e.properties, vec![("foo".to_string(), "bar".to_string())]);
    }

    #[test]
    fn loading_old_litematic_normalizes_palette() {
        use crate::schematic::litematic::{load_schematic, Schematic};
        use crate::schematic::palette::Palette;
        use crate::schematic::region::RegionInfo;
        use crate::schematic::transform::LocalBlockPos;

        let mut palette = Palette::new();
        palette.add(PaletteEntry::new("minecraft:air".into(), vec![]));
        palette.add(PaletteEntry::new("minecraft:grass".into(), vec![]));
        palette.add(PaletteEntry::new("minecraft:barrier".into(), vec![]));
        palette.add(PaletteEntry::new(
            "minecraft:creaking_heart".into(),
            vec![("axis".into(), "x".into()), ("creaking".into(), "active".into())],
        ));
        palette.add(PaletteEntry::new(
            "minecraft:player_head".into(),
            vec![("rotation".into(), "0".into())],
        ));
        let region = RegionInfo::from_ids(
            "Old".into(),
            LocalBlockPos::new(0, 0, 0),
            LocalBlockPos::new(4, 1, 1),
            palette,
            &[1, 2, 3, 4],
        )
        .unwrap();
        let schematic = Schematic::from_regions("OldVersion", vec![region]);
        let bytes = schematic.to_litematic().unwrap();
        let loaded = load_schematic(&bytes).unwrap();
        let entries: Vec<&PaletteEntry> = loaded.regions[0].palette.iter().collect();

        let grass = entries
            .iter()
            .find(|e| e.block_id == "minecraft:short_grass")
            .expect("grass renamed to short_grass");
        assert_eq!(grass.block_id, "minecraft:short_grass");

        let barrier = entries
            .iter()
            .find(|e| e.block_id == "minecraft:barrier")
            .unwrap();
        assert!(barrier
            .properties
            .contains(&("waterlogged".to_string(), "false".to_string())));

        let heart = entries
            .iter()
            .find(|e| e.block_id == "minecraft:creaking_heart")
            .unwrap();
        assert!(heart
            .properties
            .contains(&("creaking_heart_state".to_string(), "awake".to_string())));
        assert!(!heart.properties.iter().any(|(k, _)| k == "creaking"));

        let head = entries
            .iter()
            .find(|e| e.block_id == "minecraft:player_head")
            .unwrap();
        assert!(head
            .properties
            .contains(&("powered".to_string(), "false".to_string())));
    }
}
