// Speaking instead of typing. The words are recognised on this device by TinyASR and are never sent
// or saved; only the model is downloaded, once, the first time someone asks for it.
use sha2::{Digest, Sha256};
use std::{io::Read, path::PathBuf, sync::mpsc::Receiver, time::Duration};
use tinyasr::{Event, Files, Models, Options, Session, Word};

type Res<T> = Result<T, String>;

const SOURCE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models";
/// Name, packed size and SHA-256 of the packed file. The recogniser comes last: with it in place all are.
const PARTS: [(&str, u64, &str); 2] = [
    (
        "silero_vad.onnx",
        1_936_861,
        "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    ),
    (
        "vi.tzf",
        36_794_068,
        "57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe",
    ),
];
pub const RATE: u32 = tinyasr::SAMPLE_RATE;
const OFFLINE: &str = "Chưa tải được bộ nghe. Kiểm tra mạng rồi thử lại.";
const BROKEN: &str = "Bộ nghe tải về bị lỗi. Hãy thử tải lại.";
pub const SILENT: &str = "Lumus chưa nghe thấy gì. Kiểm tra micro rồi thử lại.";

fn folder() -> PathBuf {
    crate::platform::data_dir().join("voice")
}

pub fn ready() -> bool {
    PARTS.iter().all(|p| folder().join(p.0).is_file())
}

/// Fetches the model. `progress` gets the share done and returns false to stop.
pub fn download(progress: impl Fn(f32) -> bool) -> Res<()> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        // The parts are .gz files, unpacked below: a server must not unpack them on the way.
        .no_gzip()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(900))
        .build()
        .map_err(|_| OFFLINE)?;
    let total: u64 = PARTS.iter().map(|p| p.1).sum();
    let mut before = 0;
    std::fs::create_dir_all(folder()).map_err(|_| "Không ghi được bộ nghe vào máy.")?;
    for (name, size, hash) in PARTS {
        let res = client
            .get(format!("{SOURCE}/{name}.gz"))
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|_| OFFLINE)?;
        let mut packed = Vec::with_capacity(size as usize);
        let mut res = res.take(size + 1);
        let mut piece = vec![0; 1 << 16];
        loop {
            let n = res.read(&mut piece).map_err(|_| OFFLINE)?;
            if n == 0 {
                break;
            }
            packed.extend_from_slice(&piece[..n]);
            if !progress((before + packed.len() as u64) as f32 / total as f32) {
                return Err(String::new());
            }
        }
        before += size;
        unpack(name, &packed, hash)?;
    }
    Ok(())
}

fn unpack(name: &str, packed: &[u8], hash: &str) -> Res<()> {
    if format!("{:x}", Sha256::digest(packed)) != hash {
        return Err(BROKEN.into());
    }
    // Renamed into place when whole, so a file that exists is a file that works.
    let part = folder().join(format!("{name}.part"));
    let write = || {
        let mut out = std::fs::File::create(&part)?;
        std::io::copy(&mut flate2::read::GzDecoder::new(packed), &mut out)?;
        out.sync_all()?;
        std::fs::rename(&part, folder().join(name))
    };
    write().map_err(|_: std::io::Error| {
        let _ = std::fs::remove_file(&part);
        "Không ghi được bộ nghe vào máy. Có thể ổ đĩa đã đầy.".into()
    })
}

/// Turns 16 kHz mono sound into text until the speaker finishes a sentence, `sound` closes, or half a
/// minute passes. `heard` gets the text so far; `names` are words to expect, such as course names.
pub fn listen(names: &[String], sound: Receiver<Vec<f32>>, heard: impl FnMut(&str)) -> Res<String> {
    let read = |n: usize| std::fs::read(folder().join(PARTS[n].0)).map_err(|_| BROKEN);
    let mut models = Models::load(Files {
        asr: &read(1)?,
        vad: &read(0)?,
    })
    .map_err(|_| BROKEN)?;
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    models.set_threads((cores / 2).clamp(1, 4));
    transcribe(&models, names, sound, heard)
}

fn transcribe(
    models: &Models,
    names: &[String],
    sound: Receiver<Vec<f32>>,
    mut heard: impl FnMut(&str),
) -> Res<String> {
    let options = Options {
        low_cpu: cfg!(target_os = "android"),
        ..Options::default()
    };
    let mut session = Session::new(models, "vi", options)?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    session.set_context_phrases(&names, 0.);
    let (mut said, mut open, mut shown) = (String::new(), String::new(), String::new());
    let mut samples = 0;
    while let Ok(mut chunk) = sound.recv() {
        chunk.extend(sound.try_iter().flatten());
        samples += chunk.len();
        for event in session.push(&chunk) {
            take(event, &mut said, &mut open);
        }
        let text = format!("{said} {open}").trim().to_owned();
        if text != shown {
            heard(&text);
            shown = text;
        }
        let seconds = samples / RATE as usize;
        let ended = !said.is_empty() && open.is_empty();
        if ended || seconds >= 30 || (shown.is_empty() && seconds >= 8) {
            break;
        }
    }
    for event in session.finish() {
        take(event, &mut said, &mut open);
    }
    let text = said.trim().trim_end_matches('.').to_owned();
    if text.is_empty() {
        return Err(SILENT.into());
    }
    Ok(text)
}

fn take(event: Event, said: &mut String, open: &mut String) {
    let add = |to: &mut String, words: Vec<Word>| {
        for word in words {
            if !word.join && !to.is_empty() {
                to.push(' ');
            }
            to.push_str(&word.text);
        }
    };
    match event {
        Event::Commit(words) => {
            add(said, words);
            open.clear();
        }
        Event::Partial { open: near, tail } => {
            open.clear();
            add(open, near);
            add(open, tail);
        }
        Event::Replace(words) => {
            said.clear();
            add(said, words);
        }
        Event::Eou { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Word {
        Word {
            text: text.into(),
            start: 0.,
            end: 0.,
            join: false,
        }
    }

    #[test]
    fn a_damaged_download_is_refused() {
        assert_eq!(unpack("x", b"nope", PARTS[0].2), Err(BROKEN.into()));
    }

    #[test]
    fn open_words_are_replaced_and_final_ones_stay() {
        let (mut said, mut open) = Default::default();
        let mut go = |e| {
            take(e, &mut said, &mut open);
            format!("{said} {open}").trim().to_owned()
        };
        let part = |a: &[&str], b: &[&str]| Event::Partial {
            open: a.iter().map(|w| word(w)).collect(),
            tail: b.iter().map(|w| word(w)).collect(),
        };
        assert_eq!(go(part(&["Mai"], &["họ"])), "Mai họ");
        assert_eq!(go(part(&["Mai", "học"], &[])), "Mai học");
        assert_eq!(go(Event::Commit(vec![word("Mai"), word("học")])), "Mai học");
        assert_eq!(go(part(&["phòng"], &["nào"])), "Mai học phòng nào");
    }

    // LUMUS_VOICE_CLIPS: a folder with the unpacked model and a `list` of raw 16 kHz f32 files.
    #[test]
    #[ignore = "needs the model and recordings"]
    fn recordings() {
        let dir = PathBuf::from(std::env::var("LUMUS_VOICE_CLIPS").unwrap());
        let read = |n: &str| std::fs::read(dir.join(n)).unwrap();
        let mut models = Models::load(Files {
            asr: &read("vi.tzf"),
            vad: &read("silero_vad.onnx"),
        })
        .unwrap();
        models.set_threads(4);
        let names: Vec<String> = std::env::var("LUMUS_VOICE_NAMES")
            .map(|n| n.split(';').map(String::from).collect())
            .unwrap_or_default();
        for file in String::from_utf8(read("list")).unwrap().lines() {
            let mut pcm: Vec<f32> = read(file)
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect();
            let spoken = pcm.len();
            // A quiet room after the sentence.
            pcm.extend((0..RATE as usize * 4).map(|i| ((i * 7919) % 101) as f32 / 50_000.));
            let (send, sound) = std::sync::mpsc::sync_channel(0);
            let feed = std::thread::spawn(move || {
                let sent = pcm
                    .chunks(1600)
                    .take_while(|c| send.send(c.to_vec()).is_ok());
                sent.count() as f32 / 10.
            });
            let start = std::time::Instant::now();
            let text = transcribe(&models, &names, sound, |_| ()).unwrap_or_default();
            let wait = feed.join().unwrap() - spoken as f32 / RATE as f32;
            println!(
                "{file}\t{text}\t{wait:.1}\t{:.2}",
                start.elapsed().as_secs_f32()
            );
        }
    }
}
