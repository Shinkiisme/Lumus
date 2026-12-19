// The caller has already verified the DMG against the release's SHA256SUMS.
use crate::{Result, platform};
use std::{
    ffi::CString,
    fs,
    os::unix::{ffi::OsStrExt, fs::DirBuilderExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub(super) const FAILED: &str =
    "Không thay được Lumus.app. Hãy kiểm tra quyền ghi hoặc cài đè từ trang tải.";
const INVALID: &str = "Gói cập nhật macOS không hợp lệ hoặc không đúng phiên bản.";
const REOPEN: &str = "Không thể tự mở lại Lumus. Hãy thử lại hoặc cài từ trang tải.";
const APP: &str = "Lumus.app";

pub(super) fn target() -> Option<PathBuf> {
    let app = platform::bundle()?;
    let parent = app.parent()?;
    let home = PathBuf::from(std::env::var_os("HOME")?);
    if !cfg!(target_arch = "aarch64")
        || !app.ends_with(APP)
        || !(parent == Path::new("/Applications") || parent == home.join("Applications"))
        || !app.symlink_metadata().ok()?.is_dir()
        || std::env::current_exe().ok()? != app.join("Contents/MacOS/Lumus")
    {
        return None;
    }
    let dir = CString::new(parent.as_os_str().as_bytes()).ok()?;
    // SAFETY: dir is a live, NUL-terminated path. The swap also checks actual permissions.
    (unsafe { libc::access(dir.as_ptr(), libc::W_OK | libc::X_OK) } == 0).then_some(app)
}

fn run(cmd: &mut Command) -> bool {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn valid_bundle(app: &Path, version: &str) -> bool {
    let plist = app.join("Contents/Info.plist");
    let matches = |key: &str, value: &str| {
        Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw", "-o", "-"])
            .arg(&plist)
            .output()
            .is_ok_and(|out| out.status.success() && out.stdout.trim_ascii() == value.as_bytes())
    };
    app.symlink_metadata().is_ok_and(|m| m.is_dir())
        && app
            .join("Contents/MacOS/Lumus")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
        && matches("CFBundleIdentifier", "io.lumus.Desktop")
        && matches("CFBundleExecutable", "Lumus")
        && matches("CFBundleShortVersionString", version)
        && run(Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app))
}

// Keep both directories on the installation volume. Never unlink the current
// application to make room for its replacement.
fn swap(a: &Path, b: &Path) -> Result<()> {
    let a = CString::new(a.as_os_str().as_bytes()).map_err(|_| FAILED)?;
    let b = CString::new(b.as_os_str().as_bytes()).map_err(|_| FAILED)?;
    // SAFETY: both C strings remain alive through the call. RENAME_SWAP either
    // exchanges both directory entries or fails without moving either one.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 {
        Ok(())
    } else {
        Err(FAILED)
    }
}

fn relaunch(target: &Path) -> Result<()> {
    // LaunchServices would otherwise activate the old process. Pass the path
    // as a positional argument and wait for the single-instance lock to close.
    Command::new("/bin/sh")
        .args([
            "-c",
            r#"while kill -0 "$1" 2>/dev/null; do /bin/sleep 0.2; done
exec /usr/bin/open "$2""#,
            "lumus-restart",
        ])
        .arg(std::process::id().to_string())
        .arg(target)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|_| REOPEN)
}

pub(super) fn install(image: &Path, version: &str, app: &Path) -> Result<()> {
    replace(image, version, app, relaunch)
}

fn replace(
    image: &Path,
    version: &str,
    app: &Path,
    restart: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let work = app
        .parent()
        .ok_or(FAILED)?
        .join(format!(".lumus-update-{}", std::process::id()));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&work)
        .map_err(|_| FAILED)?;
    let mount = work.join("volume");
    let staged = work.join(APP);
    let mut preserve_backup = false;
    let result = (|| {
        fs::create_dir(&mount).map_err(|_| FAILED)?;
        if !run(Command::new("/usr/bin/hdiutil")
            .args([
                "attach",
                "-readonly",
                "-nobrowse",
                "-noautoopen",
                "-mountpoint",
            ])
            .arg(&mount)
            .arg(image))
        {
            return Err(INVALID);
        }
        let source = mount.join(APP);
        let copied = source.symlink_metadata().is_ok_and(|m| m.is_dir())
            && run(Command::new("/usr/bin/ditto").arg(&source).arg(&staged));
        if !run(Command::new("/usr/bin/hdiutil").arg("detach").arg(&mount)) {
            return Err("Không tháo được ổ đĩa Lumus. Hãy đẩy ổ đĩa ra trong Finder rồi thử lại.");
        }
        if !copied {
            return Err(FAILED);
        }
        if !valid_bundle(&staged, version)
            || !run(Command::new(staged.join("Contents/MacOS/Lumus")).arg("--help"))
        {
            return Err(INVALID);
        }
        // Another installation may have changed the destination during the download.
        if !valid_bundle(app, super::CURRENT) {
            return Err(FAILED);
        }
        swap(&staged, app)?;
        if let Err(error) = restart(app) {
            preserve_backup = true;
            swap(&staged, app)?;
            preserve_backup = false;
            return Err(error);
        }
        Ok(())
    })();
    // Never recursively remove the mount point. On success staged is the old
    // bundle. On failure keep it if rollback itself failed.
    if !preserve_backup {
        let _ = fs::remove_dir_all(&staged);
    }
    let _ = fs::remove_dir(&mount);
    let _ = fs::remove_dir(&work);
    result
}

#[cfg(test)]
#[test]
#[ignore = "uses the signed bundle and DMG created by macos/bundle.sh"]
fn macos_dmg_replacement() {
    use std::os::unix::fs::MetadataExt;

    let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let image = build.join("Lumus-macOS.dmg");
    let dir = std::env::temp_dir().join(format!("Lumus update test {}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let app = dir.join(APP);
    assert!(run(Command::new("/usr/bin/ditto")
        .arg(build.join("macos").join(APP))
        .arg(&app)));
    let before = app.metadata().unwrap().ino();
    let version = super::CURRENT;

    assert_eq!(
        replace(&image, "wrong", &app, |_| panic!("unexpected relaunch")),
        Err(INVALID)
    );
    assert_eq!(app.metadata().unwrap().ino(), before);
    assert_eq!(
        replace(&image, version, &app, |new| {
            assert_ne!(new.metadata().unwrap().ino(), before);
            Err(REOPEN)
        }),
        Err(REOPEN)
    );
    assert_eq!(app.metadata().unwrap().ino(), before);
    replace(&image, version, &app, |_| Ok(())).unwrap();
    assert_ne!(app.metadata().unwrap().ino(), before);
    assert!(valid_bundle(&app, version));
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}
