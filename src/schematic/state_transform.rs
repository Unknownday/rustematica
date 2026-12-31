//! Block state transform for placement rotation and mirroring.
//!
//! A rotated or mirrored placement turns its block positions, and the block
//! states must turn with them: stairs, doors, trapdoors, fence gates, logs,
//! signs, rails, fences and walls keep their facing, axis, connections and
//! handedness relative to the schematic. The mapping mirrors vanilla's
//! `BlockState.rotate` / `BlockState.mirror` used by structure templates.

use std::borrow::Cow;

use crate::schematic::palette::PaletteEntry;
use crate::schematic::transform::{Mirror, Rotation};

const HORIZONTAL: [&str; 4] = ["north", "east", "south", "west"];

fn turns(rotation: Rotation) -> u8 {
    match rotation {
        Rotation::R0 => 0,
        Rotation::R90 => 1,
        Rotation::R180 => 2,
        Rotation::R270 => 3,
    }
}

fn is_single_mirror(mirror: Mirror) -> bool {
    matches!(mirror, Mirror::X | Mirror::Z)
}

/// Direction vector transformed by rotation (clockwise map turn) then mirror.
pub fn map_direction(value: &str, rotation: Rotation, mirror: Mirror) -> Option<&'static str> {
    if value == "up" || value == "down" {
        return match value {
            "up" => Some("up"),
            "down" => Some("down"),
            _ => None,
        };
    }
    let mut index = HORIZONTAL.iter().position(|dir| *dir == value)? as i32;
    index = (index + i32::from(turns(rotation))) % 4;
    index = match mirror {
        // Mirror X flips east and west.
        Mirror::X => (4 - index) % 4,
        // Mirror Z flips north and south.
        Mirror::Z => (6 - index) % 4,
        // Both axes: a half turn.
        Mirror::XZ => (index + 2) % 4,
        Mirror::None => index,
    };
    Some(HORIZONTAL[index as usize])
}

fn map_axis(value: &str, rotation: Rotation) -> &'static str {
    match value {
        "x" => {
            if turns(rotation) % 2 == 1 {
                "z"
            } else {
                "x"
            }
        }
        "z" => {
            if turns(rotation) % 2 == 1 {
                "x"
            } else {
                "z"
            }
        }
        _ => "y",
    }
}

fn map_sign_rotation(value: &str, rotation: Rotation, mirror: Mirror) -> Option<i64> {
    let raw: i64 = value.parse().ok()?;
    let mut r = raw.rem_euclid(16);
    r = (r + 4 * i64::from(turns(rotation))).rem_euclid(16);
    r = match mirror {
        Mirror::X => (-r).rem_euclid(16),
        Mirror::Z => (8 - r).rem_euclid(16),
        Mirror::XZ => (r + 8).rem_euclid(16),
        Mirror::None => r,
    };
    Some(r)
}

fn swap_all_left_right(value: &str) -> Option<String> {
    if value.contains("inner_left") {
        Some(value.replace("inner_left", "inner_right"))
    } else if value.contains("inner_right") {
        Some(value.replace("inner_right", "inner_left"))
    } else if value.contains("outer_left") {
        Some(value.replace("outer_left", "outer_right"))
    } else if value.contains("outer_right") {
        Some(value.replace("outer_right", "outer_left"))
    } else {
        None
    }
}

fn swap_outer_left_right(value: &str) -> Option<String> {
    if value.contains("outer_left") {
        Some(value.replace("outer_left", "outer_right"))
    } else if value.contains("outer_right") {
        Some(value.replace("outer_right", "outer_left"))
    } else {
        None
    }
}

fn canonical_rail_pair(a: &str, b: &str) -> Option<&'static str> {
    const PAIRS: [(&str, &str, &str); 6] = [
        ("north", "south", "north_south"),
        ("east", "west", "east_west"),
        ("north", "east", "north_east"),
        ("north", "west", "north_west"),
        ("south", "east", "south_east"),
        ("south", "west", "south_west"),
    ];
    PAIRS.iter().find_map(|(x, y, name)| {
        ((*x == a && *y == b) || (*x == b && *y == a)).then_some(*name)
    })
}

fn map_rail_shape(value: &str, rotation: Rotation, mirror: Mirror) -> Option<String> {
    let parts: Vec<&str> = value.split('_').collect();
    if parts.len() < 2 {
        return None;
    }
    if parts[0] == "ascending" && parts.len() == 2 {
        let dir = map_direction(parts[1], rotation, mirror)?;
        return Some(format!("ascending_{dir}"));
    }
    if parts.len() == 2 {
        let a = map_direction(parts[0], rotation, mirror)?;
        let b = map_direction(parts[1], rotation, mirror)?;
        return canonical_rail_pair(a, b).map(str::to_string);
    }
    None
}

/// Transform a palette entry's properties for a placement rotation and mirror.
pub fn transform_entry<'a>(
    entry: &'a PaletteEntry,
    rotation: Rotation,
    mirror: Mirror,
) -> Cow<'a, PaletteEntry> {
    if rotation == Rotation::R0 && mirror == Mirror::None {
        return Cow::Borrowed(entry);
    }
    let block_id = entry.block_id.as_str();
    // Vanilla leaves these blocks unchanged under template rotation/mirror.
    if matches!(block_id, "minecraft:fire" | "minecraft:chorus_plant") {
        return Cow::Borrowed(entry);
    }
    let original_facing = entry
        .properties
        .iter()
        .find(|(k, _)| k == "facing")
        .map(|(_, v)| v.as_str());
    let mut props = entry.properties.clone();
    for (key, value) in &mut props {
        match key.as_str() {
            "facing" => {
                let is_anvil = matches!(
                    block_id,
                    "minecraft:anvil" | "minecraft:chipped_anvil" | "minecraft:damaged_anvil"
                );
                if !(is_anvil && mirror != Mirror::None) {
                    if let Some(mapped) = map_direction(value, rotation, mirror) {
                        *value = mapped.to_string();
                    }
                }
            }
            "axis" => {
                *value = map_axis(value, rotation).to_string();
            }
            "rotation" => {
                if let Some(mapped) = map_sign_rotation(value, rotation, mirror) {
                    *value = mapped.to_string();
                }
            }
            "north" | "east" | "south" | "west" => {
                if let Some(mapped) = map_direction(key, rotation, mirror) {
                    *key = mapped.to_string();
                }
            }
            "shape" => {
                if let Some(mapped) = map_rail_shape(value, rotation, mirror) {
                    *value = mapped;
                } else {
                    // Stairs shapes follow vanilla's mirror overrides: left/right
                    // shapes swap across north/south reflection, and only outer
                    // shapes swap across east/west reflection when facing flips.
                    let mapped = match (mirror, original_facing) {
                        (Mirror::Z, Some("north" | "south")) => {
                            swap_all_left_right(value)
                        }
                        (Mirror::X, Some("east" | "west")) => {
                            swap_outer_left_right(value)
                        }
                        _ => None,
                    };
                    if let Some(mapped) = mapped {
                        *value = mapped;
                    }
                }
            }
            "hinge" => {
                if is_single_mirror(mirror) {
                    *value = match value.as_str() {
                        "left" => "right".to_string(),
                        "right" => "left".to_string(),
                        other => other.to_string(),
                    };
                }
            }
            "orientation" => {
                if value.contains('_') {
                    let mapped: Vec<String> = value
                        .split('_')
                        .map(|part| {
                            map_direction(part, rotation, mirror)
                                .unwrap_or(part)
                                .to_string()
                        })
                        .collect();
                    *value = mapped.join("_");
                }
            }
            _ => {}
        }
    }
    Cow::Owned(PaletteEntry::new(entry.block_id.clone(), props))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(state: &str) -> PaletteEntry {
        PaletteEntry::parse_state_string(state).unwrap()
    }

    #[test]
    fn stairs_rotate_facing_and_mirror_swaps_shape() {
        let e = entry("minecraft:oak_stairs[facing=north,half=bottom,shape=outer_left,waterlogged=false]");
        let r90 = transform_entry(&e, Rotation::R90, Mirror::None);
        assert_eq!(r90.state_string(), "minecraft:oak_stairs[facing=east,half=bottom,shape=outer_left,waterlogged=false]");
        let mz = transform_entry(&e, Rotation::R0, Mirror::Z);
        assert_eq!(mz.state_string(), "minecraft:oak_stairs[facing=south,half=bottom,shape=outer_right,waterlogged=false]");
        let mx = transform_entry(&e, Rotation::R0, Mirror::X);
        assert_eq!(mx.state_string(), "minecraft:oak_stairs[facing=north,half=bottom,shape=outer_left,waterlogged=false]");
        let mxz = transform_entry(&e, Rotation::R0, Mirror::XZ);
        assert_eq!(mxz.state_string(), "minecraft:oak_stairs[facing=south,half=bottom,shape=outer_left,waterlogged=false]");
        let east_outer = entry("minecraft:oak_stairs[facing=east,half=bottom,shape=outer_left,waterlogged=false]");
        assert_eq!(
            transform_entry(&east_outer, Rotation::R0, Mirror::X).state_string(),
            "minecraft:oak_stairs[facing=west,half=bottom,shape=outer_right,waterlogged=false]"
        );
        let east_inner = entry("minecraft:oak_stairs[facing=east,half=bottom,shape=inner_left,waterlogged=false]");
        assert_eq!(
            transform_entry(&east_inner, Rotation::R0, Mirror::X).state_string(),
            "minecraft:oak_stairs[facing=west,half=bottom,shape=inner_left,waterlogged=false]"
        );
    }

    #[test]
    fn trapdoor_door_and_logs_turn() {
        let trapdoor = entry("minecraft:oak_trapdoor[facing=west,half=top,open=true,powered=false,waterlogged=false]");
        assert_eq!(
            transform_entry(&trapdoor, Rotation::R270, Mirror::None).state_string(),
            "minecraft:oak_trapdoor[facing=south,half=top,open=true,powered=false,waterlogged=false]"
        );
        let door = entry("minecraft:oak_door[facing=east,half=lower,hinge=left,open=false,powered=false]");
        assert_eq!(
            transform_entry(&door, Rotation::R0, Mirror::Z).state_string(),
            "minecraft:oak_door[facing=east,half=lower,hinge=right,open=false,powered=false]"
        );
        let door_fb = entry("minecraft:oak_door[facing=east,half=lower,hinge=left,open=false,powered=false]");
        assert_eq!(
            transform_entry(&door_fb, Rotation::R0, Mirror::X).state_string(),
            "minecraft:oak_door[facing=west,half=lower,hinge=right,open=false,powered=false]"
        );
        let log = entry("minecraft:oak_log[axis=x]");
        assert_eq!(transform_entry(&log, Rotation::R90, Mirror::None).state_string(), "minecraft:oak_log[axis=z]");
    }

    #[test]
    fn fence_connections_and_rail_shapes_follow_rotation() {
        let fence = entry("minecraft:oak_fence[east=true,north=false,south=false,waterlogged=false,west=true]");
        assert_eq!(
            transform_entry(&fence, Rotation::R90, Mirror::None).state_string(),
            "minecraft:oak_fence[east=false,north=true,south=true,waterlogged=false,west=false]"
        );
        let rail = entry("minecraft:rail[shape=north_east,waterlogged=false]");
        assert_eq!(
            transform_entry(&rail, Rotation::R90, Mirror::None).state_string(),
            "minecraft:rail[shape=south_east,waterlogged=false]"
        );
    }

    #[test]
    fn special_cases_match_vanilla_tables() {
        // Anvil facing does not mirror.
        let anvil = entry("minecraft:anvil[facing=north]");
        assert_eq!(
            transform_entry(&anvil, Rotation::R0, Mirror::Z).state_string(),
            "minecraft:anvil[facing=north]"
        );
        assert_eq!(
            transform_entry(&anvil, Rotation::R90, Mirror::None).state_string(),
            "minecraft:anvil[facing=east]"
        );
        // Chest type is not swapped by mirror.
        let chest = entry("minecraft:chest[facing=north,type=left,waterlogged=false]");
        assert_eq!(
            transform_entry(&chest, Rotation::R0, Mirror::Z).state_string(),
            "minecraft:chest[facing=south,type=left,waterlogged=false]"
        );
        // Crafter / jigsaw orientation turns both directions.
        let crafter = entry("minecraft:crafter[crafting=true,orientation=down_east,triggered=false]");
        assert_eq!(
            transform_entry(&crafter, Rotation::R90, Mirror::None).state_string(),
            "minecraft:crafter[crafting=true,orientation=down_south,triggered=false]"
        );
        // Fire and chorus plant keep their connection state.
        let fire = entry("minecraft:fire[age=0,east=true,north=true,south=true,up=true,west=false]");
        assert_eq!(
            transform_entry(&fire, Rotation::R90, Mirror::None).state_string(),
            fire.state_string()
        );
    }

    #[test]
    fn sign_rotation_steps_four_per_quarter_turn() {
        let sign = entry("minecraft:oak_sign[rotation=3,waterlogged=false]");
        assert_eq!(
            transform_entry(&sign, Rotation::R90, Mirror::None).state_string(),
            "minecraft:oak_sign[rotation=7,waterlogged=false]"
        );
        assert_eq!(
            transform_entry(&sign, Rotation::R0, Mirror::X).state_string(),
            "minecraft:oak_sign[rotation=13,waterlogged=false]"
        );
    }
}
