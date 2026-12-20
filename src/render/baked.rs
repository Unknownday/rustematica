//! Кэш запечённых квадов моделей блоков и построение из них текстурированных
//! quads для `pipeline_quads`.
//!
//! `ModelInstance::tint` в Horizon умножает альфу только на грани с tint index,
//! поэтому через него нельзя сделать полупрозрачными обычные блоки (камень,
//! доски, лестницы и т.п.). Здесь квады берутся из `modify_baking_result` (уже
//! с UV, спрайтами и поворотами blockstate) и рисуются нашими pipeline'ами
//! `rustematica:tex_*`, где альфа и цвет статуса применяются к каждой грани.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use mod_api::PipelineQuad;

/// Специальный «спрайт» для неправильно установленных блоков: рисуются
/// плоским ярко-красным цветом через untextured pipeline `rustematica:ghost`.
pub const STATUS_FLAT_SPRITE: &str = "__rustematica_status_flat__";

use super::block_models::{model_transform, ModelPart};
use super::ghost::GhostBlockData;
use crate::compare::block_state::CellStatus;

/// Один запечённый квад модели (в локальных координатах блока 0..1).
#[derive(Clone, Debug)]
pub struct CachedQuad {
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    pub sprite: Arc<str>,
    /// Tint index модели, -1 если грань не тонируется.
    pub tint_index: i32,
    /// Множитель затенения по направлению грани (уже с учётом `shade`).
    pub shade: f32,
    /// Явный ARGB цвет квада из модели (0xFFFFFFFF если не задан).
    pub color_mul: u32,
    /// Грань соседа, которая полностью скрывает этот квад (cullface модели).
    pub cull_face: Option<mod_api::Direction>,
    /// Направление (нормаль) грани в локальных координатах модели.
    pub facing: mod_api::Direction,
}

/// Все запечённые standalone-модели: id модели -> квады.
#[derive(Default, Clone, Debug)]
pub struct BakedQuadCache {
    pub models: BTreeMap<String, Vec<CachedQuad>>,
    /// Битовая маска полных граней куба по направлениям для каждой модели.
    pub face_masks: BTreeMap<String, u8>,
}

impl BakedQuadCache {
    pub fn quads(&self, model_id: &str) -> Option<&[CachedQuad]> {
        self.models.get(model_id).map(Vec::as_slice)
    }

    /// Маска полных граней модели (биты направлений).
    pub fn face_mask(&self, model_id: &str) -> u8 {
        self.face_masks.get(model_id).copied().unwrap_or(0)
    }
}

const ALL_DIRS: [mod_api::Direction; 6] = [
    mod_api::Direction::Down,
    mod_api::Direction::Up,
    mod_api::Direction::North,
    mod_api::Direction::South,
    mod_api::Direction::West,
    mod_api::Direction::East,
];

fn dir_bit(dir: mod_api::Direction) -> u8 {
    match dir {
        mod_api::Direction::Down => 1,
        mod_api::Direction::Up => 2,
        mod_api::Direction::North => 4,
        mod_api::Direction::South => 8,
        mod_api::Direction::West => 16,
        mod_api::Direction::East => 32,
    }
}

fn opposite_dir(dir: mod_api::Direction) -> mod_api::Direction {
    match dir {
        mod_api::Direction::Down => mod_api::Direction::Up,
        mod_api::Direction::Up => mod_api::Direction::Down,
        mod_api::Direction::North => mod_api::Direction::South,
        mod_api::Direction::South => mod_api::Direction::North,
        mod_api::Direction::West => mod_api::Direction::East,
        mod_api::Direction::East => mod_api::Direction::West,
    }
}

fn normal_dir(n: [f64; 3]) -> mod_api::Direction {
    let axis = if n[0].abs() >= n[1].abs() && n[0].abs() >= n[2].abs() {
        0
    } else if n[1].abs() >= n[2].abs() {
        1
    } else {
        2
    };
    match (axis, n[axis] >= 0.0) {
        (0, true) => mod_api::Direction::East,
        (0, false) => mod_api::Direction::West,
        (1, true) => mod_api::Direction::Up,
        (1, false) => mod_api::Direction::Down,
        (2, true) => mod_api::Direction::South,
        _ => mod_api::Direction::North,
    }
}

/// Повернуть направление грани вместе с blockstate-поворотом части модели.
pub(crate) fn rotate_direction(part: &ModelPart, dir: mod_api::Direction) -> mod_api::Direction {
    let v = dir_vec(dir);
    let m = super::block_models::rotation_matrix(part.x, part.y, part.z);
    let w = [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ];
    normal_dir(w)
}

/// Маска полных граней блока в мировых направлениях с учётом поворотов частей.
pub fn world_face_mask(cache: &BakedQuadCache, parts: &[ModelPart]) -> u8 {
    let mut out = 0u8;
    for part in parts {
        let mask = cache.face_mask(&part.model);
        if mask == 0 {
            continue;
        }
        for dir in ALL_DIRS {
            if mask & dir_bit(dir) != 0 {
                out |= dir_bit(rotate_direction(part, dir));
            }
        }
    }
    out
}

fn dir_axis_sign(dir: mod_api::Direction) -> (usize, f32) {
    match dir {
        mod_api::Direction::Down => (1, 0.0),
        mod_api::Direction::Up => (1, 1.0),
        mod_api::Direction::North => (2, 0.0),
        mod_api::Direction::South => (2, 1.0),
        mod_api::Direction::West => (0, 0.0),
        mod_api::Direction::East => (0, 1.0),
    }
}

/// Проверить, что квад с данным cullface покрывает всю грань куба.
fn quad_covers_face(quad: &CachedQuad, dir: mod_api::Direction) -> bool {
    let Some(cf) = quad.cull_face else {
        return false;
    };
    if cf != dir {
        return false;
    }
    let (axis, plane) = dir_axis_sign(dir);
    let eps = 1e-4f32;
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &quad.positions {
        if (p[axis] - plane).abs() > eps {
            return false;
        }
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    for i in 0..3 {
        if i == axis {
            continue;
        }
        if (min[i] - 0.0).abs() > eps || (max[i] - 1.0).abs() > eps {
            return false;
        }
    }
    true
}

fn model_face_mask(quads: &[CachedQuad]) -> u8 {
    let mut mask = 0u8;
    for dir in ALL_DIRS {
        if quads.iter().any(|q| quad_covers_face(q, dir)) {
            mask |= dir_bit(dir);
        }
    }
    mask
}

fn dir_vec(dir: mod_api::Direction) -> [f64; 3] {
    match dir {
        mod_api::Direction::Down => [0.0, -1.0, 0.0],
        mod_api::Direction::Up => [0.0, 1.0, 0.0],
        mod_api::Direction::North => [0.0, 0.0, -1.0],
        mod_api::Direction::South => [0.0, 0.0, 1.0],
        mod_api::Direction::West => [-1.0, 0.0, 0.0],
        mod_api::Direction::East => [1.0, 0.0, 0.0],
    }
}

fn facing_shade(facing: mod_api::Direction) -> f32 {
    match facing {
        mod_api::Direction::Up => 1.0,
        mod_api::Direction::Down => 0.55,
        mod_api::Direction::North | mod_api::Direction::South => 0.8,
        mod_api::Direction::East | mod_api::Direction::West => 0.65,
    }
}

/// Захватить квады всех зарегистрированных standalone-моделей во время
/// `modify_baking_result`.
pub fn capture_baking_result(
    event: &mut mod_api::ModifyBakingResultEvent<'_, '_>,
    extra_models: &[String],
) -> BakedQuadCache {
    let mut ids: BTreeSet<String> = super::all_registered_vanilla_models()
        .map(str::to_string)
        .collect();
    for model in extra_models {
        ids.insert(model.clone());
    }
    let mut cache = BakedQuadCache::default();
    for id in ids {
        let Some(view) = event
            .models
            .model(mod_api::BakedModelKey::Standalone(&id))
        else {
            continue;
        };
        let mut quads = Vec::new();
        for quad in view.quads() {
            quads.push(CachedQuad {
                positions: *quad.positions,
                uvs: *quad.uvs,
                sprite: Arc::<str>::from(quad.sprite),
                tint_index: quad.tint_index.unwrap_or(-1),
                shade: if quad.shade { facing_shade(quad.facing) } else { 1.0 },
                color_mul: quad.color.map(|c| c as u32).unwrap_or(0xFFFF_FFFF),
                cull_face: quad.cull_face,
                facing: quad.facing,
            });
        }
        let mask = model_face_mask(&quads);
        if mask != 0 {
            cache.face_masks.insert(id.clone(), mask);
        }
        cache.models.insert(id, quads);
    }
    cache
}

/// Спрайты, нужные для построения моделей блоков, встречающихся в схемах.
pub fn sprites_for_blocks<'a>(
    block_ids: impl IntoIterator<Item = &'a str>,
) -> BTreeSet<&'static str> {
    let mut sprites = BTreeSet::new();
    for block_id in block_ids {
        for model in super::models_for_block(block_id) {
            if let Some(list) = super::sprites_for_model(&model) {
                for sprite in list {
                    sprites.insert(*sprite);
                }
            }
        }
    }
    sprites
}

/// Приблизительный цвет биомного тонирования для tinted-граней.
pub fn tint_index_color(block_id: &str, tint_index: i32) -> u32 {
    if tint_index < 0 {
        return 0xFFFF_FFFF;
    }
    if block_id.contains("water") {
        return 0xFF3F_76E4;
    }
    if block_id.contains("leaves")
        || block_id.contains("vine")
        || block_id.contains("moss")
        || block_id.contains("lily_pad")
    {
        return 0xFF6F_B53C;
    }
    if block_id.contains("grass")
        || block_id.contains("fern")
        || block_id.contains("sugar_cane")
        || block_id.contains("potted")
    {
        return 0xFF7F_BF4F;
    }
    if block_id.contains("redstone") {
        return 0xFFFF_4040;
    }
    0xFFFF_FFFF
}

fn mul_channel(a: u32, b: u32, shift: u32) -> u32 {
    let ca = (a >> shift) & 0xFF;
    let cb = (b >> shift) & 0xFF;
    ((ca * cb + 127) / 255) << shift
}

/// Перемножить два RGB цвета (0xRRGGBB).
pub fn mul_rgb(a: u32, b: u32) -> u32 {
    (mul_channel(a, b, 16) | mul_channel(a, b, 8) | mul_channel(a, b, 0)) & 0x00FF_FFFF
}

/// Умножить RGB на коэффициент яркости 0..1.
pub fn shade_rgb(rgb: u32, factor: f32) -> u32 {
    let f = factor.clamp(0.0, 2.0);
    let scale = |c: u32| -> u32 { ((c as f32 * f).round() as u32).min(255) };
    ((scale((rgb >> 16) & 0xFF) << 16)
        | (scale((rgb >> 8) & 0xFF) << 8)
        | scale(rgb & 0xFF))
        & 0x00FF_FFFF
}

/// Итоговая альфа призрачного блока: установленные (Match) блоки рисуются
/// плотной зелёной подсветкой, неправильные — плотным ярко-красным цветом,
/// отсутствующие — полупрозрачные согласно настройке Opacity.
pub fn ghost_alpha(status: Option<CellStatus>, opacity: u8) -> u8 {
    if opacity == 0 {
        return 0;
    }
    match status {
        Some(CellStatus::Match) => opacity.max(235),
        Some(CellStatus::WrongBlock) | Some(CellStatus::WrongState) => opacity.max(240),
        Some(CellStatus::Unknown) => {
            ((opacity as u16 * 45 / 100) as u8).max(20).min(opacity)
        }
        _ => opacity,
    }
}

/// Цветовая подсветка статуса (0xRRGGBB).
pub fn status_rgb(status: Option<CellStatus>) -> u32 {
    match status {
        None => 0x00FF_FFFF,
        Some(CellStatus::Match) => 0x009C_FF9C,
        Some(CellStatus::Missing) => 0x00FF_8F8F,
        Some(CellStatus::WrongBlock) | Some(CellStatus::WrongState) => 0x00FF_2424,
        Some(CellStatus::Extra) => 0x00D0_D0D0,
        Some(CellStatus::Unknown) => 0x00B0_B0B0,
    }
}

/// Готовый текстурированный квад блока: спрайт + геометрия.
pub struct BlockPipelineQuad {
    pub sprite: Arc<str>,
    pub quad: PipelineQuad,
}

/// Преобразовать локальную точку модели (0..1) через матрицу части блока.
fn transform_point(transform: &[f32; 12], p: [f32; 3]) -> [f64; 3] {
    let mut out = [0.0f64; 3];
    for (row, slot) in out.iter_mut().enumerate() {
        *slot = transform[row * 4] as f64 * p[0] as f64
            + transform[row * 4 + 1] as f64 * p[1] as f64
            + transform[row * 4 + 2] as f64 * p[2] as f64
            + transform[row * 4 + 3] as f64;
    }
    out
}

/// Построить мировые текстурированные квады блока по его частям модели.
///
/// Цвет квада = текстура * biome tint * shade * цвет статуса, альфа = прозрачность
/// размещения с учётом статуса (Match почти прозрачный, Missing — полный).
///
/// `None` — для какой-то части нет запечённых квадов (нужен fallback).
/// `Some(vec![])` — модель есть, но геометрии нет (например, баннер).
fn wrong_cube_quads(block: &GhostBlockData, alpha: u8) -> Vec<BlockPipelineQuad> {
    // ??????????? ????????????? ???? ?????????? ????? ????-??????? ?????
    // (?? ?????? ????????? ??????): ??? ?? ?????, ???? ???? ???????? ???? ?
    // ?????? ???, ? ????? ??????? ?????/????????.
    const EPS: f64 = 0.012;
    let lo = -EPS;
    let hi = 1.0 + EPS;
    let faces: [([[f64; 3]; 4], f32); 6] = [
        ([[lo, lo, lo], [lo, lo, hi], [hi, lo, hi], [hi, lo, lo]], 0.55),
        ([[lo, hi, hi], [lo, hi, lo], [hi, hi, lo], [hi, hi, hi]], 1.0),
        ([[lo, lo, lo], [lo, hi, lo], [hi, hi, lo], [hi, lo, lo]], 0.8),
        ([[hi, lo, hi], [hi, hi, hi], [lo, hi, hi], [lo, lo, hi]], 0.8),
        ([[lo, lo, hi], [lo, hi, hi], [lo, hi, lo], [lo, lo, lo]], 0.65),
        ([[hi, lo, lo], [hi, hi, lo], [hi, hi, hi], [hi, lo, hi]], 0.65),
    ];
    let origin = [block.world_x as f64, block.world_y as f64, block.world_z as f64];
    let uv = [[0.0f32, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    faces
        .into_iter()
        .map(|(corners, shade)| {
            let mut world = [[0.0f64; 3]; 4];
            for (i, p) in corners.iter().enumerate() {
                world[i] = [origin[0] + p[0], origin[1] + p[1], origin[2] + p[2]];
            }
            let rgb = shade_rgb(0x00FF_2424, shade);
            let color = ((alpha as u32) << 24) | rgb;
            BlockPipelineQuad {
                sprite: Arc::from(STATUS_FLAT_SPRITE),
                quad: PipelineQuad::new(world, uv, color),
            }
        })
        .collect()
}

pub fn build_block_quads(
    block: &GhostBlockData,
    block_id: &str,
    parts: &[ModelPart],
    cache: &BakedQuadCache,
    occupied: &HashMap<(i32, i32, i32), u8>,
) -> Option<Vec<BlockPipelineQuad>> {
    let opacity = ((block.color >> 24) & 0xFF) as u8;
    let alpha = ghost_alpha(block.status, opacity);
    if alpha == 0 {
        return Some(Vec::new());
    }
    let is_wrong = matches!(
        block.status,
        Some(CellStatus::WrongBlock) | Some(CellStatus::WrongState)
    );
    if is_wrong {
        return Some(wrong_cube_quads(block, alpha));
    }
    // ????????????? ????? ???????????? ??????? ?????? (????? ? ???????),
    // ????????? ? ?????? ??????? ?????? ??? ?????????? Compare: on/highlight.
    let status_tint = if block.status == Some(CellStatus::Match) {
        status_rgb(Some(CellStatus::Match))
    } else if block.color_by_status {
        status_rgb(block.status)
    } else {
        0x00FF_FFFF
    };
    let origin = [block.world_x as f64, block.world_y as f64, block.world_z as f64];
    // ???????? ?????? ????? ?????? ?? ?? ???????, ? ?? ???????????? ??????
    // ??????: ? ????/??????? ????? ?? ???????? ????? (y=0.5 ? ?.?.) ?????
    // ?????????? ?? ?? ????? ? z-fight-??? ? ???????? ??????.
    let eps = if block.status == Some(CellStatus::Match) {
        0.012
    } else {
        0.004
    };
    let mut out = Vec::new();

    for part in parts {
        let quads = cache.quads(&part.model)?;
        let transform = model_transform(part);
        for quad in quads {
            // ???????? ????? ?????, ???? ???????? ???? ????????? ????????? ???
            // ????? (?????? ????, ?????, ???????? ? ?.?.).
            if let Some(local_dir) = quad.cull_face {
                if !occupied.is_empty() {
                    let world_dir = rotate_direction(part, local_dir);
                    let n = dir_vec(world_dir);
                    let neighbor = (
                        block.world_x + n[0] as i32,
                        block.world_y + n[1] as i32,
                        block.world_z + n[2] as i32,
                    );
                    if let Some(mask) = occupied.get(&neighbor) {
                        if mask & dir_bit(opposite_dir(world_dir)) != 0 {
                            continue;
                        }
                    }
                }
            }
            let world_facing = rotate_direction(part, quad.facing);
            let n = dir_vec(world_facing);
            let mut corners = [[0.0f64; 3]; 4];
            for (i, pos) in quad.positions.iter().enumerate() {
                let local = transform_point(&transform, *pos);
                corners[i] = [
                    origin[0] + local[0] + n[0] * eps,
                    origin[1] + local[1] + n[1] * eps,
                    origin[2] + local[2] + n[2] * eps,
                ];
            }
            let biome_tint = tint_index_color(block_id, quad.tint_index);
            let rgb = mul_rgb(
                shade_rgb(mul_rgb(quad.color_mul, biome_tint), quad.shade),
                status_tint,
            );
            let color = ((alpha as u32) << 24) | rgb;
            out.push(BlockPipelineQuad {
                sprite: Arc::clone(&quad.sprite),
                quad: PipelineQuad::new(corners, quad.uvs, color),
            });
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad() -> CachedQuad {
        CachedQuad {
            positions: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]],
            sprite: Arc::from("minecraft:block/stone"),
            tint_index: -1,
            shade: 1.0,
            color_mul: 0xFFFF_FFFF,
            cull_face: None,
            facing: mod_api::Direction::North,
        }
    }

    fn part() -> ModelPart {
        ModelPart {
            model: "minecraft:block/test".to_string(),
            x: 0,
            y: 0,
            z: 0,
        }
    }

    #[test]
    fn ghost_alpha_separates_missing_and_match() {
        assert_eq!(ghost_alpha(None, 170), 170);
        assert_eq!(ghost_alpha(Some(CellStatus::Missing), 170), 170);
        // Установленные блоки плотные и яркие, отсутствующие — полупрозрачные.
        let matched = ghost_alpha(Some(CellStatus::Match), 170);
        assert!(matched > ghost_alpha(Some(CellStatus::Missing), 170));
        assert!(matched >= 235);
        assert_eq!(ghost_alpha(Some(CellStatus::WrongBlock), 170), 240);
        assert_eq!(ghost_alpha(Some(CellStatus::Missing), 0), 0);
    }

    #[test]
    fn block_quads_apply_status_alpha_and_world_position() {
        let mut cache = BakedQuadCache::default();
        cache
            .models
            .insert("minecraft:block/test".to_string(), vec![quad()]);
        let block = GhostBlockData::new(10, 64, -3, "minecraft:stone".into(), (170u32 << 24) | 0x0040C040)
            .with_status(Some(CellStatus::Missing))
            .with_color_by_status(true);
        let solid = std::collections::HashMap::new();
        let quads = build_block_quads(&block, "minecraft:stone", &[part()], &cache, &solid).unwrap();
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].sprite.as_ref(), "minecraft:block/stone");
        assert_eq!((quads[0].quad.color >> 24) as u8, 170);
        assert_eq!(quads[0].quad.color & 0x00FF_FFFF, status_rgb(Some(CellStatus::Missing)));
        for (got, want) in quads[0].quad.corners[0]
            .iter()
            .zip([10.0, 64.0, -3.0].iter())
        {
            assert!((got - want).abs() < 0.01);
        }
        for (got, want) in quads[0].quad.corners[2]
            .iter()
            .zip([11.0, 65.0, -3.0].iter())
        {
            assert!((got - want).abs() < 0.01);
        }

        // ??? ????????? ???? ??????????? (?????), ????? = ???????????? ??????????.
        let plain = GhostBlockData::new(0, 0, 0, "minecraft:stone".into(), (120u32 << 24) | 0x0040C040);
        let plain_quads = build_block_quads(&plain, "minecraft:stone", &[part()], &cache, &solid).unwrap();
        assert_eq!((plain_quads[0].quad.color >> 24) as u8, 120);
        assert_eq!(plain_quads[0].quad.color & 0x00FF_FFFF, 0x00FF_FFFF);
    }

    #[test]
    fn shared_face_with_full_cube_neighbor_is_culled() {
        let mut face = quad();
        face.positions = [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]];
        face.cull_face = Some(mod_api::Direction::East);
        let mut cache = BakedQuadCache::default();
        cache
            .models
            .insert("minecraft:block/test".to_string(), vec![face]);
        let block = GhostBlockData::new(0, 0, 0, "minecraft:stone".into(), (170u32 << 24) | 0x0040C040);
        let mut solid = std::collections::HashMap::new();
        assert_eq!(
            build_block_quads(&block, "minecraft:stone", &[part()], &cache, &solid)
                .unwrap()
                .len(),
            1
        );
        // Сосед справа полностью закрывает грань West (16).
        solid.insert((1, 0, 0), 16u8);
        assert!(
            build_block_quads(&block, "minecraft:stone", &[part()], &cache, &solid)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn block_quads_missing_model_and_rotation() {
        let cache = BakedQuadCache::default();
        let block = GhostBlockData::new(0, 0, 0, "minecraft:stone".into(), (170u32 << 24) | 0x0040C040);
        let solid = std::collections::HashMap::new();
        assert!(build_block_quads(&block, "minecraft:stone", &[part()], &cache, &solid).is_none());

        let mut cache = BakedQuadCache::default();
        cache
            .models
            .insert("minecraft:block/test".to_string(), vec![quad()]);
        let rotated = ModelPart {
            model: "minecraft:block/test".to_string(),
            x: 0,
            y: 1,
            z: 0,
        };
        let quads = build_block_quads(&block, "minecraft:stone", &[rotated], &cache, &solid).unwrap();
        assert_eq!(quads.len(), 1);
        // Неправильный блок рисуется целым плоским ярко-красным кубом.
        let wrong = GhostBlockData::new(0, 0, 0, "minecraft:stone".into(), (170u32 << 24) | 0x0040C040)
            .with_status(Some(CellStatus::WrongBlock));
        let wrong_quads = build_block_quads(&wrong, "minecraft:stone", &[part()], &cache, &solid).unwrap();
        assert_eq!(wrong_quads.len(), 6);
        assert!(wrong_quads
            .iter()
            .all(|q| q.sprite.as_ref() == STATUS_FLAT_SPRITE));
        assert!(wrong_quads
            .iter()
            .all(|q| (q.quad.color >> 24) as u8 == 240));
        assert!(wrong_quads
            .iter()
            .any(|q| q.quad.color & 0x00FF_FFFF == 0x00FF_2424));
        // ??????? ?? 90? ?????? ?????? (0.5, 0.5, 0.5) ????????? (1,0,0) ? (0.5,0,0.5).
        let c = quads[0].quad.corners[1];
        assert!((-0.01..=1.01).contains(&c[0]) && (-0.01..=1.01).contains(&c[1]) && (-0.01..=1.01).contains(&c[2]));
        assert!((c[0] - 1.0).abs() > 1e-3 || (c[2] - 0.0).abs() > 1e-3);
    }
}
