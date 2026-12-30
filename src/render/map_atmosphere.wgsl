// Copyright (c) 2026 Halvor Nikolai Rusten and VERA20K contributors.
// SPDX-License-Identifier: GPL-3.0-only
// Additional GPLv3 Section 7 terms apply where applicable; see LEGAL.md.

// Ordinary sRGB snapshots decode on load. Intermediates are linear.
// tactical_shader::world_source supplies block_world, tactical A and fog_noise.
struct Camera {
    screen_size: vec2f,
    camera_pos: vec2f,
    zoom: f32,
    world_origin_y: f32,
    world_height: f32,
    pad0: f32,
    native_z_origin_y: f32,
    native_z_pan: f32,
    subpixel_offset: vec2f,
};
@group(0) @binding(0) var<uniform> camera: Camera;

struct Params {
    rect: vec4f,    // tactical origin and extent in composition pixels
    grade: vec4f,   // grade, contrast, saturation, shadow tint
    shadow: vec4f,  // length, strength, cloud strength, cloud scale
    sun: vec4f,     // strength, centre, width, bloom gain
    weather: vec4f, // bloom threshold, fog, snow, cloud time
    flakes: vec4f,  // two independently wrapped drift offsets
    light: vec4f,   // the map's own light to take out, exposure
    dark_tint: vec4f, // RGB, warm accent protection
    lit_tint: vec4f, // RGB, bend the sun streak
    shadow_absorption: vec4f, // RGB, minimum terrain level
    cloud_absorption: vec4f, // RGB, lower edge of cloud cover
    sun_colour: vec4f, // RGB, snow glint
    fog_colour: vec4f, // RGB, follow scene light
    flake_colour: vec4f,
    flake_shape: vec4f, // squared distance weights, far and near radii
};
@group(1) @binding(0) var<uniform> settings: Params;
@group(1) @binding(1) var ground: texture_2d<f32>;
@group(1) @binding(2) var scene: texture_2d<f32>;
@group(1) @binding(3) var first: texture_2d<f32>;
@group(1) @binding(4) var second: texture_2d<f32>;
@group(1) @binding(5) var linear_filter: sampler;
@group(2) @binding(0) var levels: texture_2d<f32>; // see `level_texels` in map_atmosphere.rs

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

// Maps light their snow anywhere from violet dusk to over-bright blue. The
// palette blitters multiply encoded colours by that light, so divide it out
// in the same space: every map then starts from the art's own white snow.
// Units and buildings carry extra light of their own and are lit closer to
// white, so they lose the map's darkness but only part of its hue. Trees and
// smoke do take the map's full tint: a pixel about as blue as the light is
// treated like the ground, one bluer than that wears a blue house colour.
fn balanced(c: vec3f, object: bool) -> vec3f {
    let level = dot(settings.light.rgb, vec3f(0.3, 0.55, 0.15));
    let own = mix(vec3f(max(level, 0.8 * level + 0.2)), settings.light.rgb, 0.35);
    let shown = srgb_encode(c);
    let tint_cast = 2.0 * settings.light.b / (settings.light.r + settings.light.g) - 1.0;
    let blue = 2.0 * shown.b / max(shown.r + shown.g, 0.02) - 1.0;
    let like = blue / max(tint_cast, 0.05);
    let tinted = smoothstep(0.2, 0.85, like) * (1.0 - smoothstep(1.5, 2.4, like));
    let light = select(settings.light.rgb, mix(own, settings.light.rgb, tinted), object);
    // What is already bright, a snowy roof or a wall under a street lamp,
    // was lit by something else than the map. Lift it less, by one factor for
    // all of its channels, so its detail never runs into flat white.
    let lift = select(1.0, mix(1.0, 0.5 + 0.5 * level, smoothstep(0.25, 0.8, peak(shown))), object);
    let level_free = shown / light * lift;
    // Ground beside a lamp is brighter than the map's light. Bend it over
    // gently so the snow there keeps its texture.
    let over = max(level_free - 0.8, vec3f(0.0));
    return srgb_decode(min(level_free, vec3f(0.8)) + over / (1.0 + 2.2 * over));
}

// Where the game's own building shadows point on screen: right and slightly
// up, so the sun stands low on the left. Measured on the Soviet statue.
const SHADOW_WAY = vec2f(0.975, -0.223);

fn inside(p: vec2f) -> bool {
    return all(p >= settings.rect.xy) && all(p < settings.rect.xy + settings.rect.zw);
}

fn peak(c: vec3f) -> f32 {
    return max(c.r, max(c.g, c.b));
}

fn chroma(c: vec3f) -> f32 {
    return peak(c) - min(c.r, min(c.g, c.b));
}

fn luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// Test raw A before the optional fog lift (stock SHROUD frame 15 is A=2).
// The ground check also protects black where an alpha shape has raised A.
// Never filter visibility across an edge or use a source outside the clip.
fn shroud_visibility(p: vec2f) -> f32 {
    if tactical_a_source.scale == 0.0 { return 1.0; }
    let a_pixel = tactical_a_pixel(p);
    if any(a_pixel < vec2i(0)) || any(a_pixel >= vec2i(textureDimensions(tactical_a))) {
        return 0.0;
    }
    let a = round(textureLoad(tactical_a, a_pixel, 0).r * 255.0);
    return smoothstep(2.0, 112.0, a);
}

fn visibility(p: vec2f, base: vec3f) -> f32 {
    if peak(base) == 0.0 { return 0.0; }
    return shroud_visibility(p);
}

// 0 = ground, 1 = object, 2 = a native destination shadow. Fit one scale
// to all channels, with one RGB565 step of tolerance including truncation.
fn classify(base: vec3f, shown: vec3f) -> u32 {
    if all(base == shown) { return 0u; }
    let g = srgb_encode(base) * 255.0;
    let s = srgb_encode(shown) * 255.0;
    let ratio = dot(g, s) / max(dot(g, g), 1.0);
    if ratio >= 0.4 && ratio <= 0.65 && all(abs(s - ratio * g) <= vec3f(9.0, 5.0, 9.0)) {
        return 2u;
    }
    return 1u;
}

// RGB holds area coverage. Preserve the four exact classifications in A
// through both half-size passes: no blurred glare over a one-pixel infantry edge.
@fragment
fn fs_mask(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let origin = vec2i(pos.xy) * 2;
    var coverage = vec3f(0.0);
    var bits = 0u;
    for (var i = 0u; i < 4u; i++) {
        let pixel = origin + vec2i(i32(i & 1u), i32(i >> 1u));
        let p = vec2f(pixel) + 0.5;
        if !inside(p) { continue; }
        let base = textureLoad(ground, pixel, 0).rgb;
        let vis = visibility(p, base);
        if vis == 0.0 { continue; }
        let kind = classify(base, textureLoad(scene, pixel, 0).rgb);
        bits |= kind << (i * 2u);
        coverage += vec3f(select(0.0, vis, kind == 1u), select(0.0, vis, kind == 2u), vis);
    }
    return vec4f(coverage * 0.25, f32(bits) / 255.0);
}

// The map cell under `flat_at`, a world pixel on the level 0 plane, whole in a
// cell's middle: `iso_to_screen` puts that at ((x - y) * 30, (x + y) * 15 + 30).
fn cell_at(flat_at: vec2f) -> vec2f {
    let across = flat_at.x / 30.0;
    let down = (flat_at.y - 30.0) / 15.0;
    return vec2f(down + across, down - across) * 0.5;
}

// What the map says about the cell there: its ground level, the level of its
// drawn surface (a bridge deck where one is), and two bounds that spare most
// pixels the searches below. Nothing is known outside the map.
fn cell_levels(flat_at: vec2f, outside: vec4f) -> vec4f {
    let cell = vec2i(floor(cell_at(flat_at) + 0.5));
    if any(cell < vec2i(0)) || any(cell >= vec2i(textureDimensions(levels))) { return outside; }
    let encoded = round(textureLoad(levels, cell, 0) * 255.0);
    return encoded + vec4f(1.0, 1.0, 0.0, 1.0) * settings.shadow_absorption.w;
}

// The ground's level blended between cells, so a cliff's zigzag of whole cells
// casts one even edge. Bridges have a sprite shadow of their own.
fn ground_level(flat_at: vec2f) -> f32 {
    let uv = (cell_at(flat_at) + 0.5) / vec2f(textureDimensions(levels));
    return textureSampleLevel(levels, linear_filter, uv, 0.0).r * 255.0 + settings.shadow_absorption.w;
}

// How much higher ground hides the sun from the ground drawn at `world`. Each
// level lifts the picture 15 pixels, and the sun sinks one level in 14 pixels
// of shadow like the game's own shadows, or in more for a longer `length`.
fn cliff_shadow(p: vec2f, length: f32) -> f32 {
    let world = block_world(p) + camera.camera_pos;
    // The drawn surface is the highest one that reaches this pixel.
    let highest = vec4f(0.0, 0.0, 18.0, 18.0);
    var height = cell_levels(world, highest).b;
    var here = highest;
    let lowest = settings.shadow_absorption.w;
    for (; height >= lowest; height -= 1.0) {
        here = cell_levels(world + vec2f(0.0, height * 15.0), highest);
        if here.g >= height { break; }
    }
    height = max(height, lowest);
    // On a rock face the art has its own light and dark sides.
    if height > lowest && here.g > height + 0.5 { return 0.0; }
    let sink = 1.0 / (14.0 + 0.3 * length);
    // Nothing toward the sun stands high enough: most of any map.
    if here.a - height - 14.0 * sink <= 0.7 { return 0.0; }
    let foot = world + vec2f(0.0, height * 15.0);
    var hidden = 0.0;
    for (var i = 2; i <= 29; i++) {
        let far = f32(i) * 7.0;
        let rise = ground_level(foot - SHADOW_WAY * far) - height;
        // One level is a walkable ramp. Only a real step casts a shadow.
        let shade = smoothstep(0.7, 2.0, rise - far * sink);
        if shade > hidden {
            let caster = p - (SHADOW_WAY * far + vec2f(0.0, rise * 15.0)) * camera.zoom;
            if !inside(caster) || shroud_visibility(caster) > 0.0 {
                hidden = shade;
                if hidden == 1.0 { break; }
            }
        }
    }
    return hidden;
}

// How much of the mask there is an object or a shadow rather than bare ground.
fn covered(uv: vec2f) -> f32 {
    let there = textureSampleLevel(first, linear_filter, uv, 0.0);
    return min(there.r + there.g, 1.0);
}

// No sprite foot or height is known here, so never guess a shadow from a
// sprite's outline. Draw out the native shadows along their own direction as
// a lower sun would: search toward the light at fixed distances, without
// temporal jitter or a simulation random draw.
@fragment
fn fs_march(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let here = textureLoad(first, vec2i(pos.xy), 0);
    var projected = 0.0;
    if here.b > here.r && settings.shadow.x > 0.0 && settings.shadow.y > 0.0 {
        let size = vec2f(textureDimensions(first)) * 2.0;
        let span = SHADOW_WAY * (settings.shadow.x * camera.zoom);
        let crumb = SHADOW_WAY * (4.0 * camera.zoom);
        for (var i = 0; i < 20; i++) {
            let t = f32(i) / 19.0;
            // Farther along a shadow only gets weaker.
            let most = 1.0 - smoothstep(0.0, 1.0, t);
            if projected >= most { break; }
            let q = pos.xy * 2.0 - span * t;
            if !inside(q) { break; }
            let source = textureSampleLevel(first, linear_filter, q / size, 0.0);
            if source.b == 0.0 { break; }
            var reached = source.g * most;
            if settings.sun_colour.w == 0.0 && i > 0 && reached > projected {
                // Toward the light a real shadow leads on into more shadow or
                // into its owner. Behind the tiny shadows of ore and pebbles
                // lies bare ground: drawn out, a field of them would merge
                // into one brown patch.
                reached = min(source.g, min(covered((q - crumb) / size), covered((q - 2.0 * crumb) / size))) * most;
            }
            projected = max(projected, reached);
        }
    }
    // The sprite shadow is used up here: hand the object coverage on instead.
    // Visibility has done its work too: its channel carries the cliffs' shade.
    var cliff = 0.0;
    if here.b > 0.0 && settings.shadow.x > 0.0 && settings.shadow.y > 0.0 {
        cliff = cliff_shadow(pos.xy * 2.0, settings.shadow.x);
    }
    return vec4f(projected, here.r, cliff, here.a);
}

// The far end of a shadow is weaker and more blurred than its start. Ground
// just below a sprite's edge also darkens a little, which seats it. The object
// coverage is used up here, so its channel takes the clouds, which are far
// too broad to need every pixel.
@fragment
fn fs_soften(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let here = textureLoad(first, vec2i(pos.xy), 0);
    let inv = 1.0 / vec2f(textureDimensions(first));
    let reach = mix(3.2, 1.1, smoothstep(0.3, 1.0, here.r)) * camera.zoom;
    var shade = 0.0;
    var contact = 0.0;
    var cliff = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            let at = vec2f(f32(x), f32(y));
            shade += textureSampleLevel(first, linear_filter, (pos.xy + at * reach) * inv, 0.0).r * weight;
            cliff += textureSampleLevel(first, linear_filter, (pos.xy + at * (3.5 * camera.zoom)) * inv, 0.0).b * weight;
            let above = pos.xy + (at * 1.6 - vec2f(0.0, 2.2)) * camera.zoom;
            contact += textureSampleLevel(first, linear_filter, above * inv, 0.0).g * weight;
        }
    }
    var cover = 0.0;
    if settings.shadow.z > 0.0 {
        cover = clouds(block_world(pos.xy * 2.0) + camera.camera_pos);
    }
    return vec4f(1.0 - (1.0 - shade) * (1.0 - 0.8 * contact), cover, cliff, here.a);
}

// Threshold before downsampling so a one-pixel laser survives. Include a
// fraction of the strongest texel as well as the 4x4 energy average.
@fragment
fn fs_bright(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let origin = vec2i(pos.xy) * 4;
    var sum = vec3f(0.0);
    var hottest = vec3f(0.0);
    for (var i = 0; i < 16; i++) {
        let pixel = origin + vec2i(i % 4, i / 4);
        let p = vec2f(pixel) + 0.5;
        if !inside(p) { continue; }
        let shown = textureLoad(scene, pixel, 0).rgb;
        // Too dark to glow, whatever it is.
        if peak(shown) <= settings.weather.x - 0.1 { continue; }
        // Ground, trees and buildings never glow by themselves: only what is
        // drawn after them can, such as fire, lamps, beams and explosions.
        if all(shown == textureLoad(first, pixel, 0).rgb) { continue; }
        let base = textureLoad(ground, pixel, 0).rgb;
        if all(shown == base) { continue; }
        let c = shown;
        let intensity = smoothstep(settings.weather.x - 0.1, settings.weather.x + 0.1, peak(c));
        let colour = smoothstep(0.16, 0.42, chroma(c));
        let extra = smoothstep(0.7, 0.9, luma(c)) * smoothstep(0.08, 0.32, luma(c) - luma(base));
        // Fire and beams are bright to the eye. Red and blue house colours are
        // as strong in one channel, yet dark, and must not light up a tank.
        let hot = smoothstep(0.28, 0.6, luma(c));
        let energy = intensity * hot * max(colour, extra);
        if energy > 0.0 {
            let light = c * (energy * visibility(p, base));
            sum += light;
            hottest = max(hottest, light);
        }
    }
    return vec4f(mix(sum / 16.0, hottest, 0.35), 1.0);
}

// Gaussian sigma three quarter-resolution pixels at native zoom. Pair
// neighbouring taps using the linear sampler.
fn blur(pos: vec2f, axis: vec2f) -> vec4f {
    let inv = 1.0 / vec2f(textureDimensions(first));
    let uv = pos * inv;
    let step_uv = axis * camera.zoom * inv;
    var c = textureSampleLevel(first, linear_filter, uv, 0.0).rgb * 0.13357;
    for (var i = 0; i < 4; i++) {
        let offset = array<f32, 4>(1.4584, 3.404, 5.352, 7.303);
        let weight = array<f32, 4>(0.2333, 0.1359, 0.0514, 0.0126);
        let d = step_uv * offset[i];
        c += (textureSampleLevel(first, linear_filter, uv - d, 0.0).rgb
            + textureSampleLevel(first, linear_filter, uv + d, 0.0).rgb) * weight[i];
    }
    return vec4f(c, 1.0);
}

@fragment
fn fs_horizontal(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return blur(pos.xy, vec2f(1.0, 0.0));
}

@fragment
fn fs_vertical(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    return blur(pos.xy, vec2f(0.0, 1.0));
}

// A seeded point in each cell. Keep the centre away from its boundaries
// so a soft flake never needs samples from the neighbouring eight cells.
fn flake(p: vec2f, spacing: f32, radius: f32) -> f32 {
    let cell = p / spacing;
    let ij = bitcast<vec2u>(vec2i(floor(cell))) & vec2u(255u);
    var seed = ij.x * 1597334677u + ij.y * 3812015801u;
    seed = (seed ^ (seed >> 16u)) * 2246822519u;
    seed = (seed ^ (seed >> 13u)) * 3266489917u;
    let centre = 0.12 + 0.76 * vec2f(vec2u(seed, seed >> 10u) & vec2u(1023u)) / 1023.0;
    let d = (fract(cell) - centre) * spacing;
    let size = radius * (0.6 + f32(seed >> 20u) / 4096.0);
    let width = max(size, 0.65 / camera.zoom);
    let distance_sq = dot(d, d * settings.flake_shape.xy);
    return exp(-distance_sq / (width * width)) * (size / width);
}

// Lie the pattern down on the isometric ground: half as tall as it is wide.
fn clouds(at: vec2f) -> f32 {
    let world = vec2f(at.x, at.y * 1.7);
    let t = settings.weather.w;
    let scale = settings.shadow.w;
    let broad = fog_noise((world - vec2f(9.0, 2.0) * t) / (700.0 * scale));
    let fine = fog_noise((world - vec2f(4.0, 1.5) * t) / (260.0 * scale) + vec2f(31.0));
    let wisps = fog_noise((world - vec2f(6.0, 2.5) * t) / (95.0 * scale) + vec2f(broad, fine) * 0.7);
    return smoothstep(settings.cloud_absorption.w, 0.76, 0.5 + 0.36 * broad + 0.2 * fine + 0.07 * wisps);
}

fn glare(world: vec2f, across: f32, ground_colour: vec3f) -> vec3f {
    let dx = (across - settings.sun.y) / settings.sun.z;
    if abs(dx) > 4.0 { return vec3f(0.0); }
    let base = balanced(ground_colour, false);
    let snow = smoothstep(0.35, 0.75, luma(base)) * (1.0 - smoothstep(0.12, 0.3, chroma(base)));
    if snow == 0.0 { return vec3f(0.0); }
    // The sun stays at one screen azimuth. Broad patches and short ripples
    // on the reflecting surface move with the map, even at fractional zoom.
    let patches = fog_noise(world / vec2f(64.0, 40.0));
    let ripple = fog_noise(vec2f(dot(world, SHADOW_WAY), world.x * -SHADOW_WAY.y + world.y * SHADOW_WAY.x) / vec2f(13.0, 3.0));
    let reflection = clamp(0.74 + 0.38 * patches + 0.33 * ripple, 0.1, 1.25);
    return settings.sun_colour.rgb * (settings.sun.x * snow * exp(-0.5 * dx * dx) * reflection);
}

// Protect saturated accents such as fire, ore and house colours.
fn cold_grade(c: vec3f) -> vec3f {
    let y = luma(c);
    let colourful = chroma(c) / max(peak(c), 0.05);
    let warm = smoothstep(0.0, 0.25, (c.r - c.b) / max(peak(c), 0.05));
    let accent = smoothstep(0.35, 0.85, colourful) * mix(0.45, settings.dark_tint.w, warm);
    let tint = mix(settings.dark_tint.rgb, settings.lit_tint.rgb, smoothstep(0.02, 0.7, y));
    let muted = mix(vec3f(y), c, settings.grade.z);
    // A power curve around middle grey preserves black and dark sprite detail.
    let contrast = pow(max(y, 0.001) / 0.18, settings.grade.y - 1.0);
    let graded = max(muted, vec3f(0.0)) * tint * contrast;
    return mix(c, graded, settings.grade.x * (1.0 - accent));
}

fn corner_fog(uv: vec2f, p: vec2f) -> f32 {
    let edge = abs(uv * 2.0 - 1.0);
    let envelope = smoothstep(0.62, 1.36, length(edge));
    if envelope == 0.0 { return 0.0; }
    let drift = p - settings.weather.w * vec2f(12.0, 3.5);
    let bank = fog_noise(drift / vec2f(230.0, 165.0));
    let curl = fog_noise(drift / 68.0 + vec2f(bank * 0.8));
    return envelope * smoothstep(-0.65, 0.48, bank + 0.42 * curl) * settings.weather.y;
}

@fragment
fn fs_finish(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(pos.xy);
    let base = textureLoad(ground, pixel, 0).rgb;
    let original = textureLoad(scene, pixel, 0);
    let vis = shroud_visibility(pos.xy);
    if vis == 0.0 { return vec4f(0.0, 0.0, 0.0, original.a); }
    // A visible unit can cross a genuinely black texel of ground art. Keep
    // that pixel untouched in full visibility, never add weather to black.
    if peak(base) == 0.0 {
        if vis == 1.0 { return original; }
        return vec4f(0.0, 0.0, 0.0, original.a);
    }
    let uv = (pos.xy - settings.rect.xy) / settings.rect.zw;
    let packed = u32(round(textureLoad(first, pixel / 2, 0).a * 255.0));
    let lane = u32(pixel.x % 2 + 2 * (pixel.y % 2));
    let kind = (packed >> (lane * 2u)) & 3u;
    let object = kind == 1u;
    // The sprite shadow is taken off: its pixels start again from the bare
    // ground, and one softened shadow of the same shape and angle is laid on.
    let sprite_shadow = kind == 2u;
    let at_half = pos.xy / (2.0 * vec2f(textureDimensions(first)));
    let shade = textureSampleLevel(first, linear_filter, at_half, 0.0);
    // A cliff shades what stands behind it as well, only less.
    let shadow = select(max(shade.r, shade.b), 0.55 * shade.b, object);
    let tint = settings.grade.w;
    let absorption = mix(vec3f(1.0), settings.shadow_absorption.rgb, tint);
    var c = balanced(select(original.rgb, base, sprite_shadow), object) * settings.light.w;
    c *= (1.0 - absorption * (shadow * settings.shadow.y));
    let cover = shade.g;
    if settings.shadow.z > 0.0 {
        let cloud = cover * settings.shadow.z;
        c *= 1.0 - settings.cloud_absorption.rgb * (cloud * select(1.0, 0.45, object));
    }
    if object && settings.sun_colour.w == 0.0 {
        let dark = 1.0 - smoothstep(0.025, 0.16, luma(original.rgb));
        c *= 1.0 + 0.22 * dark;
    }
    c = cold_grade(c);
    let glints = settings.sun_colour.w > 0.0;
    if settings.sun.x > 0.0 && !(object && glints) {
        let direct = (1.0 - shadow) * (1.0 - 0.85 * cover * smoothstep(0.0, 0.3, settings.shadow.z));
        // The streak stands square to the light, like the shadows' own edge.
        let lean = SHADOW_WAY.y / SHADOW_WAY.x * (uv.y - 0.5) * settings.rect.w / settings.rect.z;
        let world = block_world(pos.xy) + camera.camera_pos;
        if glints {
            c += glare(world, uv.x + lean, base) * direct;
        } else {
            // Earth and grass do not glint: the same streak lights up their own
            // colour, leaves black alone and tapers off on pale ground.
            var bend = 0.0;
            if settings.lit_tint.w > 0.0 {
                bend = 0.028 * fog_noise(world / vec2f(340.0, 210.0));
            }
            let dx = (uv.x + lean + bend - settings.sun.y) / settings.sun.z;
            let patches = fog_noise(world / vec2f(150.0, 95.0));
            let gain = settings.sun.x * exp(-0.5 * dx * dx) * direct
                * clamp(0.9 + 0.35 * patches, 0.4, 1.2) * select(1.0, 0.6, object);
            c += c * settings.sun_colour.rgb * (gain * (1.0 - min(peak(c), 1.0)));
        }
    }
    if settings.sun.w > 0.0 {
        let at_quarter = pos.xy / (4.0 * vec2f(textureDimensions(second)));
        c += textureSampleLevel(second, linear_filter, at_quarter, 0.0).rgb * settings.sun.w;
    }
    let air = (pos.xy - settings.rect.xy) / camera.zoom;
    if settings.weather.y > 0.0 {
        var veil = corner_fog(uv, air) * select(1.0, 0.28, object);
        if settings.fog_colour.w > 0.0 {
            veil *= min(1.0, 2.0 * luma(c));
        }
        c = mix(c, settings.fog_colour.rgb, veil);
    }
    if settings.weather.z > 0.0 {
        let far = flake(air - settings.flakes.xy, 53.0, settings.flake_shape.z);
        let near = flake(air - settings.flakes.zw, 113.0, settings.flake_shape.w);
        let flakes = (0.38 * far + 0.51 * near) * settings.weather.z * select(1.0, 0.24, object);
        c = mix(c, settings.flake_colour.rgb, min(flakes, 0.72));
    }
    // Compress overbright glints without a hard white plateau.
    let excess = max(c - 0.82, vec3f(0.0));
    c = min(c, vec3f(0.82)) + excess / (1.0 + excess / 0.18);
    return vec4f(mix(original.rgb, c, vis), original.a);
}
