// Notices the user pinned. The recent list keeps only the last few, so a pinned notice is
// stored on its own and stays on this machine until it is unpinned.
use super::*;
use crate::reminders::Notice;

const MAX: usize = 50;

#[derive(Clone, Debug)]
pub(super) enum Action {
    // Pin or unpin the n-th notice of the recent list.
    Recent(usize),
    // Unpin the n-th pinned notice.
    Unpin(usize),
    // Pin or unpin the notice open in the reader.
    Reading,
    Undo,
    DismissError,
    Show(bool),
}
pub(super) struct State {
    list: Vec<Notice>,
    pub show: bool,
    pub error: Option<String>,
    pub undo: Option<Notice>,
}
impl State {
    pub(super) fn new(preview: bool) -> Self {
        Self {
            list: if preview {
                preview::pinned()
            } else {
                reminders::pinned()
            },
            show: false,
            error: None,
            undo: None,
        }
    }
    pub(super) fn list(&self) -> &[Notice] {
        &self.list
    }
    pub(super) fn has(&self, notice: &Notice) -> bool {
        self.list.contains(notice)
    }
}

impl App {
    pub(super) fn pin_action(&mut self, action: Action) -> Task<Msg> {
        let notice = match action {
            Action::Show(on) => {
                self.pins.show = on;
                self.pins.undo = None;
                self.pins.error = None;
                self.alerts.editing = false;
                self.page = Page::Inbox;
                self.suggestion = None;
                self.picker = None;
                self.enter_page();
                return widget::operation::snap_to(
                    "book",
                    widget::operation::RelativeOffset::START,
                );
            }
            Action::Undo => {
                if let Some(notice) = self.pins.undo.take()
                    && !self.pins.has(&notice)
                {
                    self.toggle_pin(notice);
                    self.pins.undo = None;
                }
                return Task::none();
            }
            Action::DismissError => {
                self.pins.error = None;
                return Task::none();
            }
            Action::Recent(n) => self.notices.get(n).cloned(),
            Action::Unpin(n) => self.pins.list.get(n).cloned(),
            Action::Reading => self.open_notice().cloned(),
        };
        if let Some(notice) = notice {
            self.toggle_pin(notice)
        }
        Task::none()
    }
    fn toggle_pin(&mut self, notice: Notice) {
        let mut next = self.pins.list.clone();
        let removed = if let Some(i) = next.iter().position(|n| self.members(&notice).contains(n)) {
            let removed = next.remove(i);
            next.retain(|n| !self.members(&notice).contains(n));
            Some(removed)
        } else if next.len() >= MAX {
            self.pins.error = Some(format!(
                "Chỉ ghim được tối đa {MAX} thông báo. Hãy bỏ ghim bớt."
            ));
            return;
        } else {
            next.push(notice);
            // Newest first, like the recent list.
            reminders::newest_first(&mut next);
            None
        };
        if !self.preview
            && let Err(error) = reminders::save_pinned(&next)
        {
            self.pins.error = Some(error.into());
            return;
        }
        self.pins.error = None;
        self.pins.undo = removed;
        self.pins.list = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let (mut app, _) = App::new(true);
        app.pins.list.clear();
        app.notices = preview::notices();
        app
    }

    #[test]
    fn a_pinned_notice_outlives_the_recent_list_until_it_is_unpinned() {
        let mut app = app();
        let _ = app.pin_action(Action::Recent(1));
        let _ = app.pin_action(Action::Recent(0));
        // Newest first, whatever the order of pinning.
        let times: Vec<_> = app.pins.list().iter().map(|n| n.0).collect();
        assert!(times[0] > times[1]);
        let kept = app.notices[0].clone();
        app.notices.clear();
        assert!(app.pins.has(&kept) && app.pins.list().len() == 2);
        let _ = app.pin_action(Action::Unpin(0));
        assert!(!app.pins.has(&kept) && app.pins.list().len() == 1);
    }

    #[test]
    fn the_reader_and_the_recent_list_toggle_the_same_pin() {
        let mut app = app();
        app.reading = Some(app.notices[0].clone());
        let _ = app.pin_action(Action::Reading);
        assert!(app.pins.has(&app.notices[0]));
        let _ = app.pin_action(Action::Recent(0));
        assert!(app.pins.list().is_empty());
    }

    #[test]
    fn pinning_stops_at_the_limit_and_says_so() {
        let mut app = app();
        app.notices = (0..=MAX as i64)
            .map(|at| (at, "Bài tập mới".into(), "Lab".into(), "".into(), "".into()))
            .collect();
        for n in 0..=MAX {
            let _ = app.pin_action(Action::Recent(n));
        }
        assert_eq!(app.pins.list().len(), MAX);
        assert!(app.pins.error.is_some());
        assert!(app.error.is_none());
    }
}

#[test]
fn pinned_only_link_opens() {
    let mut app = App::new(true).0;
    app.notices.clear();
    app.pins.list[0].3 = "https://www.fit.hcmus.edu.vn/news/123".into();
    let link = platform::notice_id(&app.pins.list[0]);
    app.show(&link);
    assert_eq!(app.open_notice(), Some(&app.pins.list[0]));
}
