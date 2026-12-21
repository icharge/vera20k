//! Pure pixel and planning maths for the battlefield AI filter: no GPU, no
//! ONNX Runtime, so every rule here is unit tested on its own.
//!
//! The filter never replaces the battlefield with the network's picture. It
//! stores what the network *changed* (a signed per-channel delta) and the
//! composite pass adds that delta to the live frame. The live frame therefore
//! stays this frame's pixels (no added latency to scrolling, selection boxes or
//! unit motion) and the filter's influence is bounded by `MAX_DELTA` and the
//! player's strength, which is what keeps the retail palette look.

/// Largest change, in encoded sRGB units (0..1), the filter may make to one
/// channel. A light filter: sharpening and denoising stay well inside it, and
/// a model that tries to repaint the scene is clamped instead of recolouring
/// the battlefield.
pub const MAX_DELTA: f32 = 0.25;

/// Encode a signed delta in `[-MAX_DELTA, MAX_DELTA]` as one unorm byte:
/// 128 is exactly no change, 1 and 255 the extremes. Decoded in the shader
/// as `(byte - 128) / 127 * MAX_DELTA` (see `ai_filter.wgsl`).
pub fn encode_delta(delta: f32) -> u8 {
    let unit = (delta / MAX_DELTA).clamp(-1.0, 1.0);
    (128.0 + unit * 127.0).round() as u8
}

/// Inverse of [`encode_delta`], matching the shader.
pub fn decode_delta(byte: u8) -> f32 {
    (f32::from(byte) - 128.0) / 127.0 * MAX_DELTA
}

/// Tightly packed RGBA8 rows to the planar NCHW `[1, 3, h, w]` float tensor
/// most image-to-image ONNX models take (RGB, 0..1, alpha dropped).
pub fn rgba_to_nchw(rgba: &[u8], width: usize, height: usize) -> Vec<f32> {
    let plane = width * height;
    let mut out = vec![0.0f32; plane * 3];
    for (index, pixel) in rgba.chunks_exact(4).take(plane).enumerate() {
        out[index] = f32::from(pixel[0]) / 255.0;
        out[plane + index] = f32::from(pixel[1]) / 255.0;
        out[2 * plane + index] = f32::from(pixel[2]) / 255.0;
    }
    out
}

/// The network's NCHW output (`out_w x out_h`, an integer multiple of the
/// input for super-resolution models) against its input, as the RGBA8 delta
/// texture the composite pass samples at the input's size. A larger output is
/// box-averaged back to the input grid first. `None` when the output shape is
/// not usable (fewer than three channels or not a whole multiple).
pub fn delta_rgba(
    input: &[f32],
    width: usize,
    height: usize,
    output: &[f32],
    out_width: usize,
    out_height: usize,
) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || out_width % width != 0 || out_height % height != 0 {
        return None;
    }
    let (fx, fy) = (out_width / width, out_height / height);
    if fx == 0 || fy == 0 || fx != fy {
        return None;
    }
    let out_plane = out_width * out_height;
    if output.len() < out_plane * 3 || input.len() < width * height * 3 {
        return None;
    }
    let plane = width * height;
    let area = (fx * fy) as f32;
    let mut delta = vec![128u8; plane * 4];
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            for channel in 0..3 {
                let mut sum = 0.0;
                for sy in 0..fy {
                    let row = (y * fy + sy) * out_width + x * fx;
                    for sx in 0..fx {
                        sum += output[channel * out_plane + row + sx];
                    }
                }
                let filtered = if sum.is_finite() {
                    (sum / area).clamp(0.0, 1.0)
                } else {
                    input[channel * plane + index]
                };
                delta[index * 4 + channel] =
                    encode_delta(filtered - input[channel * plane + index]);
            }
            delta[index * 4 + 3] = 255;
        }
    }
    Some(delta)
}

/// Rows of a GPU readback are padded to `COPY_BYTES_PER_ROW_ALIGNMENT`.
pub fn padded_row_bytes(width: u32) -> u32 {
    let tight = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    tight.div_ceil(align) * align
}

/// Strip readback row padding into tightly packed RGBA8.
pub fn unpad_rows(padded: &[u8], width: u32, height: u32) -> Vec<u8> {
    let tight = (width * 4) as usize;
    let stride = padded_row_bytes(width) as usize;
    let mut out = Vec::with_capacity(tight * height as usize);
    for row in 0..height as usize {
        let start = row * stride;
        out.extend_from_slice(&padded[start..start + tight]);
    }
    out
}

/// The inference grid for a battlefield of `tactical` pixels: the largest
/// size, keeping its aspect, whose area fits `pixel_budget`. The battlefield
/// is downsampled on the GPU before readback, so the cost of the network (and
/// of the readback) follows the budget, not the window.
pub fn inference_size(tactical: [u32; 2], pixel_budget: u32) -> [u32; 2] {
    let [w, h] = tactical;
    if w == 0 || h == 0 {
        return [0, 0];
    }
    let area = f64::from(w) * f64::from(h);
    let budget = f64::from(pixel_budget.max(4096));
    if area <= budget {
        return [w, h];
    }
    let scale = (budget / area).sqrt();
    // Even sizes keep 2x models (and their box-average) exact.
    let even = |v: f64| ((v.floor() as u32) & !1).max(2);
    [even(f64::from(w) * scale), even(f64::from(h) * scale)]
}

/// Default frame-time budget for one inference, in milliseconds
/// (`AiFilterTargetMs=`). Above it the pixel budget shrinks (fewer pixels,
/// softer but cheaper); well under it the budget grows back toward the
/// player's ceiling. A slow GPU therefore costs filter resolution, never frame
/// rate: the frame loop never waits on inference.
pub const TARGET_INFERENCE_MS: f32 = 12.0;
pub const MIN_PIXEL_BUDGET: u32 = 160 * 120;

pub fn adapt_pixel_budget(current: u32, ceiling: u32, inference_ms: f32, target_ms: f32) -> u32 {
    let ceiling = ceiling.max(MIN_PIXEL_BUDGET);
    let next = if inference_ms > target_ms * 1.25 {
        (current as f32 * 0.75) as u32
    } else if inference_ms < target_ms * 0.5 {
        (current as f32 * 1.15) as u32
    } else {
        current
    };
    next.clamp(MIN_PIXEL_BUDGET, ceiling)
}

/// Where this frame's pixel sat when the delta was captured, in composition
/// pixels: the camera's scroll since then, at the current pixels-per-world
/// scale. The composite pass samples the delta at `pixel + shift`, so a
/// result that is a few frames old still lands on the terrain it was computed
/// for while the player scrolls.
pub fn scroll_shift(
    camera_now: [f32; 2],
    camera_then: [f32; 2],
    pixels_per_world: f32,
) -> [f32; 2] {
    [
        (camera_now[0] - camera_then[0]) * pixels_per_world,
        (camera_now[1] - camera_then[1]) * pixels_per_world,
    ]
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    #[test]
    fn delta_encoding_round_trips_within_one_step() {
        for step in -100..=100 {
            let delta = step as f32 / 100.0 * MAX_DELTA;
            let back = decode_delta(encode_delta(delta));
            assert!(
                (back - delta).abs() <= MAX_DELTA / 127.0,
                "{delta} -> {back}"
            );
        }
        assert_eq!(decode_delta(encode_delta(0.0)), 0.0);
        // Out-of-range network output is clamped, not wrapped.
        assert_eq!(encode_delta(5.0), 255);
        assert_eq!(encode_delta(-5.0), 1);
    }

    #[test]
    fn identity_network_produces_a_neutral_delta() {
        let rgba = [10u8, 200, 30, 255, 255, 0, 128, 255];
        let input = rgba_to_nchw(&rgba, 2, 1);
        assert_eq!(input.len(), 6);
        assert_eq!(input[0], 10.0 / 255.0);
        assert_eq!(input[2], 200.0 / 255.0);
        let delta = delta_rgba(&input, 2, 1, &input, 2, 1).unwrap();
        for pixel in delta.chunks_exact(4) {
            assert_eq!(&pixel[..3], &[128, 128, 128]);
            assert_eq!(pixel[3], 255);
        }
    }

    #[test]
    fn upscaled_output_is_box_averaged_to_the_input_grid() {
        let input = vec![0.5f32; 3];
        // 2x output of one pixel: mean 0.6 in every channel.
        let output = [0.5, 0.7, 0.6, 0.6].repeat(3);
        let delta = delta_rgba(&input, 1, 1, &output, 2, 2).unwrap();
        let expected = encode_delta(0.1);
        assert_eq!(&delta[..3], &[expected; 3]);
        assert!(delta_rgba(&input, 1, 1, &output, 3, 2).is_none());
    }

    #[test]
    fn inference_size_keeps_aspect_and_budget() {
        assert_eq!(inference_size([640, 400], 1_000_000), [640, 400]);
        let [w, h] = inference_size([1600, 1000], 400_000);
        assert!(w * h <= 400_000);
        assert!((w as f32 / h as f32 - 1.6).abs() < 0.02);
        assert_eq!(w % 2, 0);
        assert_eq!(h % 2, 0);
        assert_eq!(inference_size([0, 10], 1000), [0, 0]);
    }

    #[test]
    fn slow_inference_lowers_the_budget_and_fast_raises_it() {
        let ceiling = 500_000;
        assert!(adapt_pixel_budget(400_000, ceiling, 40.0, TARGET_INFERENCE_MS) < 400_000);
        assert!(adapt_pixel_budget(400_000, ceiling, 2.0, TARGET_INFERENCE_MS) > 400_000);
        assert_eq!(
            adapt_pixel_budget(490_000, ceiling, 1.0, TARGET_INFERENCE_MS),
            ceiling
        );
        assert_eq!(
            adapt_pixel_budget(MIN_PIXEL_BUDGET, ceiling, 500.0, TARGET_INFERENCE_MS),
            MIN_PIXEL_BUDGET
        );
        assert_eq!(
            adapt_pixel_budget(300_000, ceiling, TARGET_INFERENCE_MS, TARGET_INFERENCE_MS),
            300_000
        );
    }

    #[test]
    fn readback_rows_unpad() {
        let stride = padded_row_bytes(3) as usize;
        assert_eq!(stride, 256);
        let mut padded = vec![0u8; stride * 2];
        padded[..12].copy_from_slice(&[1; 12]);
        padded[stride..stride + 12].copy_from_slice(&[2; 12]);
        let tight = unpad_rows(&padded, 3, 2);
        assert_eq!(tight.len(), 24);
        assert!(tight[..12].iter().all(|&b| b == 1));
        assert!(tight[12..].iter().all(|&b| b == 2));
    }

    #[test]
    fn scrolling_right_samples_further_right_in_the_old_delta() {
        // Camera moved 10 world px right at 2 composition px per world px:
        // the terrain under a pixel now was 20 px to its right then.
        assert_eq!(scroll_shift([110.0, 50.0], [100.0, 50.0], 2.0), [20.0, 0.0]);
    }
}
