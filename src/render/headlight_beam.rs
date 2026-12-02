//! VERA's headlight beams (`app::presentation::dynamic_lights`): sixteen cone
//! masks, one per facing, appended to the combat-light mask array after the
//! native surfaces 0..73. Not gamemd; native records never index them.
//!
//! A mask is 256x128 screen pixels with the light's coordinate at its centre
//! (`combat_light.wgsl`'s `surface_origin`). Each cone starts there and
//! reaches forward along the facing on the ground: the isometric view draws a
//! world step (x, y) at screen (x - y, (x + y) / 2), so the cone is shaped in
//! ground space and then projected, as a real beam on the ground would be.

/// The first mask layer of the beams.
pub(crate) const FIRST_LAYER: u32 = 74;
/// Beams, one per sixteenth of a turn.
pub(crate) const COUNT: u32 = 16;

const WIDTH: usize = 256;
const HEIGHT: usize = 128;
/// Beam length on the ground, in screen-x pixels: a beam pointing straight
/// down the screen still fits in the mask's 64 lower rows.
const LENGTH: f64 = 88.0;
/// Peak mask value; the additive shader adds `mask * colour / 128`.
const PEAK: f64 = 100.0;
/// Inner and outer half-angles of the cone, in degrees.
const INNER: f64 = 18.0;
const OUTER: f64 = 44.0;

/// The mask layer of the beam nearest `dir`, a 16-bit DirStruct (0 north,
/// a quarter turn east).
pub(crate) fn layer_for(dir: u16) -> i32 {
    let sixteenth = (u32::from(dir) + 2048) / 4096 % COUNT;
    (FIRST_LAYER + sixteenth) as i32
}

/// All sixteen beams, layer after layer.
pub(crate) fn build_masks() -> Vec<u8> {
    let mut masks = vec![0; WIDTH * HEIGHT * COUNT as usize];
    for (beam, mask) in masks.chunks_exact_mut(WIDTH * HEIGHT).enumerate() {
        let angle = beam as f64 / f64::from(COUNT) * std::f64::consts::TAU;
        // DirStruct 0 faces north (-y), a quarter turn east (+x).
        let dir = [angle.sin(), -angle.cos()];
        let (cos_inner, cos_outer) = (INNER.to_radians().cos(), OUTER.to_radians().cos());
        for (index, value) in mask.iter_mut().enumerate() {
            let sx = (index % WIDTH) as f64 + 0.5 - (WIDTH / 2) as f64;
            let sy = (index / WIDTH) as f64 + 0.5 - (HEIGHT / 2) as f64;
            // Screen back to ground: sx = x - y, 2 sy = x + y.
            let ground = [(sx + 2.0 * sy) / 2.0, (2.0 * sy - sx) / 2.0];
            let distance = ground[0].hypot(ground[1]);
            if distance < 1.0 || distance > LENGTH {
                continue;
            }
            let along = (ground[0] * dir[0] + ground[1] * dir[1]) / distance;
            let edge = smoothstep(cos_outer, cos_inner, along);
            let reach = smoothstep(LENGTH, LENGTH * 0.35, distance);
            let start = smoothstep(0.0, 14.0, distance);
            *value = (PEAK * edge * reach * start).round().clamp(0.0, 255.0) as u8;
        }
    }
    masks
}

fn smoothstep(low: f64, high: f64, x: f64) -> f64 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    #[test]
    fn a_beam_lights_ahead_and_not_behind() {
        let masks = build_masks();
        // East-facing beam (a quarter turn): ground +x is screen right and down.
        let east = &masks[4 * WIDTH * HEIGHT..5 * WIDTH * HEIGHT];
        let at = |sx: i32, sy: i32| east[(64 + sy) as usize * WIDTH + (128 + sx) as usize];
        assert!(at(30, 15) > 40);
        assert_eq!(at(-30, -15), 0);
        assert_eq!(layer_for(0x4000), (FIRST_LAYER + 4) as i32);
        assert_eq!(layer_for(0xFFFF), FIRST_LAYER as i32);
    }
}
