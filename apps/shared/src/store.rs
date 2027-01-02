// Files kept on this device.
use crate::Result;
use std::{
    fs::{self, File},
    io::Write,
    path::PathBuf,
    sync::OnceLock,
};

static DATA_DIR: OnceLock<fn() -> PathBuf> = OnceLock::new();

/// Where the app keeps its files. Each app says so once, before it uses anything here.
pub fn set_data_dir(dir: fn() -> PathBuf) {
    let _ = DATA_DIR.set(dir);
}
pub(crate) fn data_dir() -> PathBuf {
    DATA_DIR.get().expect("set_data_dir was not called")()
}

pub fn read_optional<T: serde::de::DeserializeOwned>(
    path: std::path::PathBuf,
) -> Result<Option<T>> {
    const ERR: &str = "Không đọc được dữ liệu đã lưu trên máy. Lumus tạm dừng đồng bộ lịch.";
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| ERR),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(ERR),
    }
}

pub const STATE_ERROR: &str =
    "Lumus chưa đọc hoặc ghi được lịch sử nhắc hạn. Kiểm tra quyền ghi trong thư mục dữ liệu.";

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn save(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    write(path, bytes, true)
}
/// Without waiting for the disk, for choices made in the window: waiting would hold up the frame,
/// and a power cut loses only the last choice.
pub fn save_quick(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    write(path, bytes, false)
}
fn write(path: &std::path::Path, bytes: &[u8], settled: bool) -> Result<()> {
    // The desktop and reminder service can refresh the exam cache concurrently.
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp = path.with_extension(format!("{}.{seq}.tmp", std::process::id()));
    let mut file = File::create(&temp).map_err(|_| STATE_ERROR)?;
    let write = file
        .write_all(bytes)
        .and_then(|_| file.flush())
        .and_then(|_| if settled { file.sync_all() } else { Ok(()) });
    drop(file);
    if write.and_then(|_| fs::rename(&temp, path)).is_err() {
        let _ = fs::remove_file(&temp);
        return Err(STATE_ERROR);
    }
    Ok(())
}
