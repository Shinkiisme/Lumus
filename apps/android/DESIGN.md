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

## Flat lists

Rows sit on the page with inset hairlines (`Flat` in `Flat.kt`), a section has a plain heading, and
rare or destructive actions wait behind ⋯ (`OverflowMenu`). Removing something offers Hoàn tác.
Active filters are removable chips.

## Lịch

- Tuần and Tháng change only the time range. Below either one: Ca thi sắp tới (three at most), then
  Xem tất cả ca thi.
- Week: no frame or legend. Classes are hatched blocks (6dp corners), exams flat pale red blocks,
  the now line blue; the day header says "N bài". Tapping a block opens its details. Text stops
  growing at 130%; a block narrower than 30dp keeps only its abbreviation, wrapped.
- Month: under each number "Thi", else "N bài", else a dot. The chosen day follows, drawn as on
  Hôm nay.

## Other screens

- Lịch thi: date in the gutter, red time; a row opens its choices in place. ⋯ has Kế hoạch năm học
  and Xem lịch thi gốc.
- Môn học: a small hatched tile with the week grid's abbreviation and colour. Chương trình đào tạo
  is the last, quiet row.
- Tin trường: date, title, topic, and a deadline only when the student set a reminder for that post.
  Its three tabs stop growing at 150%. Topics are in Lọc.
- Thông báo: title first; type in Lọc; pin, read and delete in ⋯. Delete is committed when the
  Hoàn tác offer lapses.
- Details and readers: name first, amber or red only for a time that matters, one solid button.

## Rules

- No gradients, tinted pages, coloured shadows, nested cards, multicolour status pills, small caps
  eyebrows, middle dots joining details, side stripes, decoration or looping motion.
- Never invent data. With no source, say there is no data yet and offer sign-in.
- Targets at least 48dp. At 150% text and up the gutter stacks above its content; the bottom bar and
  week strip stop growing at 130%.
- Motion answers an action, 120 to 220ms, and respects reduced motion.

First run asks one question a screen, as flat rows: faculty (programme only where it picks the
Courses site), then sign-in with one solid button and Để sau. The notification permission is asked
only from Bật nhắc on Hôm nay. Cài đặt is flat, in Nguồn dữ liệu, Của bạn and Khác, with current
values under each name. Alert types, the alert screen's own cards included, sit under Tuỳ chỉnh.
