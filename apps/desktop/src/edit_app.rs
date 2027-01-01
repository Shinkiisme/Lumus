// The desktop window's side of an edit: from what is on screen, back to the screen and the files.
use super::*;

impl App {
    pub(in crate::ui) fn book(&self) -> Book {
        Book {
            now: self.now,
            classes: self.portal.classes.clone(),
            ended: self.ended.clone(),
            changes: self.changes.clone(),
            exams: self.exams.copy(),
            marks: self.marks.clone(),
            completed: self.completed.clone(),
            tasks: self.personal.clone(),
            items: (self.items.iter())
                .filter(|i| i.site != crate::agenda::PERSONAL)
                .cloned()
                .collect(),
            prefs: self.alerts.prefs.clone(),
            taken: Err(subjects::NO_LIST),
            here: None,
        }
    }
    pub(in crate::ui) fn apply_edits(
        &mut self,
        edits: &[Edit],
        before: Option<&Baseline>,
    ) -> Result<Undo> {
        let preview = self.preview;
        self.edit_book(|book| match before {
            Some(old) if !preview && !old.matches(&Book::read(book.now)?) => Err(GONE),
            Some(old) => book.apply_checked(old, edits),
            None => book.apply(edits),
        })
    }
    pub(in crate::ui) fn undo_edits(&mut self, undo: &Undo) -> Result<()> {
        self.edit_book(|book| {
            book.undo(undo);
            Ok(())
        })
    }
    fn edit_book<T>(&mut self, change: impl FnOnce(&mut Book) -> Result<T>) -> Result<T> {
        let mut old = self.book();
        let guard = if self.preview {
            None
        } else {
            // Another window or the background check may have changed the tasks.
            let guard = personal::lock()?;
            old.tasks = personal::load()?;
            Some(guard)
        };
        let mut new = old.clone();
        let result = change(&mut new)?;
        if !self.preview {
            new.write(&old)?;
        }
        drop(guard);
        if self.ended != new.ended {
            self.ended = new.ended;
            // Google Calendar and the exam list follow at the next tick.
            self.google_checked = None;
            self.exams.expire();
        }
        self.changes = new.changes;
        *self.exams.choices_mut() = std::mem::take(new.exams.choices_mut());
        self.marks = new.marks;
        self.completed = new.completed;
        self.alerts.prefs = new.prefs;
        self.personal = new.tasks;
        if !self.preview {
            self.personal_mtime = personal::modified();
        }
        self.personal_items();
        self.show_forum_exams();
        self.advance_clock(self.now);
        Ok(result)
    }
}
