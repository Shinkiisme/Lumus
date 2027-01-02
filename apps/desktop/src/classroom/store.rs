// The lock file holds a request ticket only, never credentials. Network I/O happens
// between begin and publish. Always read choices again under the lock before saving.
use super::{Class, Mode, Snapshot};
use crate::{Result, platform, reminders};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    path::PathBuf,
};

const ERROR: &str = "Không đọc hoặc lưu được dữ liệu Classroom trên máy.";
const STALE: &str = "Phiên Classroom đã thay đổi. Hãy làm mới.";
type Ticket = [u8; 16];

pub(super) struct Store {
    dir: PathBuf,
    clear_reminders: fn() -> Result<()>,
}

impl Store {
    pub(super) fn local() -> Self {
        Self {
            dir: platform::data_dir(),
            clear_reminders: reminders::clear_classroom,
        }
    }
    fn path(&self) -> PathBuf {
        self.dir.join("classroom.json")
    }
    pub(super) fn guard(&self) -> Result<File> {
        fs::create_dir_all(&self.dir).map_err(|_| ERROR)?;
        #[cfg(all(target_os = "linux", not(lumus_mobile)))]
        platform::ensure_dir(&self.dir)?;
        let f = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.dir.join("classroom.lock"))
            .map_err(|_| ERROR)?;
        f.lock().map_err(|_| ERROR)?;
        Ok(f)
    }
    pub(super) fn load(&self) -> Result<Snapshot> {
        match fs::read(self.path()) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| ERROR),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Snapshot::default()),
            Err(_) => Err(ERROR),
        }
    }
    fn save(&self, s: &Snapshot) -> Result<()> {
        reminders::save(&self.path(), &serde_json::to_vec(s).map_err(|_| ERROR)?)
    }
    pub(super) fn begin(&self, connect: bool) -> Result<(Ticket, String)> {
        let mut lock = self.guard()?;
        let subject = self.load()?.subject;
        if !connect && subject.is_empty() {
            return Err(STALE);
        }
        let mut ticket = [0; 16];
        getrandom::fill(&mut ticket).map_err(|_| ERROR)?;
        lock.write_all(&ticket).map_err(|_| ERROR)?;
        Ok((ticket, subject))
    }
    fn check(&self, ticket: Ticket) -> Result<File> {
        let mut lock = self.guard()?;
        let mut current = [0; 16];
        lock.read_exact(&mut current).map_err(|_| STALE)?;
        if ticket != current {
            return Err(STALE);
        }
        Ok(lock)
    }
    pub(super) fn publish(
        &self,
        ticket: Ticket,
        subject: String,
        email: String,
        (classes, missing): (Vec<Class>, bool),
        before_publish: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let mut guard = self.check(ticket)?;
        let previous = self.load()?;
        let changed = previous.subject != subject;
        let _pass;
        if changed && !previous.subject.is_empty() {
            // Account switches clear notices too. Take the reminder lock first.
            drop(guard);
            _pass = reminders::lock_in(&self.dir)?;
            guard = self.check(ticket)?;
        }
        let _guard = guard;
        before_publish()?;
        if changed && !previous.subject.is_empty() {
            (self.clear_reminders)()?;
        }
        let at = chrono::Utc::now().timestamp();
        let reopened = if changed {
            Default::default()
        } else {
            previous.reopenings(&classes, at)
        };
        self.save(&Snapshot {
            subject,
            email,
            at,
            reopened,
            error: String::new(),
            missing,
            modes: if changed {
                Default::default()
            } else {
                previous.modes
            },
            classes,
        })
    }
    pub(super) fn fail(&self, ticket: Option<Ticket>, error: &str) -> Result<()> {
        let _guard = match ticket {
            Some(t) => self.check(t)?,
            None => self.guard()?,
        };
        let mut s = self.load()?;
        if !s.subject.is_empty() && s.error != error {
            s.error = error.into();
            self.save(&s)?;
        }
        Ok(())
    }
    pub(super) fn set_mode(&self, id: &str, mode: Mode) -> Result<()> {
        let _guard = self.guard()?;
        let mut s = self.load()?;
        if !s.classes.iter().any(|c| c.id == id) {
            return Err(STALE);
        }
        if mode == Mode::Auto {
            s.modes.remove(id);
        } else {
            s.modes.insert(id.to_owned(), mode);
        }
        self.save(&s)
    }
    pub(super) fn clear(&self) -> Result<()> {
        let lock = self.guard()?;
        lock.set_len(0).map_err(|_| ERROR)?;
        if let Err(e) = fs::remove_file(self.path())
            && e.kind() != ErrorKind::NotFound
        {
            return Err(ERROR);
        }
        (self.clear_reminders)()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CLEARS: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn choices_outlast_refresh_but_never_follow_an_account_switch() -> Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "lumus-test-classroom-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        let store = Store {
            dir,
            clear_reminders: || {
                CLEARS.fetch_add(1, Ordering::Relaxed);
                Ok(())
            },
        };
        let publish = |ticket, subject: &str| {
            store.publish(
                ticket,
                subject.into(),
                "test@example.invalid".into(),
                (
                    vec![Class {
                        id: "9".into(),
                        ..Class::default()
                    }],
                    false,
                ),
                || Ok(()),
            )
        };
        assert!(store.begin(false).is_err());
        publish(store.begin(true)?.0, "a")?;
        let first = store.begin(false)?.0;
        let second = store.begin(false)?.0;
        store.set_mode("9", Mode::Off)?;
        publish(second, "a")?;
        assert!(store.load()?.modes["9"] == Mode::Off);
        assert_eq!(publish(first, "a"), Err(STALE));
        let failed = store.begin(false)?.0;
        store.fail(Some(failed), "mất mạng")?;
        assert_eq!(store.load()?.error, "mất mạng");
        assert_eq!(store.load()?.classes.len(), 1);
        assert!(
            store
                .publish(
                    store.begin(true)?.0,
                    "b".into(),
                    String::new(),
                    (vec![], false),
                    || Err("cancelled")
                )
                .is_err()
        );
        assert_eq!(store.load()?.subject, "a");
        {
            let _pass = reminders::lock_in(&store.dir)?;
            assert!(publish(store.begin(true)?.0, "b").is_err());
            assert_eq!(store.load()?.subject, "a");
        }
        publish(store.begin(true)?.0, "b")?;
        assert!(store.load()?.modes.is_empty());
        assert_eq!(CLEARS.load(Ordering::Relaxed), 1);
        let pending = store.begin(false)?.0;
        store.clear()?;
        assert_eq!(publish(pending, "b"), Err(STALE));
        assert!(store.load()?.subject.is_empty());
        assert_eq!(CLEARS.load(Ordering::Relaxed), 2);
        fs::remove_file(store.dir.join("reminders.lock")).unwrap();
        fs::remove_file(store.dir.join("classroom.lock")).unwrap();
        fs::remove_dir(&store.dir).unwrap();
        Ok(())
    }
}
