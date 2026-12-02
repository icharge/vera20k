// VERA's sun shadow layer (`render::shadow_layer`): not gamemd.
//
// `vs_mark`/`fs_mark` lay each voxel unit's silhouette (its unit atlas
// picture) on the ground away from the lab's sun, into an R8 coverage layer:
// a pixel `h` rows above the picture's bottom drops `lean.w * h` rows and
// slides `lean.z * h` along the screen direction the shadow falls
// (`lean.xy`), as a sun at that height would cast it. `shadow_darken.wgsl`
// then blurs the layer and darkens the battlefield under it.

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
@group(1) @binding(0) var atlas: texture_2d<u32>;
@group(1) @binding(1) var atlas_hd: texture_2d<u32>;
// xy: the screen direction shadows fall (unit length); z: slide per row of
// height; w: drop per row of height.
@group(2) @binding(0) var<uniform> lean: vec4f;

struct Instance {
    @location(0) position: vec2f,
    @location(1) size: vec2f,
    @location(2) uv_origin: vec2f,
    @location(3) uv_size: vec2f,
};

struct MarkOutput {
    @builtin(position) clip_position: vec4f,
    @location(0) atlas_uv: vec2f,
};

@vertex
fn vs_mark(@builtin(vertex_index) idx: u32, instance: Instance) -> MarkOutput {
    var quad = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(0.0, 1.0),
        vec2f(0.0, 1.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0),
    );
    let local = quad[idx];
    let world = instance.position + local * instance.size;
    // A voxel picture's ground contact sits about 62% down its quad (the
    // rows below are the lower hull seen from above); only what stands above
    // it casts.
    let contact = instance.position.y + 0.62 * instance.size.y;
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
    return out;
}

@fragment
fn fs_mark(in: MarkOutput) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(atlas));
    if (textureLoad(atlas, vec2i(in.atlas_uv * size), 0).r == 0u) {
        discard;
    }
    return vec4f(1.0);
}
