# Lumus Android

The app follows the [simpler interface](../../docs/superpowers/specs/2026-12-28-simpler-ui-design.md). Use the current screens and [Theme.kt](app/src/main/java/io/lumus/android/Theme.kt) for measurements. All example screens use invented data.

## Colour and type

| Role | Light | Dark |
| --- | --- | --- |
| Sheet | #FFFFFF | #0F1218 |
| Secondary surface | #F1F3F7 | #1C212B |
| Selected surface | #FFFFFF | #2B3240 |
| Separator | #E8EBF0 | #262C38 |
| Text | #121926 | #F0F3F8 |
| Secondary text | #5A6372 | #A7B0BF |
| Action and time marker | #164FDA | #9DB8FF |
| Selection tint | #E9EFFF | #1D2948 |
| Overdue and error | #B42328 | #FF9D92 |

Use Be Vietnam Pro at 400, 500 and 600, with tabular numerals. The type scale includes 26sp headings, 17sp medium titles and 16sp body text. Allow wrapping for long titles and larger system text. Keep touch targets at least 48dp and matching descriptions on icon buttons.

## Pressing

A press shows on the shape of what was pressed. A page row gets a round ground 12dp wider than its text (`rowGround`, or `rowBleed` inside the page margin), so text stays on the 22dp edge. Pills and chips keep their round shape. In the tab bar only the pill behind the icon responds.

## Course blocks

Keep the course colour across the calendar, a subject tile and a task heading. Ten paper and ink pairs live in the theme. The light sheet mixes white into the upper left and tapers the 62° hatch towards the text. The next class has a subtle shadow. A scheduled exam reverses the emphasis with a solid course colour. Rows for work use a circle on the left and the due time on the right.

## A day on a phone

The five labelled tabs are Hôm nay, Deadline, Lịch, Môn học and Tin trường. The bell and gear close the header of all five, after the page's own actions. A title shrinks before it wraps. Lịch puts Tuần and Tháng under the title. On a low screen the tab labels sit beside their icons. Search, filters and add actions belong to the relevant page. A detail view has a way back.

- [Hôm nay](../../docs/android-today.png) puts the next room and time first. Later classes are compact. After the last class, show the next available lesson. Keep a missing timetable distinct from a free day. The next exam, any change awaiting confirmation, work due today, tomorrow and finished items follow as applicable.
- Đóm stands on the time line, reacts to touch and eats a tick. Holding and releasing changes theme. Pull the line down to refresh. Keep the marker usable with Đóm off. Respect reduced motion.
- [Deadline](../../docs/android-deadline.png) leads with the closest open task, then groups the list. A tick marks completion on this device. Actual submission needs review and confirmation.
- [Lịch](../../docs/android-week.png) has a week strip and the selected day's hours. Month cells show a scheduled exam, a count of open tasks or a dot. Upcoming exams and the full exam list follow the timetable.
- [Môn học](../../docs/android-subjects.png) uses a grid with the next lesson or exam, task count and unread materials when known. The detail view keeps downloads and browser links distinct. New or changed items lead their section. A Classroom link opens in a browser.
- Tin trường lists a title of at most two lines, its source and date. A deadline shows only within 14 days, with its date tile. An article keeps paragraphs and numbered items apart, folds a long body behind Đọc hết and has one Mở bài gốc button. Nhắc tôi opens a review of suggested dates. Only confirmation saves work.
- A notice keeps its title, type, time and source together. Tài liệu mới offers Mở môn học. Keep pin, read and delete actions in the overflow menu.

## Setup and settings

First run offers Xem thử trước, then faculty, programme when needed and Courses sign-in or Để sau. Bật nhắc requests notification permission. Settings groups are Tài khoản, Nhắc nhở, Giao diện and Khác. The last includes optional integrations, Hỏi Lumus, guides, device data and advanced update checks. Some actions are unavailable during sample mode.

Use short Vietnamese labels. Keep optional access separate from required sign-in. Show the source before applying changes, allow undo where supported and acknowledge failed syncs without discarding the last readable data.
