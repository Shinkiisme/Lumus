// Đóm, the firefly that stands on the time marker. Pure arithmetic shared by both apps: a page
// tells it where it may stand and what it can land on, `step` moves it, `pose` says how to draw it.
// Distances are logical pixels, times are seconds of any steady clock, and (x, y) is its feet.
use std::collections::VecDeque;

/// Side of the drawing on screen. The shapes use a box of 120 units with the feet at (60, 112).
pub const SIZE: f32 = 58.;
const UNIT: f32 = SIZE / 120.;
// How far in from the edge it looks. A narrow window has a slim margin, and what is written
// beside it must stay readable.
fn rim(width: f32) -> f32 {
    if width < 760. { -10. } else { 2. }
}
// How small it is as the handle of a scrolling page. There its middle is this far above its feet.
const SMALL: f32 = 0.5;
pub const MIDDLE: f32 = 11.;
const GRAVITY: f32 = 2300.;
// Its nose, above the feet: what a finger grabs and where food goes in.
const NOSE: f32 = 22.;
// A gaze this close, in units of the drawing, is not worth another frame.
const NEAR: f32 = 0.3;

const POKED: [&str; 5] = ["hửm?", "nhột", "gì dợ", "ủa?", "đang bận đứng"];
const LIFTED: [&str; 3] = ["áaaa", "cao quá", "bỏ xuống"];
const LANDED: [&str; 2] = ["bịch", "êm"];
const FED: [&str; 3] = ["ực", "ngon", "giòn"];
const MUSING: [&str; 4] = [
    "não đang tải…",
    "quên mất định làm gì",
    "sao mình ở đây",
    "nhìn gì",
];
const LAUNCHED: [&str; 2] = ["yeeeet", "quéo"];
const RESTING: [&str; 3] = ["để yên", "đang sạc", "kệ mình"];

/// What the day looks like, which decides what it does when nobody plays with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mood {
    #[default]
    Day,
    /// A class starts within two minutes.
    Hurry,
    /// In class.
    Class,
    /// The last class of the day is over.
    Over,
    /// Late at night with work of today still open.
    Late,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eyes {
    Open,
    Big,
    Closed,
    Crossed,
    Dazed,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mouth {
    Flat,
    Round,
    Wide,
    Wavy,
}
/// Something with a top edge to land on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Perch {
    pub left: f32,
    pub right: f32,
    pub top: f32,
}
/// Something to do away from home for as long as it lasts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Errand {
    /// Stand on a text field, above its caret.
    Stand(f32, f32),
    /// Fly around something that is loading: its middle and how far to stay from it.
    Circle(f32, f32, (f32, f32)),
}
impl Errand {
    fn start(self) -> (f32, f32) {
        match self {
            Self::Stand(x, y) => (x, y),
            Self::Circle(x, y, far) => (x + far.0, y + MIDDLE),
        }
    }
}
/// What the app has to do when the student lets go of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wish {
    Theme,
}

/// Everything a frame needs. Angles are degrees, scales are factors.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    /// Turns around the point `pivot` below the feet (negative is above).
    pub angle: f32,
    pub pivot: f32,
    pub wide: f32,
    pub tall: f32,
    pub wing: f32,
    pub leg: f32,
    pub feeler: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub eyes: Eyes,
    pub mouth: Mouth,
    /// 0 to 1, from yellow towards orange while it holds its breath.
    pub heat: f32,
    pub asleep: bool,
    pub says: Option<&'static str>,
    /// The circle on its way to the mouth or back: centre and scale.
    pub snack: Option<(f32, f32, f32)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Stand,
    Sleep,
    Fly,
    Eat,
    Fall,
    Lie,
    Held,
    Breath,
    Run,
    Faint,
    Hide,
    /// On the thread of a scrolling page, where the page draws it.
    Ride,
    /// Away from home, see `Errand`.
    Away,
    Gone,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Idle,
    Blink,
    Eyes(Eyes),
    Mouth(Mouth),
    Upright,
    Sleep,
    LieDown,
    Rise,
    Settle,
    Home,
    Peek,
    Hold,
    Swallow,
    NextMeal(Then),
    Pant,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    Rest,
    Nap,
    Eat,
    Ride,
    Edge,
    Errand,
    Leave,
}
#[derive(Clone, Copy, Debug)]
struct Flight {
    from: (f32, f32),
    to: (f32, f32),
    at: f32,
    time: f32,
    height: f32,
    then: Then,
}
#[derive(Clone, Copy, Debug)]
struct Snack {
    from: (f32, f32),
    // Where it goes back to; the mouth when it is being eaten.
    to: Option<(f32, f32)>,
    start: f64,
    time: f32,
}
#[derive(Clone, Copy, Debug)]
struct Grab {
    start: (f32, f32),
    at: (f32, f32),
    moved: bool,
    // The last few positions, for the speed of a throw.
    trail: [(f64, f32, f32); 6],
}
// The marker's line, elastic: `bend` pixels down at `at` pixels from its left end.
#[derive(Clone, Copy, Debug, Default)]
struct Cord {
    bend: f32,
    at: f32,
    // Amplitude and start of the swing after it was let go.
    swing: Option<(f32, f64)>,
    pulled: bool,
    // How far down the line was under its feet in the last frame.
    under: f32,
}

#[derive(Debug)]
pub struct Dom {
    now: f64,
    // When it last moved. `now` also follows the pointer, which reports between frames.
    moved: f64,
    seed: u32,
    page: u64,
    size: (f32, f32),
    home: Option<(f32, f32)>,
    errand: Option<Errand>,
    // When it got there.
    there: f64,
    // Whether home is a thread: as the app says, and as the last scene had it.
    thread: (bool, bool),
    line: Option<Perch>,
    perches: Vec<Perch>,
    mood: Mood,
    // It already told about the work left tonight.
    told: bool,
    still: bool,
    dark: bool,
    mode: Mode,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    turn: f32,
    bounces: u8,
    // Springs: value, target and speed.
    angle: (f32, f32, f32),
    squash: (f32, f32, f32),
    grow: (f32, f32),
    pivot: (f32, f32),
    look: (f32, f32),
    pointer: Option<(f32, f32)>,
    walk: Option<f32>,
    hide_x: f32,
    held_since: f64,
    belly: f32,
    eyes: Eyes,
    mouth: Mouth,
    flight: Option<Flight>,
    meals: VecDeque<(f32, f32, bool)>,
    snack: Option<Snack>,
    timers: Vec<(f64, Do)>,
    says: Option<(&'static str, f64)>,
    grab: Option<Grab>,
    cord: Cord,
    pokes: u8,
    poked: f64,
    touched: f64,
}

fn glide(from: f32, to: f32, rate: f32, dt: f32, near: f32) -> f32 {
    let next = from + (to - from) * (rate * dt).min(1.);
    if (to - next).abs() < near { to } else { next }
}

impl Dom {
    pub fn new(seed: u32, on: bool) -> Self {
        Self {
            now: 0.,
            moved: 0.,
            seed: seed | 1,
            page: 0,
            size: (0., 0.),
            home: None,
            errand: None,
            there: 0.,
            thread: (false, false),
            line: None,
            perches: vec![],
            mood: Mood::Day,
            told: false,
            still: false,
            dark: false,
            mode: if on { Mode::Hide } else { Mode::Gone },
            x: 0.,
            y: -60.,
            vx: 0.,
            vy: 0.,
            turn: 0.,
            bounces: 0,
            angle: (0., 0., 0.),
            squash: (1., 1., 0.),
            grow: (1., 1.),
            pivot: (0., 0.),
            look: (0., 0.),
            pointer: None,
            walk: None,
            hide_x: 0.,
            held_since: 0.,
            belly: 0.,
            eyes: Eyes::Open,
            mouth: Mouth::Flat,
            flight: None,
            meals: VecDeque::new(),
            snack: None,
            timers: vec![],
            says: None,
            grab: None,
            cord: Cord::default(),
            pokes: 0,
            poked: 0.,
            touched: 0.,
        }
    }

    // --- what the app tells it ---

    /// The page as it is laid out now. `home` is where it stands, None when there is no free spot;
    /// `line` is the marker's line when it stands on one. The same `page` with a moved home is a
    /// scroll or a resize, and it goes along.
    #[allow(clippy::too_many_arguments)]
    pub fn scene(
        &mut self,
        now: f64,
        page: u64,
        size: (f32, f32),
        home: Option<(f32, f32)>,
        line: Option<Perch>,
        mood: Mood,
        perches: Vec<Perch>,
    ) {
        self.now = self.now.max(now);
        let first = self.page == 0;
        let moved = std::mem::replace(&mut self.page, page) != page;
        let before = std::mem::replace(&mut self.home, home);
        let changed = std::mem::replace(&mut self.mood, mood) != mood;
        let other = std::mem::replace(&mut self.thread.1, self.thread.0) != self.thread.0;
        // A peeking firefly has no perch to follow when the window resizes.
        if self.mode == Mode::Hide && self.size != size {
            if self.hide_x > self.size.0 / 2. {
                let by = size.0 - rim(size.0) - (self.size.0 - rim(self.size.0));
                self.x += by;
                self.hide_x += by;
            }
            self.y = (self.y * size.1 / self.size.1.max(1.)).clamp(0., size.1.max(0.));
        }
        (self.size, self.line, self.perches) = (size, line, perches);
        if changed {
            self.told = false;
        }
        if self.mode == Mode::Gone {
            return;
        }
        if first {
            // Comes in from above, or from the edge when it has nowhere to stand.
            self.touched = self.now;
            (self.x, self.y) = (size.0 * 0.4, -30.);
            return self.go_home(Then::Rest);
        }
        if moved || other || before.is_some() != home.is_some() {
            if !self.away()
                && !matches!(self.mode, Mode::Held | Mode::Fall | Mode::Hide | Mode::Fly)
                || (self.mode == Mode::Hide && before.is_none())
                || (self.mode == Mode::Fly && self.meals.is_empty() && !self.away())
            {
                self.go_home(Then::Rest);
            }
            return;
        }
        if let (Some(old), Some(new)) = (before, home) {
            let (dx, dy) = (new.0 - old.0, new.1 - old.1);
            if (dx, dy) != (0., 0.) {
                match self.mode {
                    Mode::Held | Mode::Hide => {}
                    _ if self.away() => {}
                    Mode::Fly | Mode::Eat | Mode::Fall => {
                        if let Some(f) = &mut self.flight {
                            f.to = (f.to.0 + dx, f.to.1 + dy);
                        }
                    }
                    _ => {
                        self.x += dx;
                        self.y += dy;
                        self.walk = self.walk.map(|x| x + dx);
                    }
                }
            }
        }
        if changed
            && matches!(
                self.mode,
                Mode::Stand | Mode::Sleep | Mode::Run | Mode::Faint
            )
        {
            self.stand();
        }
    }
    /// What it has to do now, or that there is nothing left to do.
    pub fn errand(&mut self, now: f64, to: Option<Errand>) {
        self.now = self.now.max(now);
        let before = std::mem::replace(&mut self.errand, to);
        if !self.on() || before == to {
            return;
        }
        let Some(errand) = to else {
            if self.away() {
                self.go_home(Then::Rest);
            }
            return;
        };
        self.touched = self.now;
        match (self.mode, &mut self.flight, errand) {
            (Mode::Fly, Some(f), _) if f.then == Then::Errand => f.to = errand.start(),
            // Along the same field it walks.
            (Mode::Away, _, Errand::Stand(x, y))
                if matches!(before, Some(Errand::Stand(..)))
                    && (self.y - y).abs() < 4.
                    && (self.x - x).abs() < 160. => {}
            (Mode::Away, _, Errand::Circle(..)) if matches!(before, Some(Errand::Circle(..))) => {}
            (Mode::Held | Mode::Breath | Mode::Fall | Mode::Eat, ..) => {}
            _ if self.meals.is_empty() => self.go_home(Then::Rest),
            _ => {}
        }
    }
    /// Whether it is on an errand or on its way there; then it is drawn above everything.
    pub fn away(&self) -> bool {
        self.mode == Mode::Away || self.flight.is_some_and(|f| f.then == Then::Errand)
    }
    /// Whether the home of the next scene is the thread of a scrolling page.
    pub fn on_thread(&mut self, thread: bool) {
        self.thread.0 = thread;
    }
    /// Whether it sits on a thread now.
    pub fn riding(&self) -> bool {
        self.mode == Mode::Ride
    }
    /// On the thread of `page`: where it looks and whether it blinks.
    pub fn rides(&self, page: u64) -> Option<((f32, f32), bool)> {
        (self.riding() && self.page == page).then_some((self.look, self.eyes == Eyes::Closed))
    }
    /// Reduced motion: it stands still and everything it does for the app still works.
    pub fn set_still(&mut self, still: bool) {
        if std::mem::replace(&mut self.still, still) != still && self.mode != Mode::Gone {
            self.go_home(Then::Rest);
        }
    }
    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
    }
    pub fn set_on(&mut self, now: f64, on: bool) {
        self.now = self.now.max(now);
        if on == self.on() {
            return;
        }
        if on {
            (self.x, self.y) = (self.size.0 * 0.5, -30.);
            self.touched = self.now;
            self.go_home(Then::Rest);
        } else {
            self.say("ơ", 1.5);
            self.meals.clear();
            let down = (self.x, self.size.1 + 80.);
            self.fly(down, Mouth::Round, Then::Leave);
        }
    }
    pub fn on(&self) -> bool {
        self.mode != Mode::Gone && self.flight.is_none_or(|f| f.then != Then::Leave)
    }
    /// Any press anywhere in the app keeps it awake.
    pub fn touched(&mut self, now: f64) {
        self.now = self.now.max(now);
        self.touched = self.now;
    }
    /// Where the pointer is, for its eyes.
    pub fn watch(&mut self, pointer: Option<(f32, f32)>) {
        self.pointer = pointer;
    }

    // --- work handed in ---

    /// A circle at `from` was ticked: it flies there and eats it. `last` is the last one of today.
    pub fn eat(&mut self, now: f64, from: Option<(f32, f32)>, last: bool) {
        self.touched(now);
        match self.mode {
            Mode::Gone => {}
            Mode::Held | Mode::Breath | Mode::Hide | Mode::Fall => self.swallow(last),
            _ if self.still || from.is_none() => {
                self.swallow(last);
                self.after(1.3, Do::Mouth(Mouth::Flat));
            }
            _ => {
                let (x, y) = from.unwrap();
                self.meals.push_back((x, y, last));
                if self.meals.len() == 1 {
                    self.next_meal(Then::Rest);
                }
            }
        }
    }
    /// The tick was undone: it gives the circle back.
    pub fn spit(&mut self, now: f64, to: Option<(f32, f32)>) {
        self.touched(now);
        if self.mode == Mode::Gone {
            return;
        }
        self.belly = (self.belly - 1.).max(0.);
        self.say("ợ", 1.1);
        if self.still {
            return;
        }
        self.squash.0 = 1.3;
        self.mouth = Mouth::Wide;
        self.after(0.42, Do::Mouth(Mouth::Flat));
        if to.is_some() {
            self.snack = Some(Snack {
                from: self.nose(),
                to,
                start: self.now,
                time: 0.52,
            });
        }
    }

    // --- hands ---

    /// Whether a press here is meant for it. It lets clicks through while it moves by itself.
    pub fn hit(&self, x: f32, y: f32, slop: f32) -> bool {
        if matches!(
            self.mode,
            Mode::Gone | Mode::Fly | Mode::Eat | Mode::Ride | Mode::Away
        ) {
            return false;
        }
        let (nx, ny) = self.nose();
        let reach = SIZE * 0.5 * self.grow.0.max(1.) + slop;
        (x - nx).hypot(y - ny) <= reach
    }
    pub fn press(&mut self, now: f64, x: f32, y: f32) {
        self.touched(now);
        self.grab = Some(Grab {
            start: (x, y),
            at: (x, y),
            moved: false,
            trail: [(self.now, x, y); 6],
        });
        if matches!(self.mode, Mode::Stand | Mode::Sleep | Mode::Run) {
            self.after(0.43, Do::Hold);
        }
    }
    pub fn drag(&mut self, now: f64, x: f32, y: f32) {
        self.now = self.now.max(now);
        let Some(mut grab) = self.grab else {
            return;
        };
        grab.at = (x, y);
        grab.trail.rotate_left(1);
        grab.trail[5] = (self.now, x, y);
        let far = (x - grab.start.0).hypot(y - grab.start.1) > 7.;
        let lift = far && !grab.moved && !self.still;
        grab.moved |= lift;
        self.grab = Some(grab);
        if lift {
            self.meals.clear();
            self.enter(Mode::Held);
            self.grow.1 = 1.;
            self.pivot.1 = -50.;
            self.angle.1 = 0.;
            self.eyes = Eyes::Big;
            self.mouth = Mouth::Round;
            self.say_one(&LIFTED, 1.2);
        }
    }
    pub fn release(&mut self, now: f64) -> Option<Wish> {
        self.now = self.now.max(now);
        let grab = self.grab.take()?;
        self.timers.retain(|t| t.1 != Do::Hold);
        if grab.moved {
            let last = grab.trail[5];
            let first = grab
                .trail
                .into_iter()
                .find(|t| self.now - t.0 < 0.13)
                .unwrap_or(last);
            let time = ((last.0 - first.0) as f32).max(0.);
            let speed = |a: f32, b: f32| if time > 0. { (b - a) / time } else { 0. };
            let vx = speed(first.1, last.1).clamp(-2400., 2400.);
            let vy = speed(first.2, last.2).clamp(-1700., 1700.);
            self.fall(vx, vy, (vx * 0.3).clamp(-540., 540.));
            return None;
        }
        if self.mode != Mode::Breath {
            self.poke();
            return None;
        }
        let long = self.now - self.held_since > 0.62;
        self.grow.1 = 1.;
        self.squash.2 = 6.;
        self.stand();
        if !long {
            self.say("phù", 1.2);
            return None;
        }
        self.say(
            if self.dark {
                "mở đèn"
            } else {
                "tắt đèn"
            },
            1.5,
        );
        Some(Wish::Theme)
    }
    /// The press was taken away, by a scroll or the system.
    pub fn cancel(&mut self, now: f64) {
        let Some(grab) = self.grab.take() else {
            return;
        };
        self.now = self.now.max(now);
        self.timers.retain(|t| t.1 != Do::Hold);
        if grab.moved {
            self.fall(0., 0., 0.);
        } else if self.mode == Mode::Breath {
            self.grow.1 = 1.;
            self.stand();
        }
    }
    fn poke(&mut self) {
        match self.mode {
            Mode::Gone | Mode::Ride | Mode::Away => {}
            Mode::Hide if self.home.is_some() => {
                self.say("hehe", 1.5);
                self.go_home(Then::Rest);
            }
            Mode::Hide => self.say_one(&POKED, 1.5),
            Mode::Sleep => {
                self.pokes = 0;
                self.enter(Mode::Stand);
                self.squash = (1.22, 1., 0.);
                self.eyes = Eyes::Big;
                let class = self.mood == Mood::Class;
                self.say(if class { "đang nghe mà" } else { "hả" }, 1.5);
                self.after(0.9, Do::Settle);
            }
            Mode::Fall | Mode::Fly | Mode::Eat | Mode::Held | Mode::Breath => {
                self.say("từ từ", 1.5);
            }
            Mode::Faint => {
                self.press_down();
                if self.mood == Mood::Over {
                    self.say_one(&RESTING, 1.5);
                } else {
                    self.say("…", 1.5);
                }
            }
            Mode::Run => {
                self.press_down();
                self.say("né ra", 1.5);
            }
            Mode::Stand | Mode::Lie => {
                self.press_down();
                let again = self.now - self.poked < 1.1;
                self.pokes = if again { self.pokes + 1 } else { 1 };
                self.poked = self.now;
                if self.pokes >= 5 {
                    self.pokes = 0;
                    return self.lie_down("xỉu", Some(2.5));
                }
                if self.pokes == 4 {
                    self.say("chọc nữa là xỉu á", 1.5);
                } else {
                    self.say_one(&POKED, 1.5);
                }
                self.eyes = Eyes::Big;
                self.after(0.42, Do::Eyes(Eyes::Open));
            }
        }
    }
    fn press_down(&mut self) {
        if !self.still {
            self.squash.0 = 0.64;
            self.squash.2 = 0.;
        }
    }

    // --- the marker's line ---

    /// Whether a press here takes hold of the line.
    pub fn on_line(&self, x: f32, y: f32) -> bool {
        self.line
            .is_some_and(|l| x > l.left - 4. && x < l.right + 4. && (y - l.top).abs() < 12.)
    }
    /// Pulls the line at `x`, `down` pixels from where the press began.
    pub fn pull(&mut self, now: f64, x: f32, down: f32) {
        self.touched(now);
        let Some(line) = self.line else {
            return;
        };
        self.cord = Cord {
            bend: if down > 0. {
                92. * (1. - (-down / 92.).exp())
            } else {
                down * 0.25
            },
            at: (x - line.left).clamp(8., (line.right - line.left - 8.).max(8.)),
            swing: None,
            pulled: true,
            under: self.cord.under,
        };
    }
    /// Lets go of the line. True when it was pulled far enough to ask for a refresh.
    pub fn let_go(&mut self, now: f64) -> bool {
        self.now = self.now.max(now);
        if !std::mem::take(&mut self.cord.pulled) {
            return false;
        }
        let bend = self.cord.bend;
        let resting = self.mode == Mode::Faint && self.mood == Mood::Over || self.lies_on_line();
        self.twang(bend, self.cord.at);
        if bend < 16. {
            return false;
        }
        if !self.still && (resting || matches!(self.mode, Mode::Stand | Mode::Sleep | Mode::Run)) {
            self.eyes = Eyes::Big;
            self.mouth = Mouth::Round;
            self.say_one(&LAUNCHED, 1.2);
            let side = self.between(-90., 90.);
            let turn = if self.between(0., 1.) < 0.5 {
                620.
            } else {
                -620.
            };
            // At least high enough to clear the line it starts below.
            self.fall(side, -(bend * 15.).max(330.), turn);
        }
        true
    }
    fn twang(&mut self, bend: f32, at: f32) {
        self.cord.at = at;
        self.cord.swing = (!self.still).then_some((bend, self.now));
        self.cord.bend = if self.still { 0. } else { bend };
    }
    /// How far the line hangs down and where, as a share of its length.
    pub fn line(&self) -> (f32, f32) {
        let long = self.line.map_or(1., |l| (l.right - l.left).max(1.));
        (self.cord.bend, (self.cord.at / long).clamp(0., 1.))
    }
    // How far the bent line hangs down under `x`.
    fn sag(&self, x: f32) -> f32 {
        let (Some(line), true) = (self.line, self.cord.bend != 0.) else {
            return 0.;
        };
        let (long, x) = (line.right - line.left, x - line.left);
        if x <= 0. || x >= long {
            return 0.;
        }
        let (mut low, mut high) = (0f32, 1f32);
        for _ in 0..14 {
            let t = (low + high) / 2.;
            if 2. * t * (1. - t) * self.cord.at + t * t * long < x {
                low = t;
            } else {
                high = t;
            }
        }
        4. * low * (1. - low) * self.cord.bend
    }
    fn lies_on_line(&self) -> bool {
        self.mode == Mode::Lie
            && self.line.is_some_and(|l| {
                self.x > l.left && self.x < l.right && (self.y - l.top - self.cord.under).abs() < 1.
            })
    }

    // --- what it decides by itself ---

    fn between(&mut self, low: f32, high: f32) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        low + (high - low) * (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }
    fn say_one(&mut self, words: &[&'static str], time: f32) {
        let n = self.between(0., words.len() as f32) as usize;
        self.say(words[n.min(words.len() - 1)], time);
    }
    fn say(&mut self, words: &'static str, time: f32) {
        self.says = Some((words, self.now + f64::from(time)));
    }
    fn after(&mut self, time: f32, what: Do) {
        self.timers.push((self.now + f64::from(time), what));
    }
    fn enter(&mut self, mode: Mode) {
        self.timers.clear();
        self.flight = None;
        self.walk = None;
        if mode != Mode::Eat {
            self.snack = None;
        }
        self.mode = mode;
    }
    fn face(&mut self, eyes: Eyes, mouth: Mouth) {
        (self.eyes, self.mouth) = (eyes, mouth);
    }
    fn stand(&mut self) {
        self.enter(Mode::Stand);
        (self.angle.1, self.squash.1, self.grow.1, self.pivot.1) = (0., 1., 1., 0.);
        self.face(Eyes::Open, Mouth::Flat);
        if self.still {
            return;
        }
        match self.mood {
            Mood::Hurry => self.run(),
            Mood::Over => self.after(0.6, Do::LieDown),
            Mood::Late if !std::mem::replace(&mut self.told, true) => {
                self.say("còn bài kìa", 2.6);
                self.idle();
            }
            _ => self.idle(),
        }
    }
    fn idle(&mut self) {
        if self.still {
            return;
        }
        if self.mood == Mood::Class {
            return self.after(1.5, Do::Sleep);
        }
        let (next, blink) = (self.between(20., 40.), self.between(4., 9.));
        self.after(next, Do::Idle);
        self.after(blink, Do::Blink);
    }
    fn run(&mut self) {
        self.enter(Mode::Run);
        self.face(Eyes::Open, Mouth::Wavy);
        self.say("trễ trễ trễ", 2.6);
        self.after(5., Do::Pant);
    }
    fn lie_down(&mut self, words: &'static str, time: Option<f32>) {
        self.enter(Mode::Faint);
        if self.still {
            self.face(Eyes::Crossed, Mouth::Wavy);
        } else {
            self.pivot.1 = -22.5;
            self.angle.1 = self.angle.0
                + if self.between(0., 1.) < 0.5 {
                    180.
                } else {
                    -180.
                };
            self.face(Eyes::Crossed, Mouth::Wavy);
        }
        self.say(words, 1.5);
        match time {
            Some(time) => self.after(time, Do::Rise),
            // Only resting, so its eyes stay open.
            None => self.face(Eyes::Open, Mouth::Flat),
        }
    }
    fn go_home(&mut self, then: Then) {
        if let Some(errand) = self.errand.filter(|_| !self.still) {
            self.fly(errand.start(), Mouth::Flat, Then::Errand);
            if self.mode == Mode::Fly {
                self.grow.1 = SMALL;
            }
            return;
        }
        let riding = self.away()
            || self.mode == Mode::Ride
            || self.flight.is_some_and(|f| f.then == Then::Ride);
        match self.home {
            Some(home) if self.thread.1 => {
                self.fly(home, Mouth::Flat, Then::Ride);
                if self.mode == Mode::Fly {
                    self.grow.1 = SMALL;
                }
            }
            Some(home) => self.fly(home, Mouth::Flat, then),
            None if riding => {
                let edge = (self.size.0 - rim(self.size.0), self.size.1 * 0.62);
                self.fly(edge, Mouth::Flat, Then::Edge);
            }
            None => {
                // Nowhere to stand: it only looks in from the right edge.
                self.enter(Mode::Hide);
                self.y = self.size.1 * 0.62;
                (self.x, self.hide_x) = (self.size.0 + 70., self.size.0 + 70.);
                self.angle = (0., 0., 0.);
                self.pivot = (0., 0.);
                (self.squash, self.grow) = ((1., 1., 0.), (1., 1.));
                self.peek();
            }
        }
    }
    fn peek(&mut self) {
        let side = if self.hide_x < 0. { -1. } else { 1. };
        let rim = rim(self.size.0);
        self.hide_x = if side < 0. { rim } else { self.size.0 - rim };
        self.angle.1 = side * -26.;
        self.face(Eyes::Open, Mouth::Flat);
        if self.still {
            (self.x, self.angle.0) = (self.hide_x, self.angle.1);
        }
    }
    fn fly(&mut self, to: (f32, f32), mouth: Mouth, then: Then) {
        self.enter(Mode::Fly);
        self.pivot.1 = -26.;
        (self.grow.1, self.squash.1) = (1., 1.);
        self.face(Eyes::Open, mouth);
        let far = (to.0 - self.x).hypot(to.1 - self.y);
        if self.still || far < 3. {
            (self.x, self.y) = to;
            (self.angle, self.pivot) = ((0., 0., 0.), (0., 0.));
            return self.arrive(then);
        }
        self.flight = Some(Flight {
            from: (self.x, self.y),
            to,
            at: 0.,
            time: (far / 640.).clamp(0.34, 1.15),
            height: (far * 0.24).clamp(12., 84.),
            then,
        });
    }
    fn arrive(&mut self, then: Then) {
        match then {
            Then::Rest => self.stand(),
            Then::Nap => {
                self.stand();
                if !self.still {
                    self.timers.clear();
                    self.after(0.5, Do::Sleep);
                }
            }
            Then::Ride => {
                self.enter(Mode::Ride);
                (self.angle.1, self.squash.1, self.pivot.1) = (0., 1., 0.);
                self.grow = (SMALL, SMALL);
                self.face(Eyes::Open, Mouth::Flat);
                if self.mood == Mood::Late && !std::mem::replace(&mut self.told, true) {
                    self.say("còn bài kìa", 2.6);
                }
                if !self.still {
                    let blink = self.between(4., 9.);
                    self.after(blink, Do::Blink);
                }
            }
            Then::Errand => {
                self.enter(Mode::Away);
                self.there = self.now;
                (self.angle.1, self.squash.1, self.pivot.1) = (0., 1., 0.);
                self.grow.1 = SMALL;
                self.face(Eyes::Open, Mouth::Flat);
                let blink = self.between(3., 6.);
                self.after(blink, Do::Blink);
            }
            Then::Edge => {
                self.enter(Mode::Hide);
                (self.hide_x, self.pivot.1) = (self.x, 0.);
                self.peek();
            }
            Then::Leave => {
                self.enter(Mode::Gone);
                self.says = None;
            }
            Then::Eat => {
                let Some(&(x, y, _)) = self.meals.front() else {
                    return self.go_home(Then::Rest);
                };
                self.enter(Mode::Eat);
                self.mouth = Mouth::Wide;
                let nose = self.nose();
                let time = 0.17 + (nose.0 - x).hypot(nose.1 - y) * 0.0006;
                self.snack = Some(Snack {
                    from: (x, y),
                    to: None,
                    start: self.now,
                    time,
                });
                self.after(time, Do::Swallow);
            }
        }
    }
    fn next_meal(&mut self, then: Then) {
        match self.meals.front() {
            // Beside the circle, with its mouth on it.
            Some(&(x, y, _)) => self.fly((x + 20., y + 23.), Mouth::Wide, Then::Eat),
            None => self.go_home(then),
        }
    }
    fn swallow(&mut self, last: bool) {
        self.belly = (self.belly + 1.).min(6.);
        if !self.still {
            self.squash.0 = 0.66;
        }
        if last {
            self.say("no quá", 2.4);
        } else {
            self.say_one(&FED, 1.3);
        }
    }
    fn fall(&mut self, vx: f32, vy: f32, turn: f32) {
        self.enter(Mode::Fall);
        (self.vx, self.vy, self.turn, self.bounces) = (vx, vy, turn, 0);
        self.pivot.1 = -26.;
    }
    fn hide(&mut self, side: f32) {
        self.enter(Mode::Hide);
        self.y = self
            .y
            .clamp(150f32.min(self.size.1 * 0.5), (self.size.1 - 30.).max(60.));
        self.hide_x = if side < 0. { -70. } else { self.size.0 + 70. };
        self.x = self.hide_x;
        self.angle = (0., 0., 0.);
        self.pivot.1 = 0.;
        self.after(0.8, Do::Peek);
    }
    fn act(&mut self) {
        match self.between(0., 5.) as u32 {
            0 => {
                self.eyes = Eyes::Dazed;
                self.after(1.3, Do::Eyes(Eyes::Open));
            }
            1 => return self.fall(0., -330., 0.),
            2 => {
                self.angle.1 = if self.between(0., 1.) < 0.5 {
                    -19.
                } else {
                    19.
                };
                self.after(1.2, Do::Upright);
            }
            3 => {
                self.say_one(&MUSING, 2.1);
                self.eyes = Eyes::Dazed;
                self.after(1.6, Do::Eyes(Eyes::Open));
            }
            _ => {
                if let (Some(line), Some(home)) = (self.line, self.home) {
                    let to = home.0 + self.between(-46., 46.);
                    self.walk =
                        Some(to.clamp(line.left + 14., (line.right - 14.).max(line.left + 14.)));
                }
            }
        }
        self.idle();
    }
    fn perform(&mut self, what: Do) {
        match what {
            Do::Idle if self.now - self.touched > 90. => self.perform(Do::Sleep),
            Do::Idle => {
                self.timers.clear();
                self.act();
            }
            Do::Blink => {
                if self.eyes == Eyes::Open {
                    self.eyes = Eyes::Closed;
                    self.after(0.13, Do::Eyes(Eyes::Open));
                }
                let next = self.between(4., 9.);
                self.after(next, Do::Blink);
            }
            Do::Eyes(eyes) => self.eyes = eyes,
            Do::Mouth(mouth) => self.mouth = mouth,
            Do::Upright => {
                self.angle.1 = 0.;
                self.angle.2 += 60.;
            }
            Do::Sleep => {
                self.enter(Mode::Sleep);
                self.squash.1 = 0.86;
                self.angle.1 = 0.;
                self.face(Eyes::Closed, Mouth::Flat);
            }
            Do::LieDown => self.lie_down("phẻ", None),
            Do::Rise => {
                self.enter(Mode::Stand);
                self.angle.1 = 0.;
                self.face(Eyes::Big, Mouth::Wavy);
                self.say("mình là ai", 1.5);
                self.after(1.1, Do::Settle);
            }
            Do::Settle => self.stand(),
            Do::Home => self.go_home(Then::Rest),
            Do::Peek => {
                self.peek();
                self.say("cho vô chưa", 2.6);
            }
            Do::Hold => {
                if self.grab.is_some_and(|g| !g.moved) {
                    self.enter(Mode::Breath);
                    self.held_since = self.now;
                    self.face(Eyes::Closed, Mouth::Flat);
                    self.say("nín thở…", 8.);
                }
            }
            Do::Swallow => {
                let last = self.meals.pop_front().is_some_and(|m| m.2);
                self.snack = None;
                self.swallow(last);
                for (n, mouth) in [
                    Mouth::Flat,
                    Mouth::Round,
                    Mouth::Flat,
                    Mouth::Round,
                    Mouth::Flat,
                ]
                .into_iter()
                .enumerate()
                {
                    self.after(n as f32 * 0.095, Do::Mouth(mouth));
                }
                // Full after the last one of the day, so it goes home to sleep.
                let then = if last && self.meals.is_empty() {
                    Then::Nap
                } else {
                    Then::Rest
                };
                self.after(0.48, Do::NextMeal(then));
            }
            Do::NextMeal(then) => self.next_meal(then),
            Do::Pant => {
                if self.mode == Mode::Run {
                    self.enter(Mode::Stand);
                    (self.angle.1, self.squash.1, self.pivot.1) = (0., 1., 0.);
                    self.face(Eyes::Big, Mouth::Wavy);
                    self.after(10., Do::Pant);
                } else if self.mood == Mood::Hurry {
                    self.run();
                } else {
                    self.stand();
                }
            }
        }
    }

    // --- time ---

    /// Moves it to `now`. Some(0.) asks for another frame, Some(s) to be called again in `s`
    /// seconds, None to rest until something happens.
    pub fn step(&mut self, now: f64) -> Option<f32> {
        self.now = self.now.max(now);
        let dt = ((self.now - self.moved) as f32).clamp(0.001, 0.033);
        self.moved = self.now;
        if self.mode == Mode::Gone {
            self.swing();
            return self.cord.swing.map(|_| 0.);
        }
        // A timer can set others, so the earliest due one is looked up each time.
        for _ in 0..16 {
            let due = (0..self.timers.len())
                .filter(|&n| self.timers[n].0 <= self.now)
                .min_by(|&a, &b| self.timers[a].0.total_cmp(&self.timers[b].0));
            let Some(n) = due else {
                break;
            };
            let what = self.timers.swap_remove(n).1;
            self.perform(what);
        }
        if self.says.is_some_and(|s| s.1 <= self.now) {
            self.says = None;
        }
        if self
            .snack
            .is_some_and(|s| s.to.is_some() && self.now - s.start >= f64::from(s.time))
        {
            self.snack = None;
        }
        self.swing();
        self.travel(dt);
        self.settle(dt);
        self.wait()
    }
    fn swing(&mut self) {
        let Some((bend, start)) = self.cord.swing else {
            return;
        };
        let t = (self.now - start) as f32;
        if t > 0.9 {
            self.cord = Cord {
                under: self.cord.under,
                ..Cord::default()
            };
        } else {
            self.cord.bend = bend * (-6. * t).exp() * (34. * t).cos();
        }
    }
    fn travel(&mut self, dt: f32) {
        let (w, h) = self.size;
        let beat = (self.now % 1000.) as f32;
        match self.mode {
            Mode::Fly => {
                let Some(mut f) = self.flight else {
                    return;
                };
                f.at = (f.at + dt / f.time).min(1.);
                self.flight = Some(f);
                let (u, left) = (f.at, 1. - f.at);
                let e = u * u * (3. - 2. * u);
                let down = if matches!(f.then, Then::Rest | Then::Nap) {
                    self.sag(f.to.0)
                } else {
                    0.
                };
                self.x = f.from.0 + (f.to.0 - f.from.0) * e;
                self.y = f.from.1 + (f.to.1 + down - f.from.1) * e
                    - (std::f32::consts::PI * u).sin() * f.height
                    + (beat * 19.).sin() * 5. * left;
                self.angle.1 = ((f.to.0 - f.from.0) * 0.05).clamp(-15., 15.) * left;
                if f.at >= 1. {
                    (self.x, self.y) = (f.to.0, f.to.1 + down);
                    self.squash.0 = 0.8;
                    self.arrive(f.then);
                }
            }
            Mode::Fall => self.drop(dt, w, h),
            Mode::Held => {
                let Some(grab) = self.grab else {
                    return self.fall(0., 0., 0.);
                };
                let before = self.x;
                self.x += (grab.at.0 - self.x) * (24. * dt).min(1.);
                self.y += (grab.at.1 + 44. - self.y) * (24. * dt).min(1.);
                self.angle.1 = (-(self.x - before) / dt * 0.055).clamp(-62., 62.);
            }
            Mode::Breath => self.grow.1 = 1. + 0.4 * self.breath(),
            Mode::Hide => self.x = glide(self.x, self.hide_x, 7., dt, 0.4),
            Mode::Run => {
                if let Some(home) = self.home {
                    let room = match self.line {
                        Some(l) => home
                            .0
                            .clamp(l.left + 34., (l.right - 34.).max(l.left + 34.)),
                        None => home.0,
                    };
                    self.x = room + (beat * 7.).sin() * 22.;
                    self.y = home.1 + self.sag(self.x);
                    self.angle.1 = (beat * 7.).cos() * 10.;
                }
            }
            Mode::Stand | Mode::Sleep | Mode::Faint => {
                if let Some(to) = self.walk {
                    let left = to - self.x;
                    self.x += left.clamp(-34. * dt, 34. * dt);
                    self.angle.1 = (beat * 16.).sin() * 7.;
                    if left.abs() < 1. {
                        self.walk = None;
                        self.angle.1 = 0.;
                    }
                }
                if let Some(home) = self.home {
                    self.y = home.1 + self.sag(self.x);
                }
            }
            Mode::Lie => {
                if let (true, Some(line)) = (self.lies_on_line(), self.line) {
                    self.y = line.top + self.sag(self.x);
                }
            }
            Mode::Away => match self.errand {
                Some(Errand::Stand(x, y)) => {
                    let left = x - self.x;
                    self.x = glide(self.x, x, 13., dt, 0.4);
                    self.y = y;
                    // It leans into its steps.
                    self.angle.1 = (left * 0.9).clamp(-14., 14.);
                }
                Some(Errand::Circle(x, y, far)) => {
                    let (sin, cos) = ((self.now - self.there) as f32 * 4.2).sin_cos();
                    (self.x, self.y) = (x + far.0 * cos, y + MIDDLE + far.1 * sin);
                    self.angle.1 = -sin * 16.;
                }
                None => {}
            },
            Mode::Eat | Mode::Ride | Mode::Gone => {}
        }
        self.cord.under = self.sag(self.x);
    }
    fn drop(&mut self, dt: f32, w: f32, h: f32) {
        let before = self.y;
        self.vy += GRAVITY * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        self.angle = (self.angle.0 + self.turn * dt, self.angle.0, 0.);
        if self.x < 24. || self.x > w - 24. {
            let side = if self.x < 24. { -1. } else { 1. };
            if self.vx.abs() > 880. {
                return self.hide(side);
            }
            self.x = self.x.clamp(24., (w - 24.).max(24.));
            self.vx *= -0.55;
            self.turn *= -0.6;
            self.squash.0 = 1.2;
        }
        if self.y < 58. && self.vy < 0. {
            self.y = 58.;
            self.vy *= -0.35;
            self.squash.0 = 0.6;
            self.say("cốp", 0.9);
        }
        if self.vy <= 0. {
            return;
        }
        // The highest edge it passed in this step, the line, or the bottom of the window.
        let passed = |p: &Perch, was: f32| {
            (before <= was + 1. || p.top == h)
                && self.y >= p.top
                && self.x > p.left - 6.
                && self.x < p.right + 6.
        };
        let under = |p: &Perch| passed(p, p.top);
        let ground = Perch {
            left: -99.,
            right: w + 99.,
            top: h,
        };
        // The line may hang down, and move while it falls.
        let line = self.line.and_then(|l| {
            let bent = Perch {
                top: l.top + self.sag(self.x),
                ..l
            };
            passed(&bent, l.top + self.cord.under).then_some(bent)
        });
        let Some(floor) = self
            .perches
            .iter()
            .chain([&ground])
            .filter(|p| under(p))
            .chain(&line)
            .min_by(|a, b| a.top.total_cmp(&b.top))
            .copied()
        else {
            return;
        };
        let springy = line == Some(floor);
        let v = self.vy;
        self.y = floor.top;
        if springy && !self.cord.pulled {
            self.twang((v * 0.035).clamp(4., 34.), self.x - floor.left);
        }
        if v > 250. && self.bounces < 20 {
            self.vy = -v * if springy { 0.55 } else { 0.4 };
            self.vx *= 0.7;
            self.turn *= 0.4;
            self.squash.0 = (1. - v / 2600.).clamp(0.45, 0.85);
            if self.bounces == 0 && v > 520. {
                self.say_one(&LANDED, 1.);
            }
            self.bounces += 1;
            return;
        }
        let angle = (self.angle.0 + 180.).rem_euclid(360.) - 180.;
        self.enter(Mode::Lie);
        self.angle = (angle, 0., 0.);
        self.face(Eyes::Open, Mouth::Flat);
        let near = self.home.is_some_and(|c| {
            (self.x - c.0).abs() < 60. && (self.y - self.sag(self.x) - c.1).abs() < 3.
        });
        self.after(if near { 0.35 } else { 1.7 }, Do::Home);
    }
    fn breath(&self) -> f32 {
        if self.mode == Mode::Breath {
            (((self.now - self.held_since) / 0.9) as f32).clamp(0., 1.)
        } else {
            0.
        }
    }
    // The springs behind its shape, tilt and gaze.
    fn settle(&mut self, dt: f32) {
        let (q, to, v) = &mut self.squash;
        *v += ((*to - *q) * 430. - *v * 15.) * dt;
        *q += *v * dt;
        if (*to - *q).abs() < 0.002 && v.abs() < 0.03 {
            (*q, *v) = (*to, 0.);
        }
        if self.mode != Mode::Fall {
            let (a, to, v) = &mut self.angle;
            *v += ((*to - *a) * 170. - *v * 12.) * dt;
            *a += *v * dt;
            if (*to - *a).abs() < 0.1 && v.abs() < 1. {
                (*a, *v) = (*to, 0.);
            }
        }
        // In the air it shrinks or grows along the whole way.
        let rate = self.flight.map_or(14., |f| 4. / f.time);
        self.grow.0 = glide(self.grow.0, self.grow.1, rate, dt, 0.002);
        self.pivot.0 = glide(self.pivot.0, self.pivot.1, 12., dt, 0.1);
        let to = self.gaze();
        self.look.0 = glide(self.look.0, to.0, 7., dt, NEAR);
        self.look.1 = glide(self.look.1, to.1, 7., dt, NEAR);
    }
    fn gaze(&self) -> (f32, f32) {
        if self.still || matches!(self.mode, Mode::Sleep | Mode::Faint) {
            return (0., 0.);
        }
        if self.mood == Mood::Late && self.mode == Mode::Stand {
            return (-4., 6.);
        }
        let Some((px, py)) = self.pointer else {
            return (0., 0.);
        };
        let (dx, dy) = (px - self.x, py - (self.y - 28.));
        let far = dx.hypot(dy).max(1.);
        let k = (far / 90.).min(1.);
        (dx / far * 7. * k, dy / far * 5. * k)
    }
    /// What `step` answered last, without moving anything.
    pub fn wait(&self) -> Option<f32> {
        let gaze = self.gaze();
        let busy = matches!(
            self.mode,
            Mode::Fly | Mode::Fall | Mode::Held | Mode::Breath | Mode::Run
        ) || self.walk.is_some()
            || self.snack.is_some()
            || self.cord.swing.is_some()
            || (self.squash.0, self.squash.2) != (self.squash.1, 0.)
            || (self.angle.0, self.angle.2) != (self.angle.1, 0.)
            || self.grow.0 != self.grow.1
            || self.pivot.0 != self.pivot.1
            || (self.look.0 - gaze.0).abs() > NEAR
            || (self.look.1 - gaze.1).abs() > NEAR
            || (self.mode == Mode::Hide && self.x != self.hide_x)
            || self.mode == Mode::Away
                && match self.errand {
                    Some(Errand::Stand(x, _)) => self.x != x,
                    Some(Errand::Circle(..)) => true,
                    None => false,
                };
        if busy {
            return Some(0.);
        }
        self.timers
            .iter()
            .map(|t| t.0)
            .chain(self.says.map(|s| s.1))
            .min_by(f64::total_cmp)
            .map(|at| ((at - self.now) as f32).max(0.001))
    }

    // --- how it looks ---

    fn turned(&self, up: f32) -> (f32, f32) {
        let (sin, cos) = self.angle.0.to_radians().sin_cos();
        let (pivot, rise) = (self.pivot.0, -up - self.pivot.0);
        (self.x - rise * sin, self.y + pivot + rise * cos)
    }
    fn nose(&self) -> (f32, f32) {
        self.turned(NOSE * self.grow.0)
    }
    pub fn visible(&self) -> bool {
        self.mode != Mode::Gone
    }
    pub fn pose(&self) -> Pose {
        let beat = (self.now % 1000.) as f32;
        let flap = matches!(
            self.mode,
            Mode::Fly | Mode::Eat | Mode::Fall | Mode::Held | Mode::Run
        ) || self.mode == Mode::Away && matches!(self.errand, Some(Errand::Circle(..)));
        let kick = if self.mode == Mode::Held {
            (beat * 20.).sin() * 24.
        } else if self.mode == Mode::Run || self.walk.is_some() {
            (beat * 26.).sin() * 22.
        } else {
            0.
        };
        let q = self.squash.0.clamp(0.4, 1.6);
        let grow = self.grow.0;
        let breath = self.breath();
        Pose {
            // Shakes a little when it cannot hold any longer.
            x: self.x + (beat * 90.).sin() * breath * 1.2,
            y: self.y,
            angle: self.angle.0,
            pivot: self.pivot.0,
            wide: (1. + (1. - q) * 0.7) * (1. + 0.09 * self.belly) * grow,
            tall: q * (1. + 0.045 * self.belly) * grow,
            wing: if flap { (beat * 46.).sin() * 26. } else { 0. },
            leg: kick,
            feeler: (-self.angle.2 * 0.05).clamp(-16., 16.),
            look_x: self.look.0,
            look_y: self.look.1,
            eyes: self.eyes,
            mouth: self.mouth,
            heat: breath,
            asleep: self.mode == Mode::Sleep,
            says: self.says.map(|s| s.0),
            snack: self.snack.map(|s| {
                let u = (((self.now - s.start) / f64::from(s.time)) as f32).clamp(0., 1.);
                let nose = self.nose();
                match s.to {
                    None => {
                        let e = u * u;
                        (
                            s.from.0 + (nose.0 - s.from.0) * e,
                            s.from.1 + (nose.1 - s.from.1) * e,
                            1. - 0.7 * e,
                        )
                    }
                    Some(to) => {
                        let e = 1. - (1. - u) * (1. - u);
                        (
                            s.from.0 + (to.0 - s.from.0) * e,
                            s.from.1 + (to.1 - s.from.1) * e
                                - (std::f32::consts::PI * e).sin() * 60.,
                            0.3 + 0.7 * e,
                        )
                    }
                }
            }),
        }
    }
    /// Top left corner of a speech bubble of this size, and whether it hangs on the left side.
    pub fn bubble(&self, width: f32, height: f32) -> (f32, f32, bool) {
        // On the bar at the top it hangs below the feet: the buttons are right beside it.
        if self.y < 72. {
            let x = (self.x - 10.).clamp(8., (self.size.0 - width - 8.).max(8.));
            return (x, self.y + 10., false);
        }
        let reach = 34. * self.grow.0;
        let right = self.x + reach;
        let left = right + width > self.size.0 - 8.;
        (
            if left {
                (self.x - reach - width).max(8.)
            } else {
                right.max(8.)
            },
            (self.y - 44. * self.grow.0).clamp(6., (self.size.1 - height - 5.).max(6.)),
            left,
        )
    }
}

/// A part of the drawing that moves on its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// The light around its belly, a circle with a soft edge.
    Glow,
    LeftWing,
    RightWing,
    Feelers,
    LeftLeg,
    RightLeg,
    Body,
    /// On the body, does not move by itself.
    Mark,
    Eyes(Eyes),
    Mouth(Mouth),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Paint {
    Fill(u32, f32),
    /// Colour, opacity and width, with round ends.
    Stroke(u32, f32, f32),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    pub part: Part,
    pub path: &'static str,
    pub paint: Paint,
}
pub const OUTLINE: &str =
    "M60 24C85 24 98 46 100 69C102 95 85 106 60 106C35 106 18 95 20 69C22 46 35 24 60 24Z";
pub const CAP: &str =
    "M28.1 42.7C34.7 31.7 45.2 24 60 24C74.8 24 85.3 31.7 91.9 42.7Q60 39.3 28.1 42.7Z";
const NIGHT: u32 = 0x1b2238;
const BLUE: u32 = 0x2f62e6;
/// Colours of its body from top to belly, and the one it turns to while it holds its breath.
pub const BODY: (u32, u32, u32) = (0xffcf4a, 0xfbf37a, 0xff8a4c);
pub const GLOW: u32 = 0xf6ec55;

const fn fill(part: Part, path: &'static str, color: u32) -> Shape {
    Shape {
        part,
        path,
        paint: Paint::Fill(color, 1.),
    }
}
const fn stroke(part: Part, path: &'static str, color: u32, width: f32) -> Shape {
    Shape {
        part,
        path,
        paint: Paint::Stroke(color, 1., width),
    }
}
const fn vein(path: &'static str, width: f32) -> Shape {
    Shape {
        part: Part::Mark,
        path,
        paint: Paint::Stroke(0xb57600, 0.55, width),
    }
}
// Circles are two arcs so that both apps need to know paths only.
const LEFT_WING: &str = "M0.2 56.3A14 8.5 24 1 1 25.8 67.7A14 8.5 24 1 1 0.2 56.3Z";
const RIGHT_WING: &str = "M94.2 67.7A14 8.5 -24 1 1 119.8 56.3A14 8.5 -24 1 1 94.2 67.7Z";
/// The whole drawing, back to front.
pub const SHAPES: [Shape; 36] = [
    fill(
        Part::Glow,
        "M-6 90A66 66 0 1 1 126 90A66 66 0 1 1 -6 90Z",
        GLOW,
    ),
    fill(Part::LeftWing, LEFT_WING, 0xdbe6ff),
    stroke(Part::LeftWing, LEFT_WING, 0x9fbaf6, 2.4),
    fill(Part::RightWing, RIGHT_WING, 0xdbe6ff),
    stroke(Part::RightWing, RIGHT_WING, 0x9fbaf6, 2.4),
    stroke(Part::Feelers, "M50 27q-3 -13 -12 -13", BLUE, 3.4),
    stroke(Part::Feelers, "M70 27q3 -13 12 -13", BLUE, 3.4),
    fill(
        Part::Feelers,
        "M34 14A4 4 0 1 1 42 14A4 4 0 1 1 34 14Z",
        BLUE,
    ),
    fill(
        Part::Feelers,
        "M78 14A4 4 0 1 1 86 14A4 4 0 1 1 78 14Z",
        BLUE,
    ),
    stroke(Part::LeftLeg, "M48 103v9", BLUE, 4.2),
    stroke(Part::RightLeg, "M72 103v9", BLUE, 4.2),
    fill(Part::Body, OUTLINE, BODY.0),
    fill(Part::Mark, CAP, 0x3f73f0),
    vein("M64.1 105.6L79 78", 0.9),
    vein("M71.7 105L86 78", 1.26),
    vein("M79.9 102.7L93 78", 1.62),
    vein("M89.7 97.4L99.6 78.7", 1.98),
    dot(
        Eyes::Open,
        "M35.8 63A4.2 4.2 0 1 1 44.2 63A4.2 4.2 0 1 1 35.8 63Z",
        NIGHT,
    ),
    dot(
        Eyes::Open,
        "M75.8 64.5A4.2 4.2 0 1 1 84.2 64.5A4.2 4.2 0 1 1 75.8 64.5Z",
        NIGHT,
    ),
    dot(
        Eyes::Big,
        "M33.6 62A6.4 6.4 0 1 1 46.4 62A6.4 6.4 0 1 1 33.6 62Z",
        NIGHT,
    ),
    dot(
        Eyes::Big,
        "M73.6 63A6.4 6.4 0 1 1 86.4 63A6.4 6.4 0 1 1 73.6 63Z",
        NIGHT,
    ),
    dot(
        Eyes::Big,
        "M40 60A2 2 0 1 1 44 60A2 2 0 1 1 40 60Z",
        0xffffff,
    ),
    dot(
        Eyes::Big,
        "M80 61A2 2 0 1 1 84 61A2 2 0 1 1 80 61Z",
        0xffffff,
    ),
    lid(Eyes::Closed, "M34 64q6 4 12 0"),
    lid(Eyes::Closed, "M74 65q6 4 12 0"),
    lid(Eyes::Crossed, "M35 58l10 10M45 58l-10 10"),
    lid(Eyes::Crossed, "M75 59l10 10M85 59l-10 10"),
    dot(
        Eyes::Dazed,
        "M29.5 62A9.5 9.5 0 1 1 48.5 62A9.5 9.5 0 1 1 29.5 62Z",
        0xffffff,
    ),
    dot(
        Eyes::Dazed,
        "M71.5 62A9.5 9.5 0 1 1 90.5 62A9.5 9.5 0 1 1 71.5 62Z",
        0xffffff,
    ),
    dot(
        Eyes::Dazed,
        "M30.2 58.6A4.4 4.4 0 1 1 39 58.6A4.4 4.4 0 1 1 30.2 58.6Z",
        NIGHT,
    ),
    dot(
        Eyes::Dazed,
        "M81 65.6A4.4 4.4 0 1 1 89.8 65.6A4.4 4.4 0 1 1 81 65.6Z",
        NIGHT,
    ),
    stroke(Part::Mouth(Mouth::Flat), "M55 72h10", NIGHT, 3.2),
    fill(
        Part::Mouth(Mouth::Round),
        "M55.4 74A4.6 5.6 0 1 1 64.6 74A4.6 5.6 0 1 1 55.4 74Z",
        NIGHT,
    ),
    fill(
        Part::Mouth(Mouth::Wide),
        "M43 77A17 16 0 1 1 77 77A17 16 0 1 1 43 77Z",
        0x4a1622,
    ),
    fill(
        Part::Mouth(Mouth::Wide),
        "M50 87A10 6 0 1 1 70 87A10 6 0 1 1 50 87Z",
        0xff8f9d,
    ),
    stroke(
        Part::Mouth(Mouth::Wavy),
        "M50 74q3.3 -5 6.6 0t6.6 0t6.6 0",
        NIGHT,
        3.,
    ),
];
const fn dot(eyes: Eyes, path: &'static str, color: u32) -> Shape {
    fill(Part::Eyes(eyes), path, color)
}
const fn lid(eyes: Eyes, path: &'static str) -> Shape {
    stroke(Part::Eyes(eyes), path, NIGHT, 3.4)
}

impl Pose {
    /// Whether this part is on show.
    pub fn shows(&self, part: Part) -> bool {
        match part {
            Part::Eyes(eyes) => eyes == self.eyes,
            Part::Mouth(mouth) => mouth == self.mouth,
            _ => true,
        }
    }
    /// How a part moves inside the drawing: turn in degrees around a point, then a shift.
    pub fn moves(&self, part: Part) -> (f32, (f32, f32), (f32, f32)) {
        let none = (0., 0.);
        match part {
            Part::LeftWing => (self.wing, (26., 62.), none),
            Part::RightWing => (-self.wing, (94., 62.), none),
            Part::Feelers => (self.feeler, (60., 27.), none),
            Part::LeftLeg => (self.leg, (48., 103.), none),
            Part::RightLeg => (-self.leg, (72., 103.), none),
            Part::Eyes(_) => (0., none, (self.look_x, self.look_y)),
            Part::Mouth(_) => (0., none, (self.look_x * 0.6, self.look_y * 0.6)),
            Part::Glow | Part::Body | Part::Mark => (0., none, none),
        }
    }
    /// The glow is brighter in the dark and almost out while it sleeps.
    pub fn glow(&self, dark: bool) -> f32 {
        if self.asleep {
            0.12
        } else if dark {
            1.
        } else {
            0.5
        }
    }
    /// The picture as SVG on a square of `side` pixels with the feet at (side / 2, side * 3 / 4),
    /// moved by `shift`, the part of a pixel its place does not hit.
    pub fn svg(&self, side: f32, dark: bool, shift: (f32, f32)) -> String {
        use std::fmt::Write;
        let mut s = String::with_capacity(5000);
        let hex = |c: u32| format!("#{c:06x}");
        let _ = write!(
            s,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}" viewBox="0 0 {side} {side}"><defs><radialGradient id="g"><stop stop-color="{g}" stop-opacity=".8"/><stop offset=".55" stop-color="{g}" stop-opacity=".3"/><stop offset="1" stop-color="{g}" stop-opacity="0"/></radialGradient><linearGradient id="b" x2="0" y2="1"><stop offset=".36" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs><g transform="translate({:.2} {:.2}) rotate({:.2}) translate(0 {:.2}) scale({:.4} {:.4}) translate(-60 -112)">"##,
            hex(BODY.0),
            hex(BODY.1),
            side / 2. + shift.0,
            side * 0.75 + self.pivot + shift.1,
            self.angle,
            -self.pivot,
            self.wide * UNIT,
            self.tall * UNIT,
            g = hex(GLOW),
        );
        for shape in SHAPES.iter().filter(|p| self.shows(p.part)) {
            let (turn, (cx, cy), (dx, dy)) = self.moves(shape.part);
            let _ = write!(s, r#"<path d="{}""#, shape.path);
            if turn != 0. {
                let _ = write!(s, r#" transform="rotate({turn:.2} {cx} {cy})""#);
            } else if (dx, dy) != (0., 0.) {
                let _ = write!(s, r#" transform="translate({dx:.2} {dy:.2})""#);
            }
            let _ = match (shape.part, shape.paint) {
                (Part::Glow, _) => write!(s, r##" fill="url(#g)" opacity="{}""##, self.glow(dark)),
                (Part::Body, _) if self.heat > 0. => {
                    write!(s, r#" fill="{}""#, hex(self.body()))
                }
                (Part::Body, _) => write!(s, r##" fill="url(#b)""##),
                (_, Paint::Fill(c, a)) => {
                    write!(s, r#" fill="{}" fill-opacity="{a}""#, hex(c))
                }
                (_, Paint::Stroke(c, a, w)) => write!(
                    s,
                    r#" fill="none" stroke="{}" stroke-opacity="{a}" stroke-width="{w}" stroke-linecap="round""#,
                    hex(c)
                ),
            };
            s.push_str("/>");
        }
        s.push_str("</g></svg>");
        s
    }
    /// The body's colour while it holds its breath.
    pub fn body(&self) -> u32 {
        let k = self.heat * 0.7;
        [16, 8, 0].into_iter().fold(0, |all, shift| {
            let of = |c: u32| (c >> shift & 0xff) as f32;
            all | ((of(BODY.2) * k + of(BODY.0) * (1. - k)).round() as u32) << shift
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: Perch = Perch {
        left: 160.,
        right: 480.,
        top: 158.,
    };
    const HOME: (f32, f32) = (370., 158.);

    fn blocks() -> Vec<Perch> {
        [(48., 520.), (532., 780.), (792., 1032.)]
            .map(|(left, right)| Perch {
                left,
                right,
                top: 180.,
            })
            .to_vec()
    }
    fn page(d: &mut Dom, now: f64, page: u64, mood: Mood) {
        d.scene(
            now,
            page,
            (1080., 680.),
            Some(HOME),
            Some(LINE),
            mood,
            blocks(),
        );
    }
    // Runs frames until it rests, or for `time` seconds.
    fn run(d: &mut Dom, now: &mut f64, time: f64) {
        let end = *now + time;
        while *now < end {
            *now += match d.step(*now) {
                Some(wait) => f64::from(wait).max(1. / 60.).min(end - *now + 0.001),
                None => return,
            };
        }
    }
    fn ready(mood: Mood) -> (Dom, f64) {
        let mut d = Dom::new(7, true);
        let mut now = 1.;
        page(&mut d, now, 1, mood);
        run(&mut d, &mut now, 2.5);
        (d, now)
    }
    fn at_home(d: &Dom) -> bool {
        (d.x - HOME.0).abs() < 47. && (d.y - HOME.1).abs() < 0.5
    }

    #[test]
    fn it_comes_home_and_then_asks_for_no_frames() {
        let (mut d, mut now) = ready(Mood::Day);
        assert!(at_home(&d) && d.mode == Mode::Stand);
        let still = d.pose();
        let wait = d.step(now + 0.02).unwrap();
        assert!(wait > 0.5, "{wait}");
        assert_eq!(d.pose(), still);
        // Nobody around for a while: asleep, with nothing left to wait for.
        run(&mut d, &mut now, 200.);
        assert_eq!(d.mode, Mode::Sleep);
        assert_eq!(d.step(now + 0.1), None);
    }

    #[test]
    fn it_scrolls_with_the_page_and_flies_to_the_next() {
        let (mut d, mut now) = ready(Mood::Day);
        let up = (HOME.0, HOME.1 - 120.);
        d.scene(now, 1, (1080., 680.), Some(up), None, Mood::Day, vec![]);
        assert_eq!((d.x, d.y), up);
        page(&mut d, now, 2, Mood::Day);
        assert_eq!(d.mode, Mode::Fly);
        // It never takes a click while it moves by itself.
        assert!(!d.hit(d.x, d.y - 22., 0.));
        run(&mut d, &mut now, 2.);
        assert!(at_home(&d) && d.hit(d.x, d.y - 22., 0.) && !d.hit(d.x, d.y - 60., 0.));
    }

    #[test]
    fn eating_makes_it_rounder_and_undo_gives_it_back() {
        let (mut d, mut now) = ready(Mood::Day);
        let thin = d.pose().wide;
        for (n, last) in [(0., false), (1., true)] {
            d.eat(now, Some((60., 430. + n * 64.)), last);
        }
        run(&mut d, &mut now, 1.);
        assert!(d.pose().snack.is_some() || d.belly > 0.);
        run(&mut d, &mut now, 6.);
        assert_eq!(d.belly, 2.);
        assert!(at_home(&d) && d.meals.is_empty());
        // Full after the last one of the day.
        assert_eq!(d.mode, Mode::Sleep);
        d.spit(now, Some((60., 430.)));
        assert_eq!((d.belly, d.pose().says), (1., Some("ợ")));
        d.spit(now, None);
        d.spit(now, None);
        run(&mut d, &mut now, 3.);
        assert_eq!(d.belly, 0.);
        assert!(d.pose().snack.is_none() && d.pose().tall < thin);
        for _ in 0..20 {
            d.eat(now, None, false);
        }
        assert_eq!(d.belly, 6.);
    }

    #[test]
    fn a_short_press_pokes_and_a_long_one_changes_the_theme() {
        let (mut d, mut now) = ready(Mood::Day);
        for n in 1..=5 {
            d.press(now, d.x, d.y - 22.);
            run(&mut d, &mut now, 0.1);
            assert_eq!(d.release(now), None);
            assert_eq!(d.mode == Mode::Faint, n == 5);
        }
        run(&mut d, &mut now, 6.);
        assert_eq!(d.mode, Mode::Stand);
        d.press(now, d.x, d.y - 22.);
        run(&mut d, &mut now, 0.6);
        assert!(d.mode == Mode::Breath && d.pose().wide > 1.);
        assert_eq!(d.release(now), None);
        d.press(now, d.x, d.y - 22.);
        run(&mut d, &mut now, 1.4);
        assert_eq!(d.release(now), Some(Wish::Theme));
        d.press(now, d.x, d.y - 22.);
        run(&mut d, &mut now, 1.4);
        d.cancel(now);
        assert_eq!((d.release(now), d.mode), (None, Mode::Stand));
    }

    fn fling(d: &mut Dom, now: &mut f64, by: (f32, f32)) {
        let (x, y) = (d.x, d.y - 22.);
        d.press(*now, x, y);
        for n in 1..=8 {
            *now += 1. / 60.;
            let k = n as f32;
            d.drag(*now, x + by.0 * k, y + by.1 * k);
            d.step(*now);
        }
        assert_eq!(d.release(*now), None);
        assert_eq!(d.mode, Mode::Fall);
    }

    #[test]
    fn thrown_gently_it_lands_and_walks_back() {
        let (mut d, mut now) = ready(Mood::Day);
        fling(&mut d, &mut now, (4., -6.));
        run(&mut d, &mut now, 1.2);
        assert!(d.y <= 680.);
        run(&mut d, &mut now, 8.);
        assert!(at_home(&d), "{} {}", d.x, d.y);
    }

    #[test]
    fn thrown_hard_past_the_edge_it_hides_until_poked() {
        let (mut d, mut now) = ready(Mood::Day);
        fling(&mut d, &mut now, (40., -4.));
        run(&mut d, &mut now, 30.);
        assert_eq!(d.mode, Mode::Hide);
        // Only its head looks in, over the margin.
        assert!(d.x > 1070. && d.x < 1080.);
        page(&mut d, now, 2, Mood::Day);
        run(&mut d, &mut now, 2.);
        assert_eq!(d.mode, Mode::Hide);
        d.press(now, d.x - 6., d.y - 22.);
        assert_eq!(d.release(now), None);
        run(&mut d, &mut now, 3.);
        assert!(at_home(&d));
    }

    #[test]
    fn pulling_the_line_far_enough_refreshes_and_launches_it() {
        let (mut d, mut now) = ready(Mood::Day);
        assert!(d.on_line(300., 150.) && !d.on_line(300., 180.) && !d.on_line(100., 158.));
        d.pull(now, 300., 6.);
        assert!(!d.let_go(now));
        run(&mut d, &mut now, 1.5);
        assert_eq!(d.mode, Mode::Stand);
        d.pull(now, 300., 60.);
        d.step(now + 0.01);
        // It rides down with the line.
        assert!(d.line().0 > 40. && d.y > HOME.1 + 20.);
        assert!(d.let_go(now) && d.mode == Mode::Fall);
        assert!(!d.let_go(now));
        run(&mut d, &mut now, 8.);
        assert!(at_home(&d) && d.line().0 == 0.);
    }

    #[test]
    fn it_follows_a_line_that_is_held_down_whatever_it_was_doing() {
        for start in 0..5 {
            let (mut d, mut now) = ready(Mood::Day);
            match start {
                // In the middle of a hop, thrown, lying where it fell, or on its way back.
                0 => d.fall(0., -330., 0.),
                1 => d.fall(30., -900., 400.),
                2 => {
                    d.fall(0., -330., 0.);
                    while d.mode != Mode::Lie {
                        run(&mut d, &mut now, 0.02);
                    }
                }
                3 => {
                    d.x -= 150.;
                    d.go_home(Then::Rest);
                }
                _ => {}
            }
            // The pointer reports many times between two frames and never stops moving.
            for frame in 0..300 {
                for n in 0..8 {
                    d.pull(now + f64::from(n) / 480., 300. + (frame % 2) as f32, 60.);
                }
                now += 1. / 60.;
                d.step(now - 0.001);
            }
            let (line, sag) = (d.line().0, d.sag(d.x));
            assert!(line > 40. && sag > 20., "{start}: {line} {sag}");
            assert!((d.y - HOME.1 - sag).abs() < 0.5, "{start}: {:?}", d.mode);
            assert!(d.let_go(now) && d.mode == Mode::Fall, "{start}");
            run(&mut d, &mut now, 8.);
            assert!(at_home(&d), "{start}: {} {}", d.x, d.y);
        }
    }

    #[test]
    fn the_time_of_day_changes_what_it_does() {
        assert_eq!(ready(Mood::Hurry).0.mode, Mode::Run);
        assert_eq!(ready(Mood::Over).0.mode, Mode::Faint);
        let (mut d, mut now) = ready(Mood::Class);
        run(&mut d, &mut now, 2.);
        assert_eq!(d.mode, Mode::Sleep);
        assert_eq!(d.step(now + 0.1), None);
        page(&mut d, now, 1, Mood::Late);
        assert_eq!(d.pose().says, Some("còn bài kìa"));
        // Told once, not at every landing.
        run(&mut d, &mut now, 4.);
        page(&mut d, now, 2, Mood::Late);
        run(&mut d, &mut now, 2.);
        assert_eq!(d.pose().says, None);
    }

    #[test]
    fn without_a_place_to_stand_it_looks_in_from_the_edge() {
        let (mut d, mut now) = ready(Mood::Day);
        d.scene(now, 2, (800., 600.), None, None, Mood::Day, vec![]);
        run(&mut d, &mut now, 3.);
        assert!(d.mode == Mode::Hide && d.x == 798.);
        d.press(now, d.x - 6., d.y - 22.);
        assert_eq!(d.release(now), None);
        assert_eq!(d.mode, Mode::Hide);
        page(&mut d, now, 3, Mood::Day);
        run(&mut d, &mut now, 3.);
        assert!(at_home(&d));
    }

    #[test]
    fn a_peeking_firefly_stays_on_the_edge_after_a_resize() {
        let (mut d, mut now) = ready(Mood::Day);
        d.scene(now, 2, (800., 600.), None, None, Mood::Day, vec![]);
        run(&mut d, &mut now, 3.);
        for size in [(640., 460.), (880., 700.)] {
            d.scene(now, 2, size, None, None, Mood::Day, vec![]);
            let edge = size.0 - rim(size.0);
            assert_eq!((d.x, d.hide_x), (edge, edge));
            assert!((d.y - size.1 * 0.62).abs() < 0.01);
        }
    }

    #[test]
    fn words_hang_below_it_on_the_top_bar() {
        let (mut d, _) = ready(Mood::Day);
        (d.x, d.y) = (400., 62.);
        assert!(d.bubble(50., 30.).1 > d.y);
        d.y = 300.;
        assert!(d.bubble(50., 30.).1 < d.y);
    }

    #[test]
    fn it_flies_to_the_thread_shrinks_and_leaves_it_again() {
        let (mut d, mut now) = ready(Mood::Day);
        let size = (1080., 680.);
        let thread = |d: &mut Dom, now: f64, page, home: Option<(f32, f32)>| {
            d.on_thread(home.is_some());
            d.scene(now, page, size, home, None, Mood::Day, vec![]);
        };
        thread(&mut d, now, 2, Some((1050., 100.)));
        assert_eq!((d.mode, d.rides(2)), (Mode::Fly, None));
        d.step(now + 0.2);
        assert!(d.grow.0 > SMALL && d.grow.0 < 1.);
        run(&mut d, &mut now, 2.);
        assert!(d.rides(2).is_some() && d.rides(3).is_none());
        assert_eq!((d.x, d.y, d.grow.0), (1050., 100., SMALL));
        // The handle belongs to the page, and it goes along with it.
        assert!(!d.hit(1050., 90., 10.));
        thread(&mut d, now, 2, Some((1050., 400.)));
        assert_eq!((d.y, d.rides(2).is_some()), (400., true));
        // Work handed in comes first, then back to the thread.
        d.eat(now, Some((60., 430.)), false);
        assert_eq!(d.mode, Mode::Fly);
        run(&mut d, &mut now, 5.);
        assert!(d.rides(2).is_some() && d.belly == 1.);
        // No thread and no other place: it flies to the edge instead of jumping there.
        thread(&mut d, now, 3, None);
        assert_eq!((d.mode, d.x), (Mode::Fly, 1050.));
        run(&mut d, &mut now, 3.);
        assert_eq!((d.mode, d.grow.0), (Mode::Hide, 1.));
        // The marker wins over the thread.
        thread(&mut d, now, 4, Some((1050., 100.)));
        run(&mut d, &mut now, 2.);
        d.on_thread(false);
        page(&mut d, now, 1, Mood::Day);
        run(&mut d, &mut now, 2.5);
        assert!(at_home(&d) && d.mode == Mode::Stand && d.grow.0 == 1.);
    }

    #[test]
    fn it_stands_on_a_field_circles_what_loads_and_goes_home() {
        let (mut d, mut now) = ready(Mood::Day);
        d.errand(now, Some(Errand::Stand(600., 300.)));
        assert!(d.away() && !at_home(&d) || d.mode == Mode::Fly);
        run(&mut d, &mut now, 2.);
        assert_eq!((d.mode, d.x, d.y), (Mode::Away, 600., 300.));
        // Clicks belong to the field, and a still caret needs no frames.
        assert!(!d.hit(600., 290., 0.) && d.step(now + 0.02).unwrap() > 0.1);
        d.errand(now, Some(Errand::Stand(640., 300.)));
        run(&mut d, &mut now, 1.);
        assert_eq!((d.mode, d.x), (Mode::Away, 640.));
        // The page scrolls behind it and another one opens: it stays.
        page(&mut d, now, 2, Mood::Day);
        assert_eq!((d.mode, d.x), (Mode::Away, 640.));
        // It eats in between and comes back.
        d.eat(now, Some((100., 400.)), false);
        run(&mut d, &mut now, 4.);
        assert_eq!((d.mode, d.x), (Mode::Away, 640.));
        d.errand(now, Some(Errand::Circle(200., 200., (60., 20.))));
        run(&mut d, &mut now, 3.);
        assert!(d.mode == Mode::Away && (d.x - 200.).abs() <= 60.1);
        assert_eq!(d.step(now + 0.02), Some(0.));
        d.errand(now, None);
        run(&mut d, &mut now, 3.);
        assert!(at_home(&d) && d.mode == Mode::Stand && !d.away());
        // Put away in the middle of it, it leaves.
        d.errand(now, Some(Errand::Stand(600., 300.)));
        d.set_on(now, false);
        run(&mut d, &mut now, 4.);
        assert_eq!(d.mode, Mode::Gone);
    }

    #[test]
    fn with_reduced_motion_it_stands_still_and_still_works() {
        let mut d = Dom::new(7, true);
        d.set_still(true);
        page(&mut d, 1., 1, Mood::Hurry);
        assert_eq!((d.x, d.y), HOME);
        assert_eq!(d.step(1.1), None);
        d.eat(1.2, Some((60., 430.)), false);
        assert_eq!((d.x, d.y, d.belly), (HOME.0, HOME.1, 1.));
        d.pull(1.3, 300., 60.);
        assert!(d.let_go(1.4) && d.line().0 == 0.);
        d.press(1.5, d.x, d.y - 22.);
        d.drag(1.6, d.x + 90., d.y);
        d.step(2.);
        d.step(3.);
        assert_eq!(d.release(3.1), Some(Wish::Theme));
        assert_eq!((d.x, d.y), HOME);
    }

    #[test]
    fn switched_off_it_leaves_and_the_line_still_works() {
        let (mut d, mut now) = ready(Mood::Day);
        d.set_on(now, false);
        assert!(!d.on());
        run(&mut d, &mut now, 2.);
        assert!(!d.visible() && !d.hit(d.x, d.y, 50.));
        d.eat(now, Some((60., 430.)), false);
        assert_eq!((d.belly, d.step(now)), (0., None));
        d.pull(now, 300., 60.);
        assert!(d.let_go(now));
        run(&mut d, &mut now, 2.);
        assert_eq!(d.line().0, 0.);
        d.set_on(now, true);
        run(&mut d, &mut now, 3.);
        assert!(d.on() && at_home(&d));
        assert!(!Dom::new(3, false).visible());
    }

    // Everything at once, for a long time: it must never leave the page, freeze or break.
    #[test]
    fn it_survives_random_play() {
        for seed in 1..40u32 {
            let mut d = Dom::new(seed, true);
            let mut dice = Dom::new(seed * 77, true);
            let mut now = 1.;
            page(&mut d, now, 1, Mood::Day);
            for turn in 0..400 {
                let (x, y) = (dice.between(0., 1080.), dice.between(0., 680.));
                let moods = [Mood::Day, Mood::Hurry, Mood::Class, Mood::Over, Mood::Late];
                match dice.between(0., 13.) as u32 {
                    0 => page(
                        &mut d,
                        now,
                        1 + turn % 3,
                        moods[dice.between(0., 5.) as usize],
                    ),
                    1 => d.scene(now, 9, (640., 460.), None, None, Mood::Day, vec![]),
                    2 => d.press(now, d.x, d.y - 22.),
                    3 | 4 => d.drag(now, x, y),
                    5 => drop(d.release(now)),
                    6 => d.eat(now, Some((x, y)), turn % 5 == 0),
                    7 => d.spit(now, Some((x, y))),
                    8 => d.pull(now, x, y / 4.),
                    9 => drop(d.let_go(now)),
                    10 => d.cancel(now),
                    11 => d.watch(Some((x, y))),
                    _ => d.set_on(now, turn % 7 != 0),
                }
                let time = f64::from(dice.between(0., 1.5));
                run(&mut d, &mut now, time);
                let p = d.pose();
                let all = [p.x, p.y, p.angle, p.wide, p.tall, p.pivot, p.look_x];
                assert!(all.iter().all(|v| v.is_finite()), "{seed} {turn} {p:?}");
                assert!(p.wide > 0.2 && p.tall > 0.2 && p.wide < 5.);
                assert!(d.timers.len() < 24, "{seed} {turn} {:?}", d.timers);
                assert!(d.y < 1400., "{seed} {turn} {:?} {}", d.mode, d.y);
            }
            d.release(now);
            d.let_go(now);
            d.set_on(now, true);
            page(&mut d, now, 70, Mood::Day);
            run(&mut d, &mut now, 3.);
            if d.mode == Mode::Hide {
                d.press(now, d.x, d.y - 22.);
                d.release(now);
            }
            run(&mut d, &mut now, 12.);
            assert!(at_home(&d), "seed {seed}: {:?} {} {}", d.mode, d.x, d.y);
        }
    }

    #[test]
    fn the_picture_is_whole() {
        let (d, _) = ready(Mood::Day);
        let mut pose = d.pose();
        for eyes in [
            Eyes::Open,
            Eyes::Big,
            Eyes::Closed,
            Eyes::Crossed,
            Eyes::Dazed,
        ] {
            assert!(SHAPES.iter().any(|s| s.part == Part::Eyes(eyes)));
        }
        for mouth in [Mouth::Flat, Mouth::Round, Mouth::Wide, Mouth::Wavy] {
            assert!(SHAPES.iter().any(|s| s.part == Part::Mouth(mouth)));
        }
        pose.heat = 1.;
        let svg = pose.svg(200., true, (0.5, 0.));
        assert!(svg.starts_with("<svg") && svg.ends_with("</g></svg>"));
        assert_eq!(svg.matches("<path").count(), 20);
        assert!(!svg.contains("NaN"));
        assert_eq!(pose.body(), 0xff9f4b);
    }
}
