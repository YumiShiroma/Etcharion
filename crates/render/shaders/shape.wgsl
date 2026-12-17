struct Camera {
    centre: vec2<f32>,
    scale: f32,
    _pad: f32,
    viewport: vec2<f32>,
    _pad2: vec2<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;

struct Instance {
    @location(0) centre: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) radius: f32,
    @location(3) rotation: f32,
    @location(4) colour: vec4<f32>,
    @location(5) hole_centre: vec2<f32>,
    @location(6) hole_radius: f32,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) radius: f32,
    @location(3) colour: vec4<f32>,
    @location(4) hole_centre: vec2<f32>,
    @location(5) hole_radius: f32,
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
    // A strip of four, as in the segment shader: (0,1,2) and (2,1,3).
    var corners = array<vec2<f32>, 4>(
        vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(1.0, 1.0),
    );
    let corner = corners[index];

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
    out.hole_centre = instance.hole_centre;
    out.hole_radius = instance.hole_radius;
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
    var hole_alpha = 1.0;
    if (in.hole_radius > 0.0) {
        let dh = length(in.local - in.hole_centre) - in.hole_radius;
        hole_alpha = smoothstep(-aa, aa, dh);
    }
    let coverage = alpha * hole_alpha;
    if (coverage <= 0.002) {
        discard;
    }
    return vec4(in.colour.rgb, in.colour.a * coverage);
}
