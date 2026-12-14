//! The inference thread. It owns the ONNX Runtime session; the frame loop only
//! posts a downsampled battlefield and later picks up a delta, never waiting.
//!
//! ONNX Runtime is loaded at run time (`ort`'s `load-dynamic`): no build
//! downloads or links it, and the player names the library
//! (`[VERA] AiFilterRuntime=`, e.g. the GPU `onnxruntime.dll`). Without the
//! `ai-filter` cargo feature the thread reports that the build has no
//! runtime and the filter stays off.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Instant;

use super::pixels;

/// Which network the filter runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelSource {
    /// The fixed-weight detail lift in `builtin_model.rs`.
    BuiltIn,
    /// An image-to-image `.onnx`: `[1, 3, H, W]` float RGB in 0..1 in, the
    /// same (or an integer multiple of H and W) out.
    File(PathBuf),
}

/// ONNX Runtime execution provider preference. `Auto` tries CUDA, then
/// DirectML, then the CPU; a provider the runtime library lacks is skipped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Provider {
    #[default]
    Auto,
    Cuda,
    DirectMl,
    Cpu,
}

impl Provider {
    pub fn from_ini_value(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "cuda" => Self::Cuda,
            "directml" | "dml" => Self::DirectMl,
            "cpu" => Self::Cpu,
            _ => Self::Auto,
        }
    }
}

/// What the worker loads. Changing any of it restarts the worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendSpec {
    pub runtime_library: Option<PathBuf>,
    pub model: ModelSource,
    pub provider: Provider,
}

pub(super) struct Job {
    pub tag: u64,
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8, encoded sRGB bytes.
    pub rgba: Vec<u8>,
}

pub(super) struct Output {
    pub tag: u64,
    pub width: u32,
    pub height: u32,
    /// RGBA8 delta at `width x height` (`pixels::encode_delta`).
    pub delta: Vec<u8>,
    pub millis: f32,
}

pub(super) enum Event {
    Ready(String),
    Failed(String),
    Done(Output),
    JobFailed(u64, String),
}

/// Runs one image through the network: NCHW in, `(NCHW out, width, height)`.
type Infer = Box<dyn FnMut(&[f32], usize, usize) -> Result<(Vec<f32>, usize, usize), String>>;

pub(super) struct Worker {
    jobs: Option<Sender<Job>>,
    events: Receiver<Event>,
    spec: BackendSpec,
}

impl Worker {
    pub fn spawn(spec: BackendSpec) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<Job>();
        let (event_tx, event_rx) = mpsc::channel();
        let thread_spec = spec.clone();
        let spawned = std::thread::Builder::new()
            .name("vera-ai-filter".into())
            .spawn(move || {
                // A panic in the runtime or a provider ends the thread; say so
                // instead of leaving the filter waiting.
                let panic_events = event_tx.clone();
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run(thread_spec, job_rx, event_tx)
                }));
                if ran.is_err() {
                    let _ = panic_events.send(Event::Failed("its thread panicked".into()));
                }
            });
        let jobs = match spawned {
            Ok(_) => Some(job_tx),
            Err(error) => {
                log::warn!("AI filter: cannot start its thread: {error}");
                None
            }
        };
        Self {
            jobs,
            events: event_rx,
            spec,
        }
    }

    pub fn spec(&self) -> &BackendSpec {
        &self.spec
    }

    pub fn submit(&self, job: Job) -> bool {
        self.jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok())
    }

    pub fn poll(&self) -> Option<Event> {
        match self.events.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            // The thread is gone (it never started, or it ended): the filter
            // stops instead of waiting for an answer that cannot come.
            Err(TryRecvError::Disconnected) => Some(Event::Failed("its thread stopped".into())),
        }
    }
}

fn run(spec: BackendSpec, jobs: Receiver<Job>, events: Sender<Event>) {
    let mut infer = match load(&spec) {
        Ok((infer, description)) => {
            let _ = events.send(Event::Ready(description));
            infer
        }
        Err(error) => {
            let _ = events.send(Event::Failed(error));
            return;
        }
    };
    // Dropping the `Worker` closes `jobs` and ends the thread.
    while let Ok(job) = jobs.recv() {
        let started = Instant::now();
        let (w, h) = (job.width as usize, job.height as usize);
        let input = pixels::rgba_to_nchw(&job.rgba, w, h);
        let result = infer(&input, w, h).and_then(|(output, ow, oh)| {
            pixels::delta_rgba(&input, w, h, &output, ow, oh)
                .ok_or_else(|| format!("model output {ow}x{oh} does not match input {w}x{h}"))
        });
        let event = match result {
            Ok(delta) => Event::Done(Output {
                tag: job.tag,
                width: job.width,
                height: job.height,
                delta,
                millis: started.elapsed().as_secs_f32() * 1000.0,
            }),
            Err(error) => Event::JobFailed(job.tag, error),
        };
        if events.send(event).is_err() {
            return;
        }
    }
}

#[cfg(not(all(feature = "ai-filter", not(target_arch = "wasm32"))))]
fn load(_spec: &BackendSpec) -> Result<(Infer, String), String> {
    Err("this build has no ONNX Runtime support (cargo feature `ai-filter`)".into())
}

#[cfg(all(feature = "ai-filter", not(target_arch = "wasm32")))]
fn load(spec: &BackendSpec) -> Result<(Infer, String), String> {
    ort_backend::load(spec)
}

#[cfg(all(feature = "ai-filter", not(target_arch = "wasm32")))]
mod ort_backend {
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    use ort::environment::Environment;
    use ort::ep;
    use ort::session::Session;
    use ort::value::Tensor;

    use super::{BackendSpec, Infer, ModelSource, Provider};

    /// ONNX Runtime allows one environment per process and one library per
    /// process, so the first library named is the one this run keeps.
    static ENVIRONMENT: OnceLock<Result<(PathBuf, Environment), String>> = OnceLock::new();

    fn default_library() -> PathBuf {
        let name = if cfg!(windows) {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        };
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
            .unwrap_or_else(|| PathBuf::from(name))
    }

    fn environment(library: &Path) -> Result<&'static Environment, String> {
        let (loaded, environment) = ENVIRONMENT
            .get_or_init(|| {
                let builder = ort::init_from(library).map_err(|e| {
                    format!(
                        "cannot load {}: {e} (restart the game to try again)",
                        library.display()
                    )
                })?;
                let environment = builder.build().map_err(|e| e.to_string())?;
                Ok((library.to_path_buf(), environment))
            })
            .as_ref()
            .map_err(Clone::clone)?;
        if loaded != library {
            log::warn!(
                "AI filter: ONNX Runtime {} is already loaded; {} takes effect after a restart",
                loaded.display(),
                library.display()
            );
        }
        Ok(environment)
    }

    pub(super) fn load(spec: &BackendSpec) -> Result<(Infer, String), String> {
        let library = spec.runtime_library.clone().unwrap_or_else(default_library);
        let environment = environment(&library)?;
        let providers = match spec.provider {
            Provider::Auto => vec![ep::CUDA::default().build(), ep::DirectML::default().build()],
            Provider::Cuda => vec![ep::CUDA::default().build()],
            Provider::DirectMl => vec![ep::DirectML::default().build()],
            Provider::Cpu => Vec::new(),
        };
        let text = |e: ort::Error<_>| e.to_string();
        let mut builder = Session::builder(environment)
            .map_err(|e| e.to_string())?
            // DirectML requires sequential execution without memory patterns;
            // CUDA and the CPU lose nothing measurable on a graph this small.
            .with_memory_pattern(false)
            .map_err(text)?
            .with_parallel_execution(false)
            .map_err(text)?
            // The frame loop and the simulation own the CPU; inference on
            // the CPU fallback stays on two threads.
            .with_intra_threads(2)
            .map_err(text)?
            .with_execution_providers(providers)
            .map_err(text)?;
        let (mut session, model_name) = match &spec.model {
            ModelSource::BuiltIn => (
                builder
                    .commit_from_memory(&super::super::builtin_model::model_bytes())
                    .map_err(|e| e.to_string())?,
                "built-in detail filter".to_owned(),
            ),
            ModelSource::File(path) => (
                builder
                    .commit_from_file(path)
                    .map_err(|e| format!("cannot load model {}: {e}", path.display()))?,
                path.display().to_string(),
            ),
        };
        if session.inputs().len() != 1 || session.outputs().is_empty() {
            return Err(format!(
                "model {model_name} needs one image input and an image output"
            ));
        }
        let description = format!("{model_name} on ONNX Runtime {}", library.display());
        let infer: Infer = Box::new(move |input: &[f32], width: usize, height: usize| {
            let tensor = Tensor::from_array(([1usize, 3, height, width], input.to_vec()))
                .map_err(|e| e.to_string())?;
            let outputs = session
                .run(ort::inputs![tensor])
                .map_err(|e| e.to_string())?;
            let (shape, data) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| e.to_string())?;
            let dims: &[i64] = shape;
            let [_, channels, oh, ow] = dims else {
                return Err(format!("model output shape {dims:?} is not NCHW"));
            };
            if *channels < 3 {
                return Err(format!("model output has {channels} channels, needs RGB"));
            }
            if *ow <= 0 || *oh <= 0 {
                return Err(format!("model output shape {dims:?} is empty"));
            }
            let (ow, oh) = (*ow as usize, *oh as usize);
            // Keep only the first three planes; a model whose data disagrees
            // with its reported shape is an error, not a panic.
            let planes = data
                .get(..3 * ow * oh)
                .ok_or_else(|| format!("model output data is shorter than its shape {dims:?}"))?;
            Ok((planes.to_vec(), ow, oh))
        });
        Ok((infer, description))
    }

    #[cfg(all(test, tests_render_a_r))]
    mod tests {
        use super::*;

        /// The built-in graph, run by a real ONNX Runtime, matches its CPU
        /// reference. Needs `VERA_TEST_ONNXRUNTIME` naming the library; the
        /// test is a no-op on machines without one.
        #[test]
        fn builtin_model_runs_on_onnx_runtime() {
            let Some(library) = std::env::var_os("VERA_TEST_ONNXRUNTIME") else {
                eprintln!("VERA_TEST_ONNXRUNTIME unset; skipping");
                return;
            };
            let spec = BackendSpec {
                runtime_library: Some(PathBuf::from(library)),
                model: ModelSource::BuiltIn,
                provider: Provider::Cpu,
            };
            let (mut infer, _) = load(&spec).expect("built-in model loads");
            let (w, h) = (7usize, 5usize);
            let input: Vec<f32> = (0..w * h * 3)
                .map(|i| ((i * 37) % 101) as f32 / 100.0)
                .collect();
            let (output, ow, oh) = infer(&input, w, h).expect("inference runs");
            assert_eq!((ow, oh), (w, h));
            let expected = crate::render::ai_filter::builtin_model::reference(&input, w, h);
            for (got, want) in output.iter().zip(&expected) {
                assert!((got - want).abs() < 1e-4, "{got} vs {want}");
            }
        }
    }
}
