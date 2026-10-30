struct Camera {
    centre: vec2<f32>,
    scale: f32,
    min_px: f32,
    viewport: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;

struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) colour: vec4<f32>,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) colour: vec4<f32>,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    let world = in.position - camera.centre;
    // NDC y points up and the model's y points up too. Negating here mirrored
    // the board against the pointer, picking and every screen coordinate.
    let screen = world * camera.scale;

    var out: VertexOut;
    out.position = vec4(screen / (camera.viewport * 0.5), 0.0, 1.0);
    out.colour = in.colour;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    return in.colour;
}
