// VERA's sun shadow layer, second half (`render::shadow_layer`): blur the
// coverage layer `shadow_layer.wgsl` marked and darken the battlefield under
// it, once for the whole screen. Not gamemd.

struct Darken {
    // x: darkness at full coverage (0..1); y: blur radius in pixels.
    params: vec4f,
};

@group(0) @binding(0) var layer: texture_2d<f32>;
@group(0) @binding(1) var<uniform> darken: Darken;

@vertex
fn vs_full(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4f {
    var corners = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
    return vec4f(corners[idx], 0.0, 1.0);
}

@fragment
fn fs_darken(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let size = vec2i(textureDimensions(layer));
    let centre = vec2i(position.xy);
    let radius = i32(darken.params.y);
    var total = 0.0;
    var count = 0.0;
    for (var dy = -radius; dy <= radius; dy += 1) {
        for (var dx = -radius; dx <= radius; dx += 1) {
            let at = clamp(centre + vec2i(dx, dy), vec2i(0), size - 1);
            total += textureLoad(layer, at, 0).r;
            count += 1.0;
        }
    }
    // Twice the blurred share, capped: the shadow stays full up to its own
    // edge (no lighter seam where it meets a wall) and fades just outside it.
    let coverage = min(2.0 * total / max(count, 1.0), 1.0);
    if (coverage <= 0.0) {
        discard;
    }
    return vec4f(0.0, 0.0, 0.0, coverage * darken.params.x);
}
