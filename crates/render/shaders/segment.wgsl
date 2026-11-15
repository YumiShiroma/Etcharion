struct Camera {
    centre: vec2<f32>,
    scale: f32,
    min_px: f32,
    viewport: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;

struct Instance {
    @location(0) a: vec2<f32>,
    @location(1) b: vec2<f32>,
    @location(2) half_width: f32,
    @location(3) colour: vec4<f32>,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) length: f32,
    @location(2) half: f32,
    @location(3) colour: vec4<f32>,
};

fn to_clip(p: vec2<f32>) -> vec4<f32> {
    let world = p - camera.centre;
    // NDC y points up and the model's y points up too. Negating here mirrored
    // the board against the pointer, picking and every screen coordinate.
    let screen = world * camera.scale;
    return vec4(screen / (camera.viewport * 0.5), 0.0, 1.0);
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VertexOut {
    // A strip of four: the quad is two triangles (0,1,2) and (2,1,3), and the
    // vertex shader runs once per corner instead of once per list vertex.
    var corners = array<vec2<f32>, 4>(
        vec2(0.0, -1.0), vec2(1.0, -1.0), vec2(0.0, 1.0), vec2(1.0, 1.0),
    );
    let corner = corners[index];

    // A hairline still needs a quad wide enough to hold the antialiased edge:
    // the line itself, three quarters of a pixel at the least, and half a pixel
    // of fade on each side.
    let aa = 1.0 / camera.scale;
    let half = max(instance.half_width, aa * 0.75) + aa * 0.5;

    let delta = instance.b - instance.a;
    let len = max(length(delta), 1e-6);
    let dir = delta / len;
    let normal = vec2(-dir.y, dir.x);
    let along = corner.x * len + (corner.x * 2.0 - 1.0) * half;
    let p = instance.a + dir * along + normal * (corner.y * half);

    var out: VertexOut;
    out.position = to_clip(p);
    out.local = vec2(along, corner.y * half);
    out.length = len;
    out.half = instance.half_width;
    out.colour = instance.colour;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let clamped = clamp(in.local.x, 0.0, in.length);
    let d = distance(in.local, vec2(clamped, 0.0));

    let aa = 1.0 / camera.scale;
    let half = max(in.half, aa * 0.75);
    let alpha = 1.0 - smoothstep(half - aa * 0.5, half + aa * 0.5, d);
    if (alpha <= 0.002) {
        discard;
    }
    return vec4(in.colour.rgb, in.colour.a * alpha);
}
