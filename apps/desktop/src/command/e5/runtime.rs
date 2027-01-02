use super::*;
use ort::{session::Session, value::Tensor};
use std::path::PathBuf;

// The reader reports two codes only, so the cause goes to the log.
fn failed<E: std::fmt::Display>(
    step: &'static str,
    code: ReadError,
) -> impl FnOnce(E) -> ReadError {
    move |cause| {
        crate::shared::errlog::write(format_args!("Command reader, {step}: {cause}"));
        code
    }
}

pub(super) fn pair<T>(mut load: impl FnMut(usize) -> ReadResult<T>) -> ReadResult<[T; 2]> {
    Ok([load(0)?, load(1)?])
}

fn runtime_path() -> ReadResult<PathBuf> {
    #[cfg(target_os = "android")]
    return Ok("libonnxruntime.so".into());
    #[cfg(not(target_os = "android"))]
    {
        let exe = std::env::current_exe().map_err(|_| ReadError::Unavailable)?;
        let mut dir = exe.parent().ok_or(ReadError::Unavailable)?.to_owned();
        #[cfg(test)]
        if let Some(p) = std::env::var_os("LUMUS_TEST_ORT_DIR") {
            dir = p.into();
        }
        if cfg!(target_os = "linux") && dir == std::path::Path::new("/app/bin") {
            dir = "/app/lib".into();
        }
        // The per-user installer owns a private library, never a generic file in PATH.
        #[cfg(target_os = "linux")]
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
            && home.is_absolute()
            // Resolve the directory only. A portable build may be linked here,
            // and Linux appends " (deleted)" to a running binary after an update.
            && home.join(".local/bin").canonicalize().as_ref().ok() == Some(&dir)
            && matches!(exe.file_name().and_then(|s| s.to_str()), Some("lumus" | "lumus (deleted)"))
        {
            dir = home.join(".local/lib/lumus");
        }
        if cfg!(target_os = "macos") && dir.ends_with("Contents/MacOS") {
            dir = dir.with_file_name("Frameworks");
        }
        Ok(dir.join(if cfg!(windows) {
            "onnxruntime.dll"
        } else if cfg!(target_os = "macos") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        }))
    }
}

#[derive(serde::Deserialize)]
pub(super) struct Labels {
    pub ops: Vec<String>,
    pub kinds: Vec<String>,
    pub flags: Vec<String>,
    pub tags: Vec<String>,
}
pub(super) struct Reader {
    nets: [Session; 2],
    pub tokenizer: tokenizers::Tokenizer,
    pub labels: Labels,
    pub weights: [HashMap<String, Vec<f32>>; 2],
    pub rank: HashMap<String, f64>,
}

fn weights(blob: &[u8], index: &str) -> ReadResult<HashMap<String, Vec<f32>>> {
    let keys: HashMap<String, (String, Vec<usize>, usize, usize)> =
        serde_json::from_str(index).map_err(|_| ReadError::Invalid)?;
    keys.into_iter()
        .map(|(key, (kind, shape, start, n))| {
            let data = blob
                .get(start..start.checked_add(n).ok_or(ReadError::Invalid)?)
                .ok_or(ReadError::Invalid)?;
            let v: Vec<f32> = match kind.as_str() {
                "float32" if n.is_multiple_of(4) => data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]))
                    .collect(),
                "int8" => data.iter().map(|&x| x as i8 as f32).collect(),
                _ => return Err(ReadError::Invalid),
            };
            if shape.into_iter().try_fold(1usize, usize::checked_mul) != Some(v.len())
                || v.iter().any(|x| !x.is_finite())
            {
                return Err(ReadError::Invalid);
            }
            Ok((key, v))
        })
        .collect()
}

fn environment() -> ReadResult<&'static ort::environment::Environment> {
    // The runtime starts once per process, even when Android drops both sessions.
    static ENV: std::sync::OnceLock<ort::environment::Environment> = std::sync::OnceLock::new();
    if let Some(env) = ENV.get() {
        return Ok(env);
    }
    let path = runtime_path()
        .inspect_err(|_| crate::shared::errlog::write("Command reader, no runtime path"))?;
    let env = ort::init_from(path)
        .map_err(failed("runtime", ReadError::Unavailable))?
        .build()
        .map_err(failed("runtime", ReadError::Unavailable))?;
    Ok(ENV.get_or_init(|| env))
}

impl Reader {
    pub fn load() -> ReadResult<Self> {
        use ReadError::{Invalid, Unavailable};
        let env = environment()?;
        let models: [&[u8]; 2] = [
            include_bytes!("data/h1.onnx"),
            include_bytes!("data/h2.onnx"),
        ];
        let nets = pair(|i| {
            Session::builder(env)
                .map_err(failed("session", Unavailable))?
                .with_intra_threads(2)
                .map_err(failed("session", Unavailable))?
                .with_config_entry("session.intra_op.allow_spinning", "0")
                .map_err(failed("session", Unavailable))?
                // Newest ARM chips would use kernels that no test here runs on.
                .with_config_entry("mlas.disable_kleidiai", "1")
                .map_err(failed("session", Unavailable))?
                .commit_from_memory(models[i])
                .map_err(failed("model", Invalid))
        })?;
        #[derive(serde::Deserialize)]
        struct Ranker {
            weights: HashMap<String, f64>,
        }
        Ok(Self {
            nets,
            weights: [
                weights(include_bytes!("data/h1.bin"), include_str!("data/h1.json"))
                    .inspect_err(|_| crate::shared::errlog::write("Command reader, weights 1"))?,
                weights(include_bytes!("data/h2.bin"), include_str!("data/h2.json"))
                    .inspect_err(|_| crate::shared::errlog::write("Command reader, weights 2"))?,
            ],
            tokenizer: tokenizers::Tokenizer::from_bytes(include_bytes!("data/tokenizer.json"))
                .map_err(failed("tokenizer", Invalid))?,
            labels: serde_json::from_str(include_str!("data/labels.json"))
                .map_err(failed("labels", Invalid))?,
            rank: serde_json::from_str::<Ranker>(include_str!("data/ranker.json"))
                .map_err(failed("ranker", Invalid))?
                .weights,
        })
    }
    pub fn encode(&mut self, h: usize, x: Vec<f32>) -> ReadResult<Vec<f32>> {
        let n = x.len() / 384;
        let tensor = Tensor::from_array(([1, n, 384], x)).map_err(|_| ReadError::Invalid)?;
        let output = self.nets[h]
            .run(ort::inputs!["x"=>tensor])
            .map_err(|_| ReadError::Invalid)?;
        if output.len() != 1 {
            return Err(ReadError::Invalid);
        }
        let (shape, values) = output[0]
            .try_extract_tensor::<f32>()
            .map_err(|_| ReadError::Invalid)?;
        if **shape != [1, n as i64, 384] || values.iter().any(|v| !v.is_finite()) {
            return Err(ReadError::Invalid);
        }
        Ok(values.to_vec())
    }
}
#[test]
fn cpu_pair() {
    with_reader(|r| {
        for i in 0..2 {
            assert_eq!(r.encode(i, vec![0.; 1152])?.len(), 1152)
        }
        Ok(())
    })
    .unwrap();
}
