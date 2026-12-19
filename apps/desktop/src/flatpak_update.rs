// Flatpak owns the installed tree. Only ask the portal to update this app
// from its configured remote, without host commands or additional permissions.
use super::{Download, InstallEvent};
use crate::Result;
use gio::{
    glib::{self, Variant, VariantDict},
    prelude::*,
};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

const PORTAL: &str = "org.freedesktop.portal.Flatpak";
const MONITOR: &str = "org.freedesktop.portal.Flatpak.UpdateMonitor";
const UNAVAILABLE: &str =
    "Không thể cập nhật qua Flatpak. Hãy dùng trình quản lý phần mềm hoặc cài từ kho Lumus.";
const EMPTY: &str = "Kho Flatpak chưa có bản mới. Thử mở lại Lumus hoặc kiểm tra sau.";

fn progress(params: &Variant) -> Option<(u32, Option<u8>)> {
    let (info,) = params.get::<(VariantDict,)>()?;
    let status = info.lookup::<u32>("status").ok()??;
    let percent = info
        .lookup::<u32>("progress")
        .ok()?
        .filter(|p| *p <= 100)
        .map(|p| p as u8);
    Some((status, percent))
}

pub(super) fn update(job: &Download, version: &str) -> Result<InstallEvent> {
    let context = glib::MainContext::new();
    context
        .with_thread_default(|| {
            job.active()?;
            let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
                .map_err(|_| UNAVAILABLE)?;
            let call = |path, interface, method, args: Option<&Variant>| {
                bus.call_sync(
                    Some(PORTAL),
                    path,
                    interface,
                    method,
                    args,
                    None,
                    gio::DBusCallFlags::NONE,
                    30_000,
                    gio::Cancellable::NONE,
                )
                .map_err(|_| UNAVAILABLE)
            };
            let options = VariantDict::new(None);
            let reply = call(
                "/org/freedesktop/portal/Flatpak",
                PORTAL,
                "CreateUpdateMonitor",
                Some(&(options,).to_variant()),
            )?;
            let (handle,) = reply
                .get::<(glib::variant::ObjectPath,)>()
                .ok_or(UNAVAILABLE)?;
            let path = handle.as_str();
            let last = Rc::new(Cell::new(None));
            let events = last.clone();
            let _subscription = bus.subscribe_to_signal(
                Some(PORTAL),
                Some(MONITOR),
                Some("Progress"),
                Some(path),
                None,
                gio::DBusSignalFlags::NONE,
                move |signal| {
                    events.set(progress(signal.parameters));
                },
            );
            let result = (|| {
                job.active()?;
                call(
                    path,
                    MONITOR,
                    "Update",
                    Some(&("", VariantDict::new(None)).to_variant()),
                )?;
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(600) {
                    job.active()?;
                    context.iteration(false);
                    match last.take() {
                        Some((0, percent)) => {
                            let _ = job.send.unbounded_send(InstallEvent::Progress(percent));
                        }
                        Some((1, _)) => return Err(EMPTY),
                        Some((2, _)) => return Ok(InstallEvent::Reopen(version.to_owned())),
                        Some(_) => return Err(UNAVAILABLE),
                        None => std::thread::sleep(Duration::from_millis(100)),
                    }
                }
                Err(UNAVAILABLE)
            })();
            let _ = call(path, MONITOR, "Close", None);
            result
        })
        .map_err(|_| UNAVAILABLE)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_flatpak_status_and_progress() {
        for status in 0..=3u32 {
            let fields = VariantDict::new(None);
            fields.insert("status", status);
            fields.insert("progress", 63u32);
            assert_eq!(progress(&(fields,).to_variant()), Some((status, Some(63))));
        }
        assert_eq!(progress(&(VariantDict::new(None),).to_variant()), None);
    }
}
