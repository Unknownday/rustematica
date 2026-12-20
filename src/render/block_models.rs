//! Резолвинг blockstate JSON -> ванильные модели блоков и их трансформации.
//!
//! Модели заранее регистрируются в `standalone_models` (см. `vanilla_models_gen.rs`),
//! а во время рендера blockstate читается через `ResourcesHost::resource` и
//! сопоставляется с состоянием блока схемы.

use std::collections::{BTreeMap, HashMap};

use mod_api::{ClientHost, Identifier, ModelRef, PackType};

use crate::json::{parse_json, Json};
use crate::schematic::palette::PaletteEntry;

use super::vanilla_models_gen::{all_vanilla_models, vanilla_block_models, VANILLA_BLOCK_MODELS};

/// Одна часть модели блока с поворотами blockstate (в четвертях оборота).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelPart {
    /// Идентификатор модели (`minecraft:block/oak_stairs`).
    pub model: String,
    /// Поворот по X (0..4).
    pub x: u8,
    /// Поворот по Y (0..4).
    pub y: u8,
    /// Поворот по Z (0..4).
    pub z: u8,
}

impl ModelPart {
    fn new(model: String, x: u8, y: u8, z: u8) -> Self {
        Self { model, x, y, z }
    }
}

#[derive(Clone, Debug)]
enum Cond {
    And(Vec<Cond>),
    Or(Vec<Cond>),
    Props(Vec<(String, Vec<(String, bool)>)>),
}

#[derive(Clone, Debug)]
enum BlockstateDef {
    Variants(Vec<(Vec<(String, String)>, ModelPart)>),
    Multipart(Vec<(Option<Cond>, ModelPart)>),
}

/// Кэш резолвинга блоков и моделей. Очищается при перезагрузке ресурсов.
#[derive(Default)]
pub struct BlockModelResolver {
    defs: HashMap<String, Option<BlockstateDef>>,
    state_parts: HashMap<String, Vec<ModelPart>>,
    models: BTreeMap<String, Option<ModelRef>>,
}

impl BlockModelResolver {
    /// Создать пустой резолвер.
    pub fn new() -> Self {
        Self::default()
    }

    /// Сбросить все кэши (после перезагрузки ресурсов).
    pub fn clear(&mut self) {
        self.defs.clear();
        self.state_parts.clear();
        self.models.clear();
    }

    /// Забыть одну модель (например, если handle устарел).
    pub fn forget_model(&mut self, model_id: &str) {
        self.models.remove(model_id);
    }

    /// Разрешить строку состояния блока в список частей моделей.
    pub fn resolve_parts(
        &mut self,
        host: &dyn ClientHost,
        raw_state_string: &str,
    ) -> Vec<ModelPart> {
        if let Some(parts) = self.state_parts.get(raw_state_string) {
            return parts.clone();
        }
        // Нормализуем состояние (в т.ч. если запись пришла не через load_schematic),
        // затем канонизируем через хост; при невалидном состоянии берём дефолт блока.
        let normalized = PaletteEntry::parse_state_string(raw_state_string).map(|mut entry| {
            crate::version_compat::normalize_entry(&mut entry);
            entry
        });
        let base_string = normalized
            .as_ref()
            .map(PaletteEntry::state_string)
            .unwrap_or_else(|| raw_state_string.to_string());
        let mut canonical = canonical_state_string(host, &base_string);
        if host.block_state_id(&canonical).is_none() {
            if let Some(entry) = normalized.as_ref() {
                if let Some(default_state) =
                    crate::version_defaults_gen::vanilla_default_state(&entry.block_id)
                {
                    canonical = default_state.to_string();
                }
            }
        }
        let Some(entry) = PaletteEntry::parse_state_string(&canonical) else {
            self.state_parts
                .insert(raw_state_string.to_string(), Vec::new());
            return Vec::new();
        };
        let block_id = entry.block_id.clone();
        let props: BTreeMap<String, String> = entry.properties.iter().cloned().collect();

        if !self.defs.contains_key(&block_id) {
            let parsed = load_blockstate(host, &block_id);
            self.defs.insert(block_id.clone(), parsed);
        }
        let parts = match self.defs.get(&block_id).and_then(|d| d.as_ref()) {
            Some(def) => resolve_def(def, &props),
            None => fallback_parts(&block_id),
        };
        self.state_parts
            .insert(raw_state_string.to_string(), parts.clone());
        parts
    }

    /// Получить `ModelRef` для идентификатора модели (с кэшированием).
    pub fn resolve_model(&mut self, host: &dyn ClientHost, model_id: &str) -> Option<ModelRef> {
        if let Some(cached) = self.models.get(model_id) {
            return *cached;
        }
        let result = Identifier::parse(model_id)
            .ok()
            .and_then(|id| host.render_assets().model(&id).ok());
        self.models.insert(model_id.to_string(), result);
        result
    }
}

/// Все ванильные модели (для регистрации в `standalone_models`).
pub fn all_registered_vanilla_models() -> impl Iterator<Item = &'static str> {
    all_vanilla_models()
}

/// Есть ли блок в ванильной таблице моделей.
pub fn is_known_vanilla_block(block_id: &str) -> bool {
    VANILLA_BLOCK_MODELS
        .binary_search_by(|(b, _)| b.cmp(&block_id))
        .is_ok()
}

/// Эвристические модели для блоков вне ванильной таблицы (моды/новые блоки).
pub fn heuristic_models_for_block(block_id: &str) -> Vec<String> {
    let (ns, path) = block_id.split_once(':').unwrap_or(("minecraft", block_id));
    let mut out = vec![format!("{ns}:block/{path}")];
    if path.ends_with("_stairs") {
        out.push(format!("{ns}:block/{path}_inner"));
        out.push(format!("{ns}:block/{path}_outer"));
    } else if path.ends_with("_slab") {
        out.push(format!("{ns}:block/{path}_top"));
    } else if path.ends_with("_fence") {
        out.push(format!("{ns}:block/{path}_post"));
        out.push(format!("{ns}:block/{path}_side"));
    } else if path.ends_with("_wall") {
        out.push(format!("{ns}:block/{path}_post"));
        out.push(format!("{ns}:block/{path}_side"));
        out.push(format!("{ns}:block/{path}_side_tall"));
    } else if path.ends_with("_door") {
        for suffix in ["bottom_left", "bottom_right", "top_left", "top_right"] {
            out.push(format!("{ns}:block/{path}_{suffix}"));
        }
    } else if path.ends_with("_trapdoor") {
        out.push(format!("{ns}:block/{path}_open"));
        out.push(format!("{ns}:block/{path}_top"));
    }
    out
}

/// Модели для блока из ванильной таблицы либо эвристика.
pub fn models_for_block(block_id: &str) -> Vec<String> {
    let known = vanilla_block_models(block_id);
    if !known.is_empty() {
        return known.iter().map(|s| s.to_string()).collect();
    }
    heuristic_models_for_block(block_id)
}

fn canonical_state_string(host: &dyn ClientHost, raw: &str) -> String {
    host.block_state_id(raw)
        .and_then(|state| host.block_state_string(state))
        .unwrap_or_else(|| raw.to_string())
}

fn fallback_parts(block_id: &str) -> Vec<ModelPart> {
    let (ns, path) = block_id.split_once(':').unwrap_or(("minecraft", block_id));
    vec![ModelPart::new(format!("{ns}:block/{path}"), 0, 0, 0)]
}

fn blockstate_resource_id(block_id: &str) -> Option<Identifier> {
    let (ns, path) = block_id.split_once(':')?;
    Identifier::parse(&format!("{ns}:blockstates/{path}.json")).ok()
}

fn load_blockstate(host: &dyn ClientHost, block_id: &str) -> Option<BlockstateDef> {
    let resource_id = blockstate_resource_id(block_id)?;
    let bytes = host.resource(PackType::ClientResources, &resource_id)?;
    let text = String::from_utf8(bytes).ok()?;
    let root = parse_json(&text).ok()?;
    parse_blockstate_def(&root)
}

fn turn_quarters(value: Option<&Json>) -> u8 {
    let angle = value.and_then(|v| v.as_i64()).unwrap_or(0).rem_euclid(360);
    ((angle / 90) % 4) as u8
}

fn parse_model_part(value: &Json) -> Option<ModelPart> {
    let model = value.get_str("model")?.trim().to_string();
    if model.is_empty() {
        return None;
    }
    Some(ModelPart::new(
        model,
        turn_quarters(value.get("x")),
        turn_quarters(value.get("y")),
        turn_quarters(value.get("z")),
    ))
}

fn first_model_part(value: &Json) -> Option<ModelPart> {
    match value {
        Json::Object(_) => parse_model_part(value),
        Json::Array(items) => items.iter().find_map(parse_model_part),
        _ => None,
    }
}

fn parse_variant_key(key: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for pair in key.split(',') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            out.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    out
}

fn parse_terms(value: &Json) -> Vec<(String, bool)> {
    let text = match value {
        Json::Bool(b) => return vec![(if *b { "true".into() } else { "false".into() }, false)],
        Json::String(s) => s.clone(),
        Json::Int(v) => v.to_string(),
        _ => return Vec::new(),
    };
    text.split('|')
        .filter_map(|raw| {
            let raw = raw.trim();
            if raw.is_empty() {
                return None;
            }
            if let Some(rest) = raw.strip_prefix('!') {
                Some((rest.trim().to_string(), true))
            } else {
                Some((raw.to_string(), false))
            }
        })
        .collect()
}

fn parse_cond(value: &Json) -> Option<Cond> {
    let Json::Object(fields) = value else {
        return None;
    };
    if let Some(or_value) = value.get("OR") {
        let items = or_value.as_array()?;
        return Some(Cond::Or(items.iter().filter_map(parse_cond).collect()));
    }
    if let Some(and_value) = value.get("AND") {
        let items = and_value.as_array()?;
        return Some(Cond::And(items.iter().filter_map(parse_cond).collect()));
    }
    let mut props = Vec::new();
    for (key, val) in fields {
        let terms = parse_terms(val);
        if !terms.is_empty() {
            props.push((key.clone(), terms));
        }
    }
    Some(Cond::Props(props))
}

fn parse_blockstate_def(root: &Json) -> Option<BlockstateDef> {
    if let Some(Json::Object(variants)) = root.get("variants") {
        let mut list = Vec::new();
        for (key, value) in variants {
            if let Some(part) = first_model_part(value) {
                list.push((parse_variant_key(key), part));
            }
        }
        if !list.is_empty() {
            return Some(BlockstateDef::Variants(list));
        }
    }
    if let Some(Json::Array(selectors)) = root.get("multipart") {
        let mut list = Vec::new();
        for selector in selectors {
            let cond = match selector.get("when") {
                Some(when) => Some(parse_cond(when)?),
                None => None,
            };
            let Some(apply) = selector.get("apply") else {
                continue;
            };
            if let Some(part) = first_model_part(apply) {
                list.push((cond, part));
            }
        }
        if !list.is_empty() {
            return Some(BlockstateDef::Multipart(list));
        }
    }
    None
}

fn eval_cond(cond: &Cond, props: &BTreeMap<String, String>) -> bool {
    match cond {
        Cond::And(list) => list.iter().all(|c| eval_cond(c, props)),
        Cond::Or(list) => list.iter().any(|c| eval_cond(c, props)),
        Cond::Props(items) => items.iter().all(|(key, terms)| {
            let Some(actual) = props.get(key) else {
                return false;
            };
            terms
                .iter()
                .any(|(value, negated)| (actual == value) ^ *negated)
        }),
    }
}

fn resolve_def(def: &BlockstateDef, props: &BTreeMap<String, String>) -> Vec<ModelPart> {
    match def {
        BlockstateDef::Variants(variants) => {
            let mut best: Option<(usize, usize, &ModelPart)> = None;
            for (pairs, part) in variants {
                let mut matches = true;
                let mut score = 0usize;
                for (key, value) in pairs {
                    match props.get(key) {
                        Some(actual) if actual == value => score += 1,
                        _ => {
                            matches = false;
                            break;
                        }
                    }
                }
                if !matches {
                    continue;
                }
                let exact = pairs.len() == props.len();
                let better = match best {
                    None => true,
                    Some((best_score, best_exact, _)) => {
                        (exact && best_exact == 0)
                            || (exact == (best_exact == 1) && score > best_score)
                    }
                };
                if better {
                    best = Some((score, usize::from(exact), part));
                }
            }
            best.map(|(_, _, part)| vec![part.clone()])
                .unwrap_or_default()
        }
        BlockstateDef::Multipart(selectors) => {
            let mut parts = Vec::new();
            for (cond, part) in selectors {
                let include = cond
                    .as_ref()
                    .map(|c| eval_cond(c, props))
                    .unwrap_or(true);
                if include {
                    parts.push(part.clone());
                }
            }
            parts
        }
    }
}

/// Матрица поворота blockstate (X, Y, Z в четвертях оборота), как в ванильном
/// `BlockModelTransform`: строки результирующей матрицы 3x3.
pub(crate) fn rotation_matrix(x: u8, y: u8, z: u8) -> [[f64; 3]; 3] {
    let mut rows = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for (axis, turns) in [x % 4, y % 4, z % 4].into_iter().enumerate() {
        for _ in 0..turns {
            let a = (axis + 1) % 3;
            let b = (axis + 2) % 3;
            let old = rows[a];
            rows[a] = rows[b];
            rows[b] = [-old[0], -old[1], -old[2]];
        }
    }
    rows
}

/// 3x4-матрица для `ModelInstance`: поворот вокруг центра блока (0.5, 0.5, 0.5).
pub fn model_transform(part: &ModelPart) -> [f32; 12] {
    let m = rotation_matrix(part.x, part.y, part.z);
    let c = 0.5f64;
    let mut out = [0.0f32; 12];
    for row in 0..3 {
        for col in 0..3 {
            out[row * 4 + col] = m[row][col] as f32;
        }
        let rc = m[row][0] * c + m[row][1] * c + m[row][2] * c;
        out[row * 4 + 3] = (c - rc) as f32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_identity_and_y_turns() {
        assert_eq!(rotation_matrix(0, 0, 0), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        // y=1 (axis 1: a=2, b=0): rows[2]=rows[0], rows[0]=-rows[2].
        let y1 = rotation_matrix(0, 1, 0);
        assert_eq!(y1[0], [-0.0, -0.0, -1.0]);
        assert_eq!(y1[1], [0.0, 1.0, 0.0]);
        assert_eq!(y1[2], [1.0, 0.0, 0.0]);
    }

    #[test]
    fn parses_variants_and_selects_exact_match() {
        let json = r#"{
            "variants": {
                "facing=east,half=bottom": {"model": "minecraft:block/oak_stairs"},
                "facing=north,half=top": {"model": "minecraft:block/oak_stairs_inner", "x": 180, "y": 90}
            }
        }"#;
        let root = parse_json(json).unwrap();
        let def = parse_blockstate_def(&root).unwrap();
        let mut props = BTreeMap::new();
        props.insert("facing".to_string(), "north".to_string());
        props.insert("half".to_string(), "top".to_string());
        let parts = resolve_def(&def, &props);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].model, "minecraft:block/oak_stairs_inner");
        assert_eq!((parts[0].x, parts[0].y), (2, 1));
    }

    #[test]
    fn evaluates_multipart_conditions() {
        let json = r#"{
            "multipart": [
                {"apply": {"model": "minecraft:block/oak_fence_post"}},
                {"when": {"north": "true"}, "apply": {"model": "minecraft:block/oak_fence_side"}},
                {"when": {"OR": [{"east": "true"}, {"west": "true"}]}, "apply": {"model": "minecraft:block/oak_fence_side", "y": 90}}
            ]
        }"#;
        let root = parse_json(json).unwrap();
        let def = parse_blockstate_def(&root).unwrap();
        let mut props = BTreeMap::new();
        props.insert("north".to_string(), "true".to_string());
        props.insert("east".to_string(), "false".to_string());
        props.insert("west".to_string(), "false".to_string());
        let parts = resolve_def(&def, &props);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].model, "minecraft:block/oak_fence_post");
        assert_eq!(parts[1].model, "minecraft:block/oak_fence_side");
        props.insert("east".to_string(), "true".to_string());
        let parts = resolve_def(&def, &props);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[2].y, 1);
    }

    #[test]
    fn vanilla_table_covers_models_for_stairs_and_concrete() {
        assert!(is_known_vanilla_block("minecraft:oak_stairs"));
        assert!(is_known_vanilla_block("minecraft:white_concrete"));
        assert!(!is_known_vanilla_block("mymod:unknown_block"));
        let stairs = models_for_block("minecraft:oak_stairs");
        assert!(stairs.iter().any(|m| m == "minecraft:block/oak_stairs"));
        assert!(stairs.iter().any(|m| m == "minecraft:block/oak_stairs_inner"));
        assert!(stairs.iter().any(|m| m == "minecraft:block/oak_stairs_outer"));
        let concrete = models_for_block("minecraft:white_concrete");
        assert!(concrete.iter().any(|m| m == "minecraft:block/white_concrete"));
        let custom = heuristic_models_for_block("mymod:my_slab");
        assert!(custom.iter().any(|m| m == "mymod:block/my_slab"));
        assert!(custom.iter().any(|m| m == "mymod:block/my_slab_top"));
    }

    #[test]
    fn transform_keeps_block_center() {
        let part = ModelPart::new("minecraft:block/oak_stairs".into(), 2, 1, 0);
        let t = model_transform(&part);
        // Центр (0.5,0.5,0.5) должен остаться на месте.
        for row in 0..3 {
            let p = [0.5, 0.5, 0.5];
            let v = t[row * 4] * p[0] + t[row * 4 + 1] * p[1] + t[row * 4 + 2] * p[2] + t[row * 4 + 3];
            assert!((v - 0.5).abs() < 1e-6, "row {row} -> {v}");
        }
    }
}
