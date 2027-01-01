// Đóm for the Android screens: the shared engine behind a lock, and its drawing as plain data.
use crate::dom::{Dom, Eyes, Mood, Mouth, Paint, Part, Perch, SHAPES};
use std::sync::{Mutex, MutexGuard};

#[derive(Clone, Copy, uniffi::Enum)]
pub enum DomMood {
    Day,
    Hurry,
    Class,
    Over,
    Late,
}
#[derive(Clone, Copy, PartialEq, Debug, uniffi::Enum)]
pub enum DomPart {
    Glow,
    LeftWing,
    RightWing,
    Feelers,
    LeftLeg,
    RightLeg,
    Body,
    Mark,
    EyesOpen,
    EyesBig,
    EyesClosed,
    EyesCrossed,
    EyesDazed,
    MouthFlat,
    MouthRound,
    MouthWide,
    MouthWavy,
}
fn part(of: Part) -> DomPart {
    match of {
        Part::Glow => DomPart::Glow,
        Part::LeftWing => DomPart::LeftWing,
        Part::RightWing => DomPart::RightWing,
        Part::Feelers => DomPart::Feelers,
        Part::LeftLeg => DomPart::LeftLeg,
        Part::RightLeg => DomPart::RightLeg,
        Part::Body => DomPart::Body,
        Part::Mark => DomPart::Mark,
        Part::Eyes(Eyes::Open) => DomPart::EyesOpen,
        Part::Eyes(Eyes::Big) => DomPart::EyesBig,
        Part::Eyes(Eyes::Closed) => DomPart::EyesClosed,
        Part::Eyes(Eyes::Crossed) => DomPart::EyesCrossed,
        Part::Eyes(Eyes::Dazed) => DomPart::EyesDazed,
        Part::Mouth(Mouth::Flat) => DomPart::MouthFlat,
        Part::Mouth(Mouth::Round) => DomPart::MouthRound,
        Part::Mouth(Mouth::Wide) => DomPart::MouthWide,
        Part::Mouth(Mouth::Wavy) => DomPart::MouthWavy,
    }
}

/// One path of the drawing, back to front, in a box of 120 units with the feet at (60, 112).
#[derive(uniffi::Record)]
pub struct DomShape {
    pub part: DomPart,
    pub path: String,
    pub color: u32,
    pub alpha: f32,
    /// Width of the stroke; 0 fills the path.
    pub stroke: f32,
}
#[uniffi::export]
pub fn dom_shapes() -> Vec<DomShape> {
    SHAPES
        .iter()
        .map(|s| {
            let (color, alpha, stroke) = match s.paint {
                Paint::Fill(color, alpha) => (color, alpha, 0.),
                Paint::Stroke(color, alpha, width) => (color, alpha, width),
            };
            DomShape {
                part: part(s.part),
                path: s.path.into(),
                color,
                alpha,
                stroke,
            }
        })
        .collect()
}

#[derive(uniffi::Record)]
pub struct DomPlace {
    pub left: f32,
    pub right: f32,
    pub top: f32,
}
impl From<DomPlace> for Perch {
    fn from(p: DomPlace) -> Self {
        Perch {
            left: p.left,
            right: p.right,
            top: p.top,
        }
    }
}
#[derive(uniffi::Record)]
pub struct DomPoint {
    pub x: f32,
    pub y: f32,
}

/// One frame. See `Pose` in the shared engine.
#[derive(uniffi::Record)]
pub struct DomFrame {
    /// Seconds until the next frame is worth drawing, 0 for the very next, none to rest.
    pub wait: Option<f32>,
    pub visible: bool,
    /// Sitting on the thread of the bottom bar.
    pub riding: bool,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub pivot: f32,
    pub wide: f32,
    pub tall: f32,
    pub wing: f32,
    pub leg: f32,
    pub feeler: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub eyes: DomPart,
    pub mouth: DomPart,
    /// The body's colour while it holds its breath.
    pub flush: Option<u32>,
    pub glow: f32,
    pub asleep: bool,
    pub says: Option<String>,
    pub snack: Option<DomPoint>,
    pub snack_size: f32,
    /// How far the marker's line hangs down and where, as a share of its length.
    pub bend: f32,
    pub bend_at: f32,
}
#[derive(uniffi::Record)]
pub struct DomBubble {
    pub x: f32,
    pub y: f32,
    pub on_left: bool,
}

#[derive(uniffi::Object)]
pub struct DomEngine(Mutex<Dom>);

impl DomEngine {
    // It is only a drawing, so a poisoned lock is no reason to stop the app.
    fn dom(&self) -> MutexGuard<'_, Dom> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[uniffi::export]
impl DomEngine {
    #[uniffi::constructor]
    pub fn new(seed: u32, on: bool) -> Self {
        Self(Mutex::new(Dom::new(seed, on)))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn scene(
        &self,
        now: f64,
        page: u64,
        width: f32,
        height: f32,
        home: Option<DomPoint>,
        line: Option<DomPlace>,
        mood: DomMood,
        places: Vec<DomPlace>,
    ) {
        let mood = match mood {
            DomMood::Day => Mood::Day,
            DomMood::Hurry => Mood::Hurry,
            DomMood::Class => Mood::Class,
            DomMood::Over => Mood::Over,
            DomMood::Late => Mood::Late,
        };
        self.dom().scene(
            now,
            page,
            (width, height),
            home.map(|p| (p.x, p.y)),
            line.map(Into::into),
            mood,
            places.into_iter().map(Into::into).collect(),
        );
    }
    /// Whether the home of the next scene is the thread of the bottom bar, where it sits small.
    pub fn on_thread(&self, thread: bool) {
        self.dom().on_thread(thread);
    }
    pub fn set_still(&self, still: bool) {
        self.dom().set_still(still);
    }
    pub fn set_on(&self, now: f64, on: bool) {
        self.dom().set_on(now, on);
    }
    pub fn touched(&self, now: f64) {
        self.dom().touched(now);
    }
    pub fn watch(&self, at: Option<DomPoint>) {
        self.dom().watch(at.map(|p| (p.x, p.y)));
    }
    pub fn eat(&self, now: f64, from: Option<DomPoint>, last: bool) {
        self.dom().eat(now, from.map(|p| (p.x, p.y)), last);
    }
    pub fn spit(&self, now: f64, to: Option<DomPoint>) {
        self.dom().spit(now, to.map(|p| (p.x, p.y)));
    }
    pub fn hit(&self, x: f32, y: f32, slop: f32) -> bool {
        self.dom().hit(x, y, slop)
    }
    pub fn press(&self, now: f64, x: f32, y: f32) {
        self.dom().press(now, x, y);
    }
    pub fn drag(&self, now: f64, x: f32, y: f32) {
        self.dom().drag(now, x, y);
    }
    /// True when it was held long enough to change the theme.
    pub fn release(&self, now: f64) -> bool {
        self.dom().release(now).is_some()
    }
    pub fn cancel(&self, now: f64) {
        self.dom().cancel(now);
    }
    pub fn on_line(&self, x: f32, y: f32) -> bool {
        self.dom().on_line(x, y)
    }
    pub fn pull(&self, now: f64, x: f32, down: f32) {
        self.dom().pull(now, x, down);
    }
    /// True when the line was pulled far enough to refresh.
    pub fn let_go(&self, now: f64) -> bool {
        self.dom().let_go(now)
    }
    pub fn bubble(&self, width: f32, height: f32) -> DomBubble {
        let (x, y, on_left) = self.dom().bubble(width, height);
        DomBubble { x, y, on_left }
    }
    pub fn frame(&self, now: f64, dark: bool) -> DomFrame {
        let mut dom = self.dom();
        dom.set_dark(dark);
        let wait = dom.step(now);
        let (p, (bend, bend_at)) = (dom.pose(), dom.line());
        DomFrame {
            wait,
            visible: dom.visible(),
            riding: dom.riding(),
            x: p.x,
            y: p.y,
            angle: p.angle,
            pivot: p.pivot,
            wide: p.wide,
            tall: p.tall,
            wing: p.wing,
            leg: p.leg,
            feeler: p.feeler,
            look_x: p.look_x,
            look_y: p.look_y,
            eyes: part(Part::Eyes(p.eyes)),
            mouth: part(Part::Mouth(p.mouth)),
            flush: (p.heat > 0.).then(|| p.body()),
            glow: p.glow(dark),
            asleep: p.asleep,
            says: p.says.map(Into::into),
            snack: p.snack.map(|(x, y, _)| DomPoint { x, y }),
            snack_size: p.snack.map_or(0., |s| s.2),
            bend,
            bend_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sits_small_on_the_thread_and_lets_taps_through() {
        let dom = DomEngine::new(3, true);
        dom.on_thread(true);
        let place = |x| Some(DomPoint { x, y: 810. });
        dom.scene(1., 1, 412., 800., place(40.), None, DomMood::Day, vec![]);
        let mut now = 1.;
        let mut rest = |dom: &DomEngine| {
            for _ in 0..180 {
                now += 1. / 60.;
                dom.frame(now, false);
            }
            (now, dom.frame(now, false))
        };
        let (at, f) = rest(&dom);
        assert!(f.riding && (f.x, f.y) == (40., 810.) && f.wide < 0.6);
        assert!(!dom.hit(40., 800., 8.));
        // Another tab, then a page with a time marker: back to full size.
        dom.scene(at, 3, 412., 800., place(120.), None, DomMood::Day, vec![]);
        let (at, f) = rest(&dom);
        assert!(f.riding && f.x == 120.);
        dom.on_thread(false);
        let line = DomPlace {
            left: 100.,
            right: 390.,
            top: 200.,
        };
        let home = Some(DomPoint { x: 200., y: 200. });
        dom.scene(at, 6, 412., 800., home, Some(line), DomMood::Day, vec![]);
        let (_, f) = rest(&dom);
        assert!(!f.riding && f.wide > 0.9 && f.y == 200.);
    }

    #[test]
    fn a_frame_names_parts_that_are_in_the_drawing() {
        let dom = DomEngine::new(3, true);
        dom.scene(
            1.,
            1,
            412.,
            892.,
            Some(DomPoint { x: 200., y: 144. }),
            None,
            DomMood::Day,
            vec![],
        );
        let shapes = dom_shapes();
        let mut now = 1.;
        for _ in 0..200 {
            now += 1. / 60.;
            let f = dom.frame(now, false);
            assert!(f.visible);
            for wanted in [f.eyes, f.mouth] {
                assert!(shapes.iter().any(|s| s.part == wanted));
            }
        }
        let f = dom.frame(now, false);
        assert_eq!((f.x, f.y), (200., 144.));
        assert!(f.wait.is_none_or(|w| w > 0.));
    }
}
