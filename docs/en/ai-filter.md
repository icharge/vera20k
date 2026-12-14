# Battlefield AI filter (experimental)

An optional ONNX Runtime image filter over the **battlefield only**. The
sidebar, messages, tooltips and the cursor are drawn after it, so they stay
sharp and are never delayed by it. What is drawn inside the battlefield pass
(selection boxes, health bars and pips, building text, the outcome banner)
is filtered with it. It is a VERA-only presentation extension:
nothing reaches the simulation, the network, saves or replays, so players in
one match may have it on or off without a desync.

It is **off by default** and absent from default and shipping builds.

## Build and turn on

```powershell
python -m tools.cargo_run -- build --profile fast --features ai-filter
```

ONNX Runtime is not downloaded or linked by the build. The game opens it at
run time (`ort`'s `load-dynamic`). Get an ONNX Runtime release with the
execution provider you want (the GPU package carries CUDA; the DirectML
package works on any DirectX 12 GPU), then add to `[VERA]` in the settings
file:

```ini
[VERA]
AiFilter=yes
; 0..100, how much of the network's change is applied (default 60)
AiFilterStrength=60
; Default: onnxruntime.dll beside the game
AiFilterRuntime=C:\onnxruntime\lib\onnxruntime.dll
; Default: builtin (see below)
AiFilterModel=builtin
; auto (CUDA, then DirectML, then CPU), cuda, directml or cpu
AiFilterProvider=auto
; Ceiling of the inference grid in pixels (default 518400, 960x540)
AiFilterMaxPixels=518400
```

With `AiFilterRuntime=` outside the game folder, the libraries that runtime
needs (for the DirectML package, its `DirectML.dll`) must also sit beside the
game or on `PATH`: Windows resolves them from there, not from the runtime's
folder, and may otherwise pick an older copy from the system.

The game writes back only `AiFilter=` and `AiFilterStrength=`. It never
rewrites the paths. One ONNX Runtime library is loaded per run: changing
`AiFilterRuntime=` takes effect after a restart. A failure (no library, a bad
model, a provider error, a stopped worker thread) is logged once as
`AI filter off: …` and the battlefield is drawn unfiltered. At strength 0 the
filter captures and infers nothing.

## How it works

`src/render/ai_filter/` holds the filter. The hook is in
`app/presentation/render/draw_passes.rs`, after the ChronoScreen battlefield
pass and before the screen-fixed interface.

1. **Capture.** A GPU pass box-filters the battlefield rect of the
   composition down to the inference grid (`pixels::inference_size`), then
   copies it to a readback buffer.
2. **Readback.** The buffer is mapped one frame later and polled without
   waiting.
3. **Inference.** A worker thread owns the ONNX Runtime session. It turns the
   image into an NCHW float tensor, runs the model, and stores the result as a
   **signed delta** against its input, clamped to ±`MAX_DELTA` (0.25) per
   channel.
4. **Composite.** The latest delta is added to *this* frame's battlefield,
   scaled by the strength. It is shifted by the camera scroll since its capture
   (`pixels::scroll_shift`), and blended in two halves (add, then
   reverse-subtract) on the composition's encoded view.

One capture is in flight at a time, and the frame loop never waits on it.
The cost stays low on mid-range GPUs for three reasons:

- If inference runs over `TARGET_INFERENCE_MS` (12 ms), the grid shrinks; if
  it runs well under, the grid grows back toward `AiFilterMaxPixels`. A slow
  GPU loses filter resolution, not frame rate.
- Because only a delta is added to the live frame, units, selection boxes and
  scrolling are never shown late.
- The clamp keeps a model from repainting the scene: the retail palette look
  stays, and the filter only nudges it.

A delta is skipped after a resize, a moved battlefield or a wheel zoom, or
once it is more than 30 frames or half a second old (so one match's last
delta never shows in the next).

## Models

`AiFilterModel=builtin` (the default) is a tiny fixed-weight graph, encoded
in `builtin_model.rs`. It reflect-pads by one pixel, applies a depthwise 3×3
Gaussian, then an unsharp mask (`x + 0.6·(x − blur)`) clipped to 0..1. Flat
palette areas are left exactly as they are. It proves the pipeline without
any model file.

Any image-to-image `.onnx` with this contract can replace it:

- input: one tensor `[1, 3, H, W]` float32, RGB, encoded sRGB in 0..1, with H
  and W dynamic;
- output: `[1, C≥3, H, W]`, or an integer multiple of H and W for
  super-resolution models, which are box-averaged back to the input grid.

Restoration or denoise models trained at 1× suit the light-filter intent
best.

## Tests

```powershell
python -m tools.cargo_run -- test -p vera20k-render --features ai-filter render::ai_filter::
```

The ONNX Runtime smoke test (`builtin_model_runs_on_onnx_runtime`) runs the
built-in graph on a real runtime and checks it against the CPU reference.
It runs when `VERA_TEST_ONNXRUNTIME` names the library, and is a no-op
otherwise.
