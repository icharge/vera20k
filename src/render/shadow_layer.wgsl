// VERA's sun shadow layer (`render::shadow_layer`): not gamemd.
//
// `vs_mark`/`fs_mark` draw a voxel unit's own shadow stencil (its unit atlas
// picture) into an R8 coverage layer, leaned away from the lab's sun: the
// quad's far side moves along `fx_params.xy` (the screen direction the shadow
// falls, scaled by the stretch), its near side stays under the unit.
// `vs_full`/`fs_darken` then blur that layer and darken the battlefield
// under it, once for the whole screen.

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

struct Instance {
    @location(0) position: vec2f,
    @location(1) size: vec2f,
    @location(2) uv_origin: vec2f,
    @location(3) uv_size: vec2f,
    @location(9) fx_params: vec4f,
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
    let centre = instance.position + 0.5 * instance.size;
    let fall = instance.fx_params.xy;
    let length = max(length(fall), 1e-6);
    let dir = fall / length;
    // How far this corner lies along the fall, from the near edge.
    let reach = 0.5 * (abs(dir.x) * instance.size.x + abs(dir.y) * instance.size.y);
    let along = dot(world - centre, dir) + reach;
    let leaned = world + fall * along;
    let pixel = (leaned - camera.camera_pos) * camera.zoom;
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
