//! The built-in model: a tiny fixed-weight ONNX graph, encoded here as
//! protobuf bytes so the filter runs with nothing on disk but ONNX Runtime.
//!
//! It is a reflect-padded depthwise 3x3 Gaussian convolution followed by an
//! unsharp mask
//! (`x + AMOUNT * (x - blur(x))`, clipped to 0..1): a light detail lift that
//! keeps every palette colour where it was on flat areas. It is the baseline
//! that proves the pipeline end to end; a learned image-to-image model with
//! the same `[1, 3, H, W]` float RGB contract can replace it through
//! `[VERA] AiFilterModel=`.
//!
//! Encoding follows `onnx.proto` (IR version 8, default-domain opset 13).
//! Only the handful of fields the graph needs are written.

/// Unsharp-mask amount baked into the graph. The player's strength scales the
/// result again in the composite pass.
pub const AMOUNT: f32 = 0.6;

const IR_VERSION: u64 = 8;
const OPSET: u64 = 13;
const FLOAT: u64 = 1; // TensorProto.DataType.FLOAT
const INT64: u64 = 7; // TensorProto.DataType.INT64
const ATTR_STRING: u64 = 3; // AttributeProto.AttributeType.STRING
const ATTR_INT: u64 = 2; // AttributeProto.AttributeType.INT
const ATTR_INTS: u64 = 7; // AttributeProto.AttributeType.INTS

fn varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn key(out: &mut Vec<u8>, field: u64, wire: u64) {
    varint(out, field << 3 | wire);
}

fn field_varint(out: &mut Vec<u8>, field: u64, value: u64) {
    key(out, field, 0);
    varint(out, value);
}

fn field_bytes(out: &mut Vec<u8>, field: u64, bytes: &[u8]) {
    key(out, field, 2);
    varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn field_str(out: &mut Vec<u8>, field: u64, text: &str) {
    field_bytes(out, field, text.as_bytes());
}

fn attr_int(name: &str, value: i64) -> Vec<u8> {
    let mut a = Vec::new();
    field_str(&mut a, 1, name);
    field_varint(&mut a, 3, value as u64);
    field_varint(&mut a, 20, ATTR_INT);
    a
}

fn attr_ints(name: &str, values: &[i64]) -> Vec<u8> {
    let mut a = Vec::new();
    field_str(&mut a, 1, name);
    for &v in values {
        field_varint(&mut a, 8, v as u64);
    }
    field_varint(&mut a, 20, ATTR_INTS);
    a
}

fn attr_string(name: &str, value: &str) -> Vec<u8> {
    let mut a = Vec::new();
    field_str(&mut a, 1, name);
    field_str(&mut a, 4, value);
    field_varint(&mut a, 20, ATTR_STRING);
    a
}

fn node(op: &str, inputs: &[&str], output: &str, attributes: &[Vec<u8>]) -> Vec<u8> {
    let mut n = Vec::new();
    for input in inputs {
        field_str(&mut n, 1, input);
    }
    field_str(&mut n, 2, output);
    field_str(&mut n, 3, output);
    field_str(&mut n, 4, op);
    for attribute in attributes {
        field_bytes(&mut n, 5, attribute);
    }
    n
}

fn float_tensor(name: &str, dims: &[i64], values: &[f32]) -> Vec<u8> {
    let mut t = Vec::new();
    for &d in dims {
        field_varint(&mut t, 1, d as u64);
    }
    field_varint(&mut t, 2, FLOAT);
    field_str(&mut t, 8, name);
    let raw: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    field_bytes(&mut t, 9, &raw);
    t
}

fn int64_tensor(name: &str, values: &[i64]) -> Vec<u8> {
    let mut t = Vec::new();
    field_varint(&mut t, 1, values.len() as u64);
    field_varint(&mut t, 2, INT64);
    field_str(&mut t, 8, name);
    let raw: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    field_bytes(&mut t, 9, &raw);
    t
}

/// `[1, 3, height, width]` float, the two spatial axes symbolic.
fn image_value_info(name: &str) -> Vec<u8> {
    let mut shape = Vec::new();
    for dim in [Ok(1), Ok(3), Err("height"), Err("width")] {
        let mut d = Vec::new();
        match dim {
            Ok(value) => field_varint(&mut d, 1, value),
            Err(param) => field_str(&mut d, 2, param),
        }
        field_bytes(&mut shape, 1, &d);
    }
    let mut tensor = Vec::new();
    field_varint(&mut tensor, 1, FLOAT);
    field_bytes(&mut tensor, 2, &shape);
    let mut ty = Vec::new();
    field_bytes(&mut ty, 1, &tensor);
    let mut info = Vec::new();
    field_str(&mut info, 1, name);
    field_bytes(&mut info, 2, &ty);
    info
}

/// The built-in model's serialized `ModelProto`.
pub fn model_bytes() -> Vec<u8> {
    let gaussian: [f32; 9] = [1.0, 2.0, 1.0, 2.0, 4.0, 2.0, 1.0, 2.0, 1.0].map(|w| w / 16.0);
    let blur_weights: Vec<f32> = gaussian.repeat(3);

    let mut graph = Vec::new();
    for n in [
        // Mirror one pixel around the battlefield so its edge is not
        // treated as a step to black (which would outline the viewport).
        node(
            "Pad",
            &["input", "pads"],
            "padded",
            &[attr_string("mode", "reflect")],
        ),
        node(
            "Conv",
            &["padded", "blur_w"],
            "blur",
            &[attr_int("group", 3), attr_ints("kernel_shape", &[3, 3])],
        ),
        node("Sub", &["input", "blur"], "detail", &[]),
        node("Mul", &["detail", "amount"], "boost", &[]),
        node("Add", &["input", "boost"], "sharpened", &[]),
        node("Clip", &["sharpened", "lo", "hi"], "output", &[]),
    ] {
        field_bytes(&mut graph, 1, &n);
    }
    field_str(&mut graph, 2, "vera20k_light_detail");
    for t in [
        int64_tensor("pads", &[0, 0, 1, 1, 0, 0, 1, 1]),
        float_tensor("blur_w", &[3, 1, 3, 3], &blur_weights),
        float_tensor("amount", &[], &[AMOUNT]),
        float_tensor("lo", &[], &[0.0]),
        float_tensor("hi", &[], &[1.0]),
    ] {
        field_bytes(&mut graph, 5, &t);
    }
    field_bytes(&mut graph, 11, &image_value_info("input"));
    field_bytes(&mut graph, 12, &image_value_info("output"));

    let mut opset = Vec::new();
    field_str(&mut opset, 1, "");
    field_varint(&mut opset, 2, OPSET);

    let mut model = Vec::new();
    field_varint(&mut model, 1, IR_VERSION);
    field_str(&mut model, 2, "vera20k");
    field_bytes(&mut model, 7, &graph);
    field_bytes(&mut model, 8, &opset);
    model
}

/// ONNX `Pad` reflect mode for one pixel: -1 mirrors to 1, `len` to `len - 2`.
fn reflect(index: isize, len: usize) -> usize {
    let last = len as isize - 1;
    let mirrored = if index < 0 {
        -index
    } else if index > last {
        2 * last - index
    } else {
        index
    };
    mirrored.clamp(0, last.max(0)) as usize
}

/// What the built-in graph computes, on the CPU: the reference its tests and
/// the ONNX Runtime smoke test compare against.
pub fn reference(input: &[f32], width: usize, height: usize) -> Vec<f32> {
    let plane = width * height;
    let weights = [[1.0, 2.0, 1.0], [2.0, 4.0, 2.0], [1.0, 2.0, 1.0]];
    let mut out = vec![0.0; input.len()];
    for c in 0..3 {
        for y in 0..height {
            for x in 0..width {
                let mut blur = 0.0;
                for (ky, row) in weights.iter().enumerate() {
                    for (kx, w) in row.iter().enumerate() {
                        let sx = reflect(x as isize + kx as isize - 1, width);
                        let sy = reflect(y as isize + ky as isize - 1, height);
                        blur += w / 16.0 * input[c * plane + sy * width + sx];
                    }
                }
                let v = input[c * plane + y * width + x];
                out[c * plane + y * width + x] = (v + AMOUNT * (v - blur)).clamp(0.0, 1.0);
            }
        }
    }
    out
}

#[cfg(all(test, tests_render_a_r))]
mod tests {
    use super::*;

    /// Minimal protobuf walk: (field, wire, payload) of one message level.
    fn fields(mut bytes: &[u8]) -> Vec<(u64, u64, Vec<u8>)> {
        fn read_varint(bytes: &mut &[u8]) -> u64 {
            let mut value = 0;
            let mut shift = 0;
            loop {
                let b = bytes[0];
                *bytes = &bytes[1..];
                value |= u64::from(b & 0x7f) << shift;
                if b & 0x80 == 0 {
                    return value;
                }
                shift += 7;
            }
        }
        let mut out = Vec::new();
        while !bytes.is_empty() {
            let k = read_varint(&mut bytes);
            let (field, wire) = (k >> 3, k & 7);
            let payload = match wire {
                0 => read_varint(&mut bytes).to_le_bytes().to_vec(),
                2 => {
                    let len = read_varint(&mut bytes) as usize;
                    let p = bytes[..len].to_vec();
                    bytes = &bytes[len..];
                    p
                }
                other => panic!("unexpected wire type {other}"),
            };
            out.push((field, wire, payload));
        }
        out
    }

    #[test]
    fn varints_encode_like_protobuf() {
        let mut out = Vec::new();
        varint(&mut out, 300);
        assert_eq!(out, [0xac, 0x02]);
        out.clear();
        // A negative int64 is ten bytes, two's complement.
        varint(&mut out, (-1i64) as u64);
        assert_eq!(out.len(), 10);
    }

    #[test]
    fn model_is_a_well_formed_graph() {
        let model = model_bytes();
        let top = fields(&model);
        let ids: Vec<u64> = top.iter().map(|f| f.0).collect();
        assert_eq!(ids, [1, 2, 7, 8]);
        let graph = fields(&top[2].2);
        let ops: Vec<String> = graph
            .iter()
            .filter(|f| f.0 == 1)
            .map(|f| {
                let node = fields(&f.2);
                String::from_utf8(node.iter().find(|n| n.0 == 4).unwrap().2.clone()).unwrap()
            })
            .collect();
        assert_eq!(ops, ["Pad", "Conv", "Sub", "Mul", "Add", "Clip"]);
        assert_eq!(graph.iter().filter(|f| f.0 == 5).count(), 5);
        assert_eq!(graph.iter().filter(|f| f.0 == 11).count(), 1);
        assert_eq!(graph.iter().filter(|f| f.0 == 12).count(), 1);
        // Blur weights: 27 floats, each Gaussian kernel summing to one.
        let blur = fields(&graph.iter().filter(|f| f.0 == 5).nth(1).unwrap().2);
        let raw = &blur.iter().find(|f| f.0 == 9).unwrap().2;
        assert_eq!(raw.len(), 27 * 4);
        let sum: f32 = raw[..36]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .sum();
        assert!((sum - 1.0).abs() < 1e-6);
    }

    #[test]
    fn reference_leaves_flat_colour_untouched() {
        // A flat palette area keeps its exact colour everywhere, the
        // battlefield's edge included: the filter only acts on edges.
        let (w, h) = (5, 5);
        let input = vec![0.4f32; w * h * 3];
        let out = reference(&input, w, h);
        assert!(out.iter().all(|v| (v - 0.4).abs() < 1e-6));
        // An edge gains contrast.
        let mut edge = vec![0.2f32; w * h * 3];
        for c in 0..3 {
            for y in 0..h {
                for x in 3..w {
                    edge[c * w * h + y * w + x] = 0.8;
                }
            }
        }
        let out = reference(&edge, w, h);
        assert!(out[2 * w + 2] < 0.2);
        assert!(out[2 * w + 3] > 0.8);
    }
}
