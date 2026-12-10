// Paints the resolved canvas texture over the callback rectangle.
//
// The board pass clears its target to the canvas colour, so the blit replaces
// the pixels instead of blending: an alpha blend would double the background
// where the offscreen target already holds it.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    // One triangle large enough to cover the viewport. The callback sets the
    // viewport to its rectangle, so no vertex buffer is needed.
    var corners = array<vec2<f32>, 3>(
        vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0),
    );
    let corner = corners[index];
    var out: VertexOut;
    out.position = vec4(corner, 0.0, 1.0);
    // NDC y points up; a texture row zero is the top.
    out.uv = vec2((corner.x + 1.0) * 0.5, (1.0 - corner.y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, in.uv);
}
