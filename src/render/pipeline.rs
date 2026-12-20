//! Render pipeline registration.

use mod_api::Identifier;

/// Идентификатор пайплайна призрачных блоков.
pub const PIPELINE_ID: &str = "rustematica:ghost";

/// Зарегистрировать render pipeline.
pub fn register_pipeline() -> Option<Identifier> {
    // Этот метод вызывается из register_render_pipelines hook
    // Фактическая регистрация через event.pipelines.push()
    Identifier::parse(PIPELINE_ID).ok()
}

/// Проверить, что pipeline ID валиден.
pub fn is_pipeline_id_valid(id: &str) -> bool {
    id == PIPELINE_ID
}
