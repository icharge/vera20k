"""Write the AI battlefield filter's pipeline test models (ONNX), dependency free.

These are not trained models. They are small hand-set convolution graphs that
follow the filter's model contract (`docs/en/ai-battlefield-filter.md`), so the
engine's readback, inference, mixing and write-back can be checked on any
machine without downloading weights:

* `vera_test_remaster_x1.onnx` - a gentle unsharp mask, a little saturation
  and contrast, clipped to 0..1. Same size in and out.
* `vera_test_upscale_x2.onnx` - bilinear 2x enlargement followed by the same
  sharpening, to exercise the engine's scaled-model path (the battlefield is
  averaged down 2x, the model brings it back).

Usage:  python -m tools.ai_filter.make_test_models <output folder>

ONNX files are protobuf messages; this writes the few fields a model needs by
hand (field numbers from onnx/onnx.proto) instead of depending on the `onnx`
package.
"""

from __future__ import annotations

import struct
import sys
from pathlib import Path

# --- protobuf wire encoding -------------------------------------------------


def _varint(value: int) -> bytes:
    if value < 0:
        value += 1 << 64
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def _key(field: int, wire: int) -> bytes:
    return _varint((field << 3) | wire)


def f_int(field: int, value: int) -> bytes:
    return _key(field, 0) + _varint(value)


def f_bytes(field: int, value: bytes | str) -> bytes:
    if isinstance(value, str):
        value = value.encode()
    return _key(field, 2) + _varint(len(value)) + value


def f_float(field: int, value: float) -> bytes:
    return _key(field, 5) + struct.pack("<f", value)


def f_packed_ints(field: int, values: list[int]) -> bytes:
    return f_bytes(field, b"".join(_varint(v) for v in values))


# --- ONNX messages ------------------------------------------------------------

FLOAT = 1  # TensorProto.DataType.FLOAT
ATTR_FLOAT, ATTR_INT, ATTR_STRING, ATTR_INTS = 1, 2, 3, 7


def tensor(name: str, dims: list[int], values: list[float]) -> bytes:
    raw = struct.pack(f"<{len(values)}f", *values)
    return f_packed_ints(1, dims) + f_int(2, FLOAT) + f_bytes(8, name) + f_bytes(9, raw)


def attr_ints(name: str, values: list[int]) -> bytes:
    return f_bytes(1, name) + f_packed_ints(8, values) + f_int(20, ATTR_INTS)


def attr_int(name: str, value: int) -> bytes:
    return f_bytes(1, name) + f_int(3, value) + f_int(20, ATTR_INT)


def attr_string(name: str, value: str) -> bytes:
    return f_bytes(1, name) + f_bytes(4, value) + f_int(20, ATTR_STRING)


def node(op: str, inputs: list[str], outputs: list[str], attrs: list[bytes] = ()) -> bytes:
    body = b"".join(f_bytes(1, i) for i in inputs)
    body += b"".join(f_bytes(2, o) for o in outputs)
    body += f_bytes(3, f"{op}_{outputs[0]}") + f_bytes(4, op)
    body += b"".join(f_bytes(5, a) for a in attrs)
    return body


def value_info(name: str, dims: list[int | str]) -> bytes:
    shape = b""
    for d in dims:
        dim = f_int(1, d) if isinstance(d, int) else f_bytes(2, d)
        shape += f_bytes(1, dim)
    tensor_type = f_int(1, FLOAT) + f_bytes(2, shape)
    return f_bytes(1, name) + f_bytes(2, f_bytes(1, tensor_type))


def model(name: str, nodes: list[bytes], inits: list[bytes], inp: bytes, out: bytes) -> bytes:
    graph = b"".join(f_bytes(1, n) for n in nodes) + f_bytes(2, name)
    graph += b"".join(f_bytes(5, t) for t in inits)
    graph += f_bytes(11, inp) + f_bytes(12, out)
    opset = f_bytes(1, "") + f_int(2, 17)
    return (
        f_int(1, 8)  # ir_version 8 (ONNX 1.10+)
        + f_bytes(2, "vera20k tools.ai_filter.make_test_models")
        + f_bytes(7, graph)
        + f_bytes(8, opset)
    )


# --- the filters --------------------------------------------------------------

SHARPEN = 0.35  # unsharp mask amount
SATURATION = 1.12
CONTRAST = 1.06
LUMA = (0.299, 0.587, 0.114)


def sharpen_weights() -> list[float]:
    """Depthwise 3x3 kernel, per channel: (1 + a) * delta - a * gaussian."""
    gauss = [1, 2, 1, 2, 4, 2, 1, 2, 1]
    kernel = [-SHARPEN * g / 16 for g in gauss]
    kernel[4] += 1 + SHARPEN
    return kernel * 3


def grade_weights() -> tuple[list[float], list[float]]:
    """1x1 conv: saturation about luma, then contrast about mid grey."""
    weights = []
    for out_c in range(3):
        for in_c in range(3):
            sat = SATURATION * (1.0 if in_c == out_c else 0.0) + (1 - SATURATION) * LUMA[in_c]
            weights.append(CONTRAST * sat)
    bias = [(1 - CONTRAST) * 0.5] * 3
    return weights, bias


def look_nodes(source: str) -> tuple[list[bytes], list[bytes]]:
    grade, bias = grade_weights()
    nodes = [
        node(
            "Conv",
            [source, "sharpen_w"],
            ["sharpened"],
            [attr_ints("kernel_shape", [3, 3]), attr_ints("pads", [1, 1, 1, 1]), attr_int("group", 3)],
        ),
        node("Conv", ["sharpened", "grade_w", "grade_b"], ["graded"], [attr_ints("kernel_shape", [1, 1])]),
        node("Clip", ["graded", "zero", "one"], ["output"]),
    ]
    inits = [
        tensor("sharpen_w", [3, 1, 3, 3], sharpen_weights()),
        tensor("grade_w", [3, 3, 1, 1], grade),
        tensor("grade_b", [3], bias),
        tensor("zero", [], [0.0]),
        tensor("one", [], [1.0]),
    ]
    return nodes, inits


def remaster_x1() -> bytes:
    nodes, inits = look_nodes("input")
    return model(
        "vera_test_remaster_x1",
        nodes,
        inits,
        value_info("input", [1, 3, "height", "width"]),
        value_info("output", [1, 3, "height", "width"]),
    )


def upscale_x2() -> bytes:
    look, inits = look_nodes("enlarged")
    nodes = [
        node(
            "Resize",
            ["input", "", "scales"],
            ["enlarged"],
            [attr_string("mode", "linear"), attr_string("coordinate_transformation_mode", "half_pixel")],
        )
    ] + look
    inits = [tensor("scales", [4], [1.0, 1.0, 2.0, 2.0])] + inits
    return model(
        "vera_test_upscale_x2",
        nodes,
        inits,
        value_info("input", [1, 3, "height", "width"]),
        value_info("output", [1, 3, "height2", "width2"]),
    )


def main(argv: list[str]) -> int:
    if len(argv) != 2:
        print(__doc__.split("Usage:")[1].split("\n")[0].strip(), file=sys.stderr)
        return 2
    folder = Path(argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    for name, data in [
        ("vera_test_remaster_x1.onnx", remaster_x1()),
        ("vera_test_upscale_x2.onnx", upscale_x2()),
    ]:
        (folder / name).write_bytes(data)
        print(f"wrote {folder / name} ({len(data)} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
