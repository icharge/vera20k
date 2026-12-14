# AI battlefield filter (experimental)

A VERA-only prototype: an ONNX image model run over the battlefield on every
drawn frame. gamemd has nothing like it. It is off by default and is only in
builds made with the `ai-filter` feature; off, or in any other build, the game
draws the original picture.

Only the battlefield goes through the model. The sidebar, the command bar,
messages, tooltips, menus and the cursor are drawn after it
(`dispatch_draw_passes`), so they stay sharp and never wait on the model. It
is presentation only: nothing reaches the simulation, a save, a replay or the
network, so players in one match can use different settings.

## Build and switch it on

```
python -m tools.cargo_run -- build --profile fast --features ai-filter --bin vera20k
```

The build carries no ONNX Runtime. Give it one at run time, along with a
model, in `VERA.INI`:

```
[VERA]
AiFilter=yes
AiFilterModel=C:\path\to\model.onnx
; Optional: the ONNX Runtime library. Empty searches the system's library
; path for onnxruntime.dll / libonnxruntime.so / libonnxruntime.dylib.
AiFilterRuntime=C:\path\to\onnxruntime.dll
; Optional: percent of the model's picture mixed over the original (100).
AiFilterStrength=100
; Optional: filter only the right half of the battlefield, to compare.
AiFilterSplit=no
```

The keys are read when the game starts. The game never writes them: a profile
that does not name them stays as it was.

On Windows the DirectML build of ONNX Runtime (the `onnxruntime-directml`
Python wheel's `onnxruntime.dll`, or the `Microsoft.ML.OnnxRuntime.DirectML`
NuGet package) runs on any DirectX 12 GPU and needs nothing else. The CUDA
build is faster on NVIDIA cards but needs the matching CUDA and cuDNN
libraries on the library path (ONNX Runtime 1.32's CUDA build ran with CUDA 13
and cuDNN 9). The filter tries CUDA, then DirectML, then the CPU, each on its
own, and the log names the one that runs the model and why the others were
skipped.

## The model contract

* One input and one output, both `float32`, shaped `[1, 3, H, W]`: RGB planes,
  values `0..1`, with `H` and `W` dynamic.
* The output is the input's size or a whole multiple of it (2x, 4x or 8x).
  For a multiple, the battlefield is averaged down by it first, so the
  model's picture lands at the battlefield's own pixels. This is how an
  upscaling model can be used as a cheaper "re-detail" filter.
* The model sees the frame's bytes as an image file would hold them (sRGB).

`python -m tools.ai_filter.make_test_models <folder>` writes two small,
untrained test models that follow the contract: a gentle sharpen and grade at
1x, and the same after a 2x enlargement. They exist to check the pipeline,
not as a look.

## How it runs, and what it costs

The prototype is synchronous. After the battlefield is drawn, the frame's
commands so far are submitted, the battlefield's rectangle is read back, the
model runs, and the result is queued as a texture write ahead of the
remaining commands. The filtered battlefield is therefore always the current
one, in step with the UI over it: no latency and no smearing while scrolling.
The cost is a GPU round trip each drawn frame, plus the model.

Every few seconds the log gives the average readback, model and total time
per frame. As a guide, a full-resolution pass must stay well under 16 ms for
60 frames a second, which on a mid-range RTX card means a small network (a
few layers of 16 to 32 channels); a heavier model fits with the 2x or 4x
path.

Measured with the two test models on one NVIDIA desktop, a fast-profile build
and an 856x736 battlefield, per frame:

| Runtime | Model | Readback | Model run | Total |
|---|---|---|---|---|
| CUDA (1.32) | 1x sharpen | 0.8-1.4 ms | 1.6-3.0 ms | 6.7-9.0 ms |
| CUDA (1.32) | 2x upscale | 1.0-1.4 ms | 1.3-2.0 ms | 5.4-6.5 ms |
| DirectML (1.24) | 1x sharpen | 3.5 ms | 11-12 ms | 20-21 ms |
| DirectML (1.24) | 2x upscale | 1.2-2.4 ms | 3.9-6.6 ms | 8.4-12.7 ms |

Most of the DirectML model time is moving the picture to the GPU and back, not
the network, and the few milliseconds between the parts and the total are the
CPU's pixel conversion and mixing: both go away with the GPU-resident path
below.

While the chrono screen holds the battlefield, the filter rests: the held
picture was already filtered. On a frame where it captures the live
battlefield (the warp's destination, or after a resize), the filter runs
first.

## Limits of the prototype

* `float32` models with dynamic sizes only; `float16` and fixed-size models
  are refused with a log line.
* The runtime is loaded once per run; changing `AiFilterRuntime` needs a
  restart.
* A failure (a missing file, a model that does not fit the contract, a run
  error) logs one line and turns the filter off until the setting changes.
* Desktop builds only; the browser build ignores the feature.
* The filter's mid-frame submit and wait are not counted as a submission in
  the performance overlay: they show up in its draw time. Use the filter's
  own log line to judge its cost.
* Each filtered frame allocates its pixel and tensor buffers afresh; reusing
  them would trim a little of the CPU time.
* The next steps, if the look is worth it: keep the frame on the GPU (CUDA
  or DirectML interop, or the model run as wgpu compute) instead of the CPU
  round trip, and a hotkey to flip it in a match.
