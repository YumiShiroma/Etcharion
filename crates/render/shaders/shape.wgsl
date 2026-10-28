struct Camera {
    centre: vec2<f32>,
    scale: f32,
    min_px: f32,
    viewport: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;

struct Instance {
    @location(0) centre: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) radius: f32,
    @location(3) rotation: f32,
    @location(4) colour: vec4<f32>,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) radius: f32,
    @location(3) colour: vec4<f32>,
};

fn to_clip(p: vec2<f32>) -> vec4<f32> {
    let world = p - camera.centre;
    let screen = vec2(world.x, -world.y) * camera.scale;
    return vec4(screen / (camera.viewport * 0.5), 0.0, 1.0);
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
        vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0),
    );
    let corner = corners[index];

    // Level of detail: a flash smaller than the threshold is dropped.
    let smallest = min(instance.half.x, instance.half.y) * 2.0;
    if (smallest * camera.scale < camera.min_px) {
        var culled: VertexOut;
        culled.position = vec4(2.0, 2.0, 2.0, 1.0);
        culled.local = vec2(0.0, 0.0);
        culled.half = vec2(0.0, 0.0);
        culled.radius = 0.0;
        culled.colour = vec4(0.0, 0.0, 0.0, 0.0);
        return culled;
    }

    let margin = 2.0 / camera.scale;
    let extent = instance.half + vec2(margin, margin);
    let local = corner * extent;

    let c = cos(instance.rotation);
    let s = sin(instance.rotation);
    let rotated = vec2(local.x * c - local.y * s, local.x * s + local.y * c);

    var out: VertexOut;
    out.position = to_clip(instance.centre + rotated);
    out.local = local;
    out.half = instance.half;
    out.radius = instance.radius;
    out.colour = instance.colour;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // Rounded-box signed distance: a rectangle with radius 0, a circle with
    // radius equal to both half extents, an obround in between.
    let q = abs(in.local) - (in.half - vec2(in.radius, in.radius));
    let d = length(max(q, vec2(0.0, 0.0))) + min(max(q.x, q.y), 0.0) - in.radius;

    let aa = 1.0 / camera.scale;
    let alpha = 1.0 - smoothstep(-aa, aa, d);
    if (alpha <= 0.002) {
        discard;
    }
    return vec4(in.colour.rgb, in.colour.a * alpha);
}
