// Offline E2E only. Keep no student text or identifiers in the trace.
// For a two-course lookup retain the furthest stage reached by either branch.
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Stage {
    Intent,
    Parse,
    Kind,
    Date,
    Time,
    Course,
    Group,
    Lab,
    Identifier,
    Lexical,
    Ranked,
    Retry,
    Semantic,
}

thread_local! {
    static TRACE: RefCell<Option<Vec<Stage>>> = const { RefCell::new(None) };
}

pub(in crate::intelligence) fn begin(n: usize) {
    TRACE.replace(Some(vec![Stage::Intent; n]));
}

pub(super) fn mark(index: usize, stage: Stage) {
    TRACE.with_borrow_mut(|state| {
        if let Some(rows) = state {
            rows[index] = rows[index].max(stage);
        }
    });
}

pub(super) fn parsed() {
    TRACE.with_borrow_mut(|state| {
        if let Some(rows) = state {
            rows.fill(Stage::Parse);
        }
    });
}

pub(in crate::intelligence) fn finish() -> Vec<String> {
    TRACE
        .take()
        .unwrap()
        .iter()
        .map(|v| format!("{v:?}"))
        .collect()
}
