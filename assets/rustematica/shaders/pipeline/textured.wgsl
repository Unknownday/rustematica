fn pipeline_fragment(input: PipelineInput) -> vec4<f32> {
    let tex = pipeline_texture(input.uv);
    return vec4<f32>(tex.rgb * input.color.rgb, tex.a * input.color.a);
}
