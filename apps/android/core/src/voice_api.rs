use crate::{LumusError, voice};
use std::sync::{Arc, Mutex, mpsc};

#[uniffi::export]
pub fn voice_ready() -> bool {
    voice::ready()
}

#[uniffi::export(with_foreign)]
pub trait VoiceProgress: Send + Sync {
    fn progress(&self, fraction: f32) -> bool;
}

#[uniffi::export]
pub fn voice_download(callback: Arc<dyn VoiceProgress>) -> Result<(), LumusError> {
    voice::download(|fraction| callback.progress(fraction)).map_err(LumusError::Failed)
}

#[uniffi::export(with_foreign)]
pub trait VoiceText: Send + Sync {
    fn heard(&self, text: String);
}

#[derive(uniffi::Object)]
pub struct VoiceSession {
    sender: Mutex<Option<mpsc::Sender<Vec<f32>>>>,
    sound: Mutex<Option<mpsc::Receiver<Vec<f32>>>>,
}

#[uniffi::export]
impl VoiceSession {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        let (sender, sound) = mpsc::channel();
        Arc::new(Self {
            sender: Mutex::new(Some(sender)),
            sound: Mutex::new(Some(sound)),
        })
    }

    /// AudioRecord supplies little-endian, signed 16-bit mono PCM at 16 kHz.
    pub fn push(&self, pcm: Vec<u8>) {
        if let Some(sender) = self.sender.lock().unwrap().as_ref() {
            let samples = pcm
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&b| i16::from_le_bytes(b) as f32 / 32768.)
                .collect();
            let _ = sender.send(samples);
        }
    }

    pub fn stop(&self) {
        self.sender.lock().unwrap().take();
    }

    pub fn listen(
        &self,
        names: Vec<String>,
        callback: Arc<dyn VoiceText>,
    ) -> Result<String, LumusError> {
        let sound = self.sound.lock().unwrap().take().ok_or(voice::SILENT)?;
        voice::listen(&names, sound, |text| callback.heard(text.to_owned()))
            .map_err(LumusError::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_drains_signed_pcm_and_ignores_late_audio() {
        let session = VoiceSession::new();
        let sound = session.sound.lock().unwrap().take().unwrap();
        session.push(vec![0, 128, 0, 0, 0, 64]);
        session.stop();
        session.push(vec![0, 1]);
        assert_eq!(sound.recv().unwrap(), [-1., 0., 0.5]);
        assert_eq!(sound.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
}
