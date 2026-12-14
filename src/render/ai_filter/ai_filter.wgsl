// Copyright (c) 2026 Halvor Nikolai Rusten and VERA20K contributors.
// SPDX-License-Identifier: GPL-3.0-only
// Additional GPLv3 Section 7 terms apply where applicable; see LEGAL.md.

// Battlefield AI filter, VERA-only: no gamemd counterpart.
//
// `MAX_DELTA` is prepended by ai_filter/mod.rs from `pixels::MAX_DELTA`.
// Both passes read and write the composition through its unorm (encoded)
// view, so every value here is an encoded sRGB byte / 255: the space the
// network saw, and the space its delta is added back in.

struct Params {
    // Battlefield rect in the composition's pixels: x, y, w, h.
    tactical: vec4f,
    // Capture: the inference grid's size. Composite: the scroll shift, in
    // composition pixels, since the delta's frame was captured.
    extra: vec2f,
    // Composite: the player's strength, 0..1.
    strength: f32,
    _pad: f32,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var bilinear: sampler;
@group(0) @binding(2) var<uniform> params: Params;

struct Varyings {
    @builtin(position) position: vec4f,
    // Composite: +1 adds the positive half of the delta, -1 the negative
    // half (the pipeline's blend subtracts it).
    @location(0) @interpolate(flat) sign: f32,
};

// One oversized triangle covers the whole attachment.
@vertex
fn vs_main(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> Varyings {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    var out: Varyings;
    out.position = vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
    out.sign = select(1.0, -1.0, instance == 1u);
    return out;
}

// Capture: the battlefield, box-filtered down to the inference grid. Four
// bilinear taps at the quarter points average a 4x4 source footprint at 2x
// reduction, enough to keep sprite edges from aliasing into the network.
@fragment
fn fs_capture(in: Varyings) -> @location(0) vec4f {
    let grid = params.extra;
    let size = vec2f(textureDimensions(source));
    let step = params.tactical.zw / grid;
    let centre = params.tactical.xy + in.position.xy * step;
    let quarter = step * 0.25;
    var sum = vec3f(0.0);
    for (var i = 0u; i < 4u; i++) {
        let offset = vec2f(select(-1.0, 1.0, (i & 1u) == 1u), select(-1.0, 1.0, i >= 2u)) * quarter;
        sum += textureSampleLevel(source, bilinear, (centre + offset) / size, 0.0).rgb;
    }
    return vec4f(sum * 0.25, 1.0);
}

// Composite: the latest delta, moved with the camera, added to the live
// battlefield. Outside the delta's coverage (the edge the camera just
// scrolled in) nothing is added.
@fragment
fn fs_composite(in: Varyings) -> @location(0) vec4f {
    let local = in.position.xy - params.tactical.xy + params.extra;
    let uv = local / params.tactical.zw;
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) {
        return vec4f(0.0);
    }
    let encoded = textureSampleLevel(source, bilinear, uv, 0.0).rgb;
    let delta = (encoded * 255.0 - 128.0) / 127.0 * MAX_DELTA * params.strength;
    return vec4f(max(delta * in.sign, vec3f(0.0)), 0.0);
}
