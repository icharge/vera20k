//! VERA's soft sun shadows (`app::presentation::dynamic_lights`): sixteen
//! shadow masks, one per sun direction, after the headlight beams in the
//! combat-light mask array. Not gamemd; native records never index them.
//!
//! Each mask is a soft capsule on the ground: it starts at the light record's
//! coordinate (an object's foot) and stretches away from the sun, then is
//! projected to the screen like the beams ([`crate::render::headlight_beam`]).
//! The shader darkens by the mask times the record's strength
//! (`combat_light.wgsl`, flag 32).

/// The first mask layer of the shadows.
pub(crate) const FIRST_LAYER: u32 =
    crate::render::headlight_beam::FIRST_LAYER + crate::render::headlight_beam::COUNT;
/// Shadows, one per sixteenth of a turn.
pub(crate) const COUNT: u32 = 16;

const WIDTH: usize = 256;
const HEIGHT: usize = 128;
/// Shadow length on the ground, in screen-x pixels.
const LENGTH: f64 = 46.0;
/// Half the shadow's width, in screen-x pixels.
const RADIUS: f64 = 13.0;

/// The mask layer of the shadow that falls towards `dir`, a 16-bit DirStruct
/// (0 north, a quarter turn east).
pub(crate) fn layer_for(dir: u16) -> i32 {
    let sixteenth = (u32::from(dir) + 2048) / 4096 % COUNT;
    (FIRST_LAYER + sixteenth) as i32
}

/// The ground distance, in leptons, one shadow mask covers along its
/// direction: chained records step by this much.
pub(crate) const STEP_LEPTONS: i32 = (LENGTH * 0.7 * 256.0 / 30.0) as i32;

/// All sixteen shadows, layer after layer.
pub(crate) fn build_masks() -> Vec<u8> {
    let mut masks = vec![0; WIDTH * HEIGHT * COUNT as usize];
    for (shadow, mask) in masks.chunks_exact_mut(WIDTH * HEIGHT).enumerate() {
        let angle = shadow as f64 / f64::from(COUNT) * std::f64::consts::TAU;
        let dir = [angle.sin(), -angle.cos()];
        for (index, value) in mask.iter_mut().enumerate() {
            let sx = (index % WIDTH) as f64 + 0.5 - (WIDTH / 2) as f64;
            let sy = (index / WIDTH) as f64 + 0.5 - (HEIGHT / 2) as f64;
            // Screen back to ground: sx = x - y, 2 sy = x + y.
            let ground = [(sx + 2.0 * sy) / 2.0, (2.0 * sy - sx) / 2.0];
            // Distance to the segment from the foot to LENGTH along `dir`.
            let along = (ground[0] * dir[0] + ground[1] * dir[1]).clamp(0.0, LENGTH);
            let off = [ground[0] - dir[0] * along, ground[1] - dir[1] * along];
            let distance = off[0].hypot(off[1]);
            let body = smoothstep(RADIUS, RADIUS * 0.25, distance);
            let fade = smoothstep(LENGTH, LENGTH * 0.2, along);
            *value = (255.0 * body * fade).round().clamp(0.0, 255.0) as u8;
        }
    }
    masks
}

fn smoothstep(low: f64, high: f64, x: f64) -> f64 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(all(test, tests_render_s_z))]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_falls_away_from_its_foot() {
        let masks = build_masks();
        // A shadow falling east (a quarter turn): ground +x is screen right and down.
        let east = &masks[4 * WIDTH * HEIGHT..5 * WIDTH * HEIGHT];
        let at = |sx: i32, sy: i32| east[(64 + sy) as usize * WIDTH + (128 + sx) as usize];
        assert!(at(16, 8) > 150);
        assert_eq!(at(-40, -20), 0);
        assert_eq!(layer_for(0x4000), (FIRST_LAYER + 4) as i32);
    }
}
