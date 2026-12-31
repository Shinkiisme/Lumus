// The microphone, as 16 kHz mono sound. It records only while `record` runs.
use crate::voice::RATE;

type Res<T> = Result<T, String>;

/// Hands over a piece of sound about every tenth of a second, until `each` returns false.
#[cfg(target_os = "linux")]
pub fn record(each: impl FnMut(Vec<f32>) -> bool) -> Res<()> {
    pulse::record(each)
}

/// PulseAudio, which PipeWire speaks too. Opened by name when needed, so Lumus still starts on a
/// system without it, and the server converts the sound to the rate asked for.
#[cfg(target_os = "linux")]
mod pulse {
    use super::*;
    use std::{
        ffi::{CStr, c_char, c_int, c_void},
        ptr::{null, null_mut},
    };

    const NO_SOUND: &str = "Máy chưa có PulseAudio hoặc PipeWire để dùng micro.";
    const NO_MIC: &str = "Không mở được micro. Kiểm tra micro trong cài đặt âm thanh của máy.";

    #[repr(C)]
    struct Spec {
        format: c_int,
        rate: u32,
        channels: u8,
    }
    #[repr(C)]
    struct Buffer {
        max: u32,
        target: u32,
        prebuf: u32,
        min_request: u32,
        fragment: u32,
    }
    type New = unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        c_int,
        *const c_char,
        *const c_char,
        *const Spec,
        *const c_void,
        *const Buffer,
        *mut c_int,
    ) -> *mut c_void;
    type Read = unsafe extern "C" fn(*mut c_void, *mut c_void, usize, *mut c_int) -> c_int;
    type Free = unsafe extern "C" fn(*mut c_void);

    pub fn record(mut each: impl FnMut(Vec<f32>) -> bool) -> Res<()> {
        // SAFETY: the signatures and structs are those of pulse/simple.h; the library stays loaded.
        unsafe {
            let lib = libc::dlopen(c"libpulse-simple.so.0".as_ptr(), libc::RTLD_NOW);
            let find = |name: &CStr| {
                let at = if lib.is_null() {
                    null_mut()
                } else {
                    libc::dlsym(lib, name.as_ptr())
                };
                if at.is_null() { Err(NO_SOUND) } else { Ok(at) }
            };
            let new: New = std::mem::transmute(find(c"pa_simple_new")?);
            let read: Read = std::mem::transmute(find(c"pa_simple_read")?);
            let free: Free = std::mem::transmute(find(c"pa_simple_free")?);
            let native = if cfg!(target_endian = "little") { 5 } else { 6 };
            let spec = Spec {
                format: native, // PA_SAMPLE_FLOAT32LE or BE
                rate: RATE,
                channels: 1,
            };
            let mut piece = vec![0f32; RATE as usize / 10];
            let bytes = std::mem::size_of_val(&piece[..]);
            let buffer = Buffer {
                max: u32::MAX,
                target: u32::MAX,
                prebuf: u32::MAX,
                min_request: u32::MAX,
                fragment: bytes as u32,
            };
            let (record, mut error) = (2, 0); // PA_STREAM_RECORD
            let mic = new(
                null(),
                c"Lumus".as_ptr(),
                record,
                null(),
                c"Nói với Lumus".as_ptr(),
                &spec,
                null(),
                &buffer,
                &mut error,
            );
            if mic.is_null() {
                return Err(NO_MIC.into());
            }
            let result = loop {
                if read(mic, piece.as_mut_ptr().cast(), bytes, &mut error) < 0 {
                    break Err(NO_MIC.into());
                }
                if !each(piece.clone()) {
                    break Ok(());
                }
            };
            free(mic);
            result
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn record(mut each: impl FnMut(Vec<f32>) -> bool) -> Res<()> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::mpsc::{RecvTimeoutError, channel};
    const NO_MIC: &str = if cfg!(target_os = "macos") {
        "Không mở được micro. Cho phép Lumus trong Cài đặt hệ thống, Quyền riêng tư và bảo mật, Micro."
    } else {
        "Không mở được micro. Cho phép ứng dụng dùng micro trong Cài đặt Windows, Quyền riêng tư."
    };
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("Máy không có micro.")?;
    let config = device.default_input_config().map_err(|_| NO_MIC)?;
    let (channels, rate) = (config.channels() as usize, config.sample_rate());
    let (raw, sound) = channel::<Vec<f32>>();
    let failed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fail = failed.clone();
    let on_error = move |_| fail.store(true, std::sync::atomic::Ordering::Relaxed);
    macro_rules! open {
        ($t:ty) => {
            device.build_input_stream(
                config.config(),
                move |data: &[$t], _: &_| {
                    let one = data.chunks_exact(channels).map(|f| {
                        let sum: f32 = f.iter().map(|&s| cpal::Sample::to_sample::<f32>(s)).sum();
                        sum / channels as f32
                    });
                    let _ = raw.send(one.collect());
                },
                on_error,
                None,
            )
        };
    }
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => open!(f32),
        cpal::SampleFormat::I32 => open!(i32),
        cpal::SampleFormat::I16 => open!(i16),
        cpal::SampleFormat::U16 => open!(u16),
        _ => return Err("Lumus chưa đọc được loại micro này.".into()),
    }
    .map_err(|_| NO_MIC)?;
    stream.play().map_err(|_| NO_MIC)?;
    let mut to_16k = Resample::new(rate);
    loop {
        // An empty piece still asks whether to go on, when the device has gone quiet.
        let piece = match sound.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(piece) => to_16k.push(&piece),
            Err(RecvTimeoutError::Timeout) => vec![],
            Err(RecvTimeoutError::Disconnected) => return Err(NO_MIC.into()),
        };
        if failed.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(NO_MIC.into());
        }
        if !each(piece) {
            return Ok(());
        }
    }
}

/// Any rate to 16 kHz: each output is the mean of the input it covers, which also keeps most of what
/// lies above 8 kHz from folding back into the speech.
#[cfg(any(test, not(target_os = "linux")))]
struct Resample {
    step: f64,
    at: f64,
    kept: Vec<f32>,
}
#[cfg(any(test, not(target_os = "linux")))]
impl Resample {
    fn new(rate: u32) -> Self {
        Self {
            step: rate as f64 / RATE as f64,
            at: 0.,
            kept: vec![],
        }
    }
    fn push(&mut self, piece: &[f32]) -> Vec<f32> {
        self.kept.extend_from_slice(piece);
        let mut out = vec![];
        while (self.at + self.step.max(1.)).ceil() as usize <= self.kept.len() {
            let (from, to) = (self.at, self.at + self.step.max(1.));
            let mut sum = 0.;
            let end = to.ceil() as usize;
            for (i, sample) in self.kept[..end].iter().enumerate().skip(from as usize) {
                let covered = to.min(i as f64 + 1.) - from.max(i as f64);
                sum += sample * covered as f32;
            }
            out.push(sum / (to - from) as f32);
            self.at += self.step;
        }
        let used = (self.at as usize).min(self.kept.len());
        self.kept.drain(..used);
        self.at -= used as f64;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_rate_becomes_16_khz_without_gaps_between_pieces() {
        for rate in [8_000, 16_000, 44_100, 48_000] {
            let tone: Vec<f32> = (0..rate)
                .map(|i| (i as f32 / rate as f32 * 300. * std::f32::consts::TAU).sin())
                .collect();
            let whole = Resample::new(rate).push(&tone);
            assert!(
                (15_990..=16_000).contains(&whole.len()),
                "{rate}: {}",
                whole.len()
            );
            let mut pieces = Resample::new(rate);
            let split: Vec<f32> = tone.chunks(441).flat_map(|c| pieces.push(c)).collect();
            assert!(split.len().abs_diff(whole.len()) <= 1);
            assert!(split.iter().zip(&whole).all(|(a, b)| (a - b).abs() < 1e-3));
            let loudest = whole.iter().fold(0f32, |m, s| m.max(s.abs()));
            assert!(loudest > 0.95 && loudest <= 1.001, "{rate}: {loudest}");
        }
    }
}
