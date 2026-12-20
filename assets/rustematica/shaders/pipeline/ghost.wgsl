fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    // Ghost block shader — полупрозрачные блоки схемы
    // input.color содержит RGBA в linear light
    // input.uv — текстурные координаты
    // input.position — позиция в блоках относительно камеры

    // Прозрачность зависит от coverage (alpha в color)
    // Блоки с match будут зелёными, missing красными и т.д.
    // Мод определяет цвет через quad submit

    return input.color;
}
