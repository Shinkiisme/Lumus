# Lumus Android

Flat pages, plain Vietnamese, colour only where it means something. The approved direction is
[the simpler UI spec](../../docs/superpowers/specs/2026-12-28-simpler-ui-design.md); this file
describes what the app ships today. Values live in `Theme.kt`.

## Colour and type

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| canvas | `#FFFFFF` | `#141519` | page |
| ink / secondary | `#161719` / `#4B505B` | `#F3F4F8` / `#B9BDC9` | text / details and course names |
| hairline | `#E1E4E9` | `#2C2F38` | separators |
| rule | `#8E939D` | `#767A88` | tick rings, dashed free time |
| primary | `#1D5FBF` | `#A7CCFF` | actions, now line, selection |
| container | `#EAF1FC` | `#222C3D` | Thêm việc, nav indicator |
| deadline | `#A8480A` | `#F5B27A` | due today, time left |
| error | `#B42328` | `#FF9C96` | exams, overdue |

Geist 400 and 600, tabular figures. Screen title 26sp, nearest assignment 18sp, row title 16sp,
details 14sp. Side margin 20dp.

## Frame

- Fixed bottom bar, always labelled: Hôm nay, Deadline, Lịch, Môn học, Tin trường. The selected one
  gets a soft indicator (the stroke icons have no filled form).
- Top bar, at most three actions: search or ask, bell with an unread dot, Cài đặt. Deadline has
  search and Lọc.
- Thêm việc on Hôm nay and Deadline: extended button in the light container, small neutral shadow,
  shrinks to its icon on scroll and from 150% text.
- Lịch is the week or month grid with a row leading to all exams.

## Hôm nay

One column: seven days from today, then the day in time order. A 46dp gutter holds the time, on the
same baseline as the first line beside it.

- Lessons are pale blocks in the subject colour with 45 degree hatching (`LessonHatch.kt`), 12dp
  corners, no outline or shadow. Text keeps 4.5:1 across the lines. Only lessons are hatched. A
  cancelled one is struck through on the page.
- Deadlines, exams and Google events are text on the page. Only the nearest open assignment shows
  its time left in amber under the name, Nộp bài (the only solid blue button) and Xem đề.
- An hour or more after a class or timed event is one quiet row with a dashed line, rounded down to
  the half hour (`freeGaps` in `Day.kt`). Never after a deadline or an exam (no known end), a running
  one only before a class, exam or event, and never while a calendar source is loading or failing.
- A finished class is one secondary line; hatching is for classes running or to come.
- Then Ngày mai (one line; with no class left today it lists tomorrow's), Sắp tới, a quiet Đã xong
  line and recent notices. At most one suggestion on top.
- With no source connected, sign-in is the only solid blue button.

## Deadline

Large date in the gutter, hairlines between days, the month on the first date of a new one. Lọc opens
a bottom sheet with status and group by course; active filters are removable chips.

## Rules

- No gradients, tinted pages, coloured shadows, nested cards, multicolour status pills, small caps
  eyebrows, middle dots joining details, side stripes, decoration or looping motion.
- Never invent data. With no source, say there is no data yet and offer sign-in.
- Targets at least 48dp. At 150% text and up the gutter stacks above its content; the bottom bar and
  week strip stop growing at 130%.
- Motion answers an action, 120 to 220ms, and respects reduced motion.

Screens not yet redesigned (Lịch, Môn học, Tin trường, Thông báo, first run, Cài đặt) keep their
`Group` cards until their milestone.
