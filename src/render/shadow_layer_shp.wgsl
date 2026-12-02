// VERA's sun shadow layer for SHP pictures (`render::shadow_layer`): not
// gamemd. As `shadow_layer.wgsl` lays a voxel unit's picture on the ground
// away from the lab's sun, this lays an infantryman's, a building's or a
// tree's SHP frame, from its own atlas page (`sprite_source.wgsl`'s
// bindings): a palette-indexed page covers where its index is not 0, an RGBA
// page where its alpha is.

struct Camera {
    screen_size: vec2f,
    camera_pos: vec2f,
    zoom: f32,
    world_origin_y: f32,
    world_height: f32,
    pad1: f32,
    native_z_origin_y: f32,
    native_z_pan: f32,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var t_sprite: texture_2d<f32>;
@group(1) @binding(3) var source_indices: texture_2d<u32>;
// xy: the screen direction shadows fall (unit length); z: slide per row of
// height; w: drop per row of height.
@group(2) @binding(0) var<uniform> lean: vec4f;

struct Instance {
    @location(0) position: vec2f,
    @location(1) size: vec2f,
    @location(2) uv_origin: vec2f,
    @location(3) uv_size: vec2f,
    @location(15) source_palette: u32,
};

struct MarkOutput {
    @builtin(position) clip_position: vec4f,
    @location(0) atlas_uv: vec2f,
    @location(1) @interpolate(flat) source_palette: u32,
};

@vertex
fn vs_mark(@builtin(vertex_index) idx: u32, instance: Instance) -> MarkOutput {
    var quad = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    let local = quad[idx];
    let world = instance.position + local * instance.size;
    // An SHP frame stands on its bottom rows (a building's foundation, an
    // infantryman's feet): only what stands above them casts.
    let contact = instance.position.y + instance.size.y;
    let height = max(contact - world.y, 0.0);
    let laid = world + vec2f(0.0, lean.w * height) + lean.xy * lean.z * height;
    let pixel = (laid - camera.camera_pos) * camera.zoom;
    var out: MarkOutput;
    out.clip_position = vec4f(
        pixel.x / camera.screen_size.x * 2.0 - 1.0,
        1.0 - pixel.y / camera.screen_size.y * 2.0,
        0.0,
        1.0,
    );
    out.atlas_uv = instance.uv_origin + local * instance.uv_size;
    out.source_palette = instance.source_palette;
    return out;
}

// The screen direction the game's painted shadows fall (right, a little
// up): `vs_painted` turns a painted shadow frame from it to the lab's.
const NATIVE_FALL: vec2f = vec2f(0.974, -0.227);

// A painted shadow frame (the game's own shadow art) turned round its left
// middle, roughly where it meets its object, from the game's direction to
// the lab's, and stretched by the shadow length: at the default sun it is
// the game's own shadow, softened by the darken pass.
@vertex
fn vs_painted(@builtin(vertex_index) idx: u32, instance: Instance) -> MarkOutput {
    var quad = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    let local = quad[idx];
    let world = instance.position + local * instance.size;
    let pivot = instance.position + vec2f(0.0, 0.5 * instance.size.y);
    let c = dot(NATIVE_FALL, lean.xy);
    let s = NATIVE_FALL.x * lean.y - NATIVE_FALL.y * lean.x;
    let d = (world - pivot) * (lean.z / 0.7);
    let laid = pivot + vec2f(c * d.x - s * d.y, s * d.x + c * d.y);
    let pixel = (laid - camera.camera_pos) * camera.zoom;
    var out: MarkOutput;
    out.clip_position = vec4f(
        pixel.x / camera.screen_size.x * 2.0 - 1.0,
        1.0 - pixel.y / camera.screen_size.y * 2.0,
        0.0,
        1.0,
    );
    out.atlas_uv = instance.uv_origin + local * instance.uv_size;
    out.source_palette = instance.source_palette;
    return out;
}

@fragment
fn fs_mark(in: MarkOutput) -> @location(0) vec4f {
    if (in.source_palette != 0u) {
        let size = vec2f(textureDimensions(source_indices));
        if (textureLoad(source_indices, vec2i(in.atlas_uv * size), 0).r == 0u) {
            discard;
        }
    } else {
        let size = vec2f(textureDimensions(t_sprite));
        if (textureLoad(t_sprite, vec2i(in.atlas_uv * size), 0).a <= 0.0) {
            discard;
        }
    }
    return vec4f(1.0);
}
