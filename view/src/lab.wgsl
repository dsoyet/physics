@group(0) @binding(0) var<uniform> vp: mat4x4f;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var filtering: sampler;
struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) linear: vec3f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) glyph: f32,
}
@vertex fn vs(@location(0) p: vec3f, @location(1) color: vec4f, @location(2) uv: vec2f) -> Vertex {
    let hi = pow((color.rgb + 0.055) / 1.055, vec3f(2.4));
    let light = select(hi, color.rgb / 12.92, color.rgb <= vec3f(0.04045));
    return Vertex(vp * vec4f(p,1.), light, uv, color.a);
}
@fragment fn fs(v: Vertex) -> @location(0) vec4f {
    var coverage = 1.;
    if v.glyph > 0.9 {
        coverage = textureSampleLevel(atlas, filtering, v.uv, 0.).r;
    }
    if v.glyph > 0. && v.glyph < 0.9 { coverage = v.glyph; }
    return vec4f(v.linear,coverage);
}
