//! Слой `render_core` — рендеринг схем.

pub mod baked;
pub mod block_models;
pub mod ghost;
pub mod model_sprites_gen;
pub mod layers;
pub mod overlays;
pub mod pipeline;
pub mod vanilla_models_gen;
pub mod worker;

pub use baked::{
    build_block_quads, capture_baking_result, ghost_alpha, sprites_for_blocks, status_rgb,
    world_face_mask, BakedQuadCache, BlockPipelineQuad, STATUS_FLAT_SPRITE,
};
pub use block_models::{
    all_registered_vanilla_models, heuristic_models_for_block, is_known_vanilla_block,
    model_transform, models_for_block, BlockModelResolver, ModelPart,
};
pub use model_sprites_gen::sprites_for_model;
pub use ghost::{GhostBlockData, GhostRendererState, ModelStateCache, box_lines, build_cube_quads, build_textured_cube_quads, collect_placement_blocks, create_ghost_pipeline, create_textured_pipeline, filter_by_layer, is_in_view, is_unplaced_ghost, matches_render_style, origin_marker_lines, region_outline_lines, textured_pipeline_id, translucent_sprite_for_block, translucent_sprites, unplaced_block_outline_lines};
pub use layers::*;
pub use overlays::*;
pub use worker::{collect_snapshot, prepare_ghost_blocks, worker_compare, WorldSnapshot, WorkerState};
