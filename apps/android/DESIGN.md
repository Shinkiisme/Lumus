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

Use Be Vietnam Pro at 400, 500 and 600, with tabular numerals. The type scale includes 26sp headings, 17sp medium titles and 16sp body text. Allow wrapping for long titles and larger system text. Text meets 4.5:1 against its ground in both themes; the third ink is for icons only. Keep touch targets at least 48dp and matching descriptions on icon buttons.

## Thread and light

What is chosen, switched or going on is drawn with two things from [Thread.kt](app/src/main/java/io/lumus/android/Thread.kt): a thread, and a light with a blue cap on it. A yellow light is on, a grey one is off. A light shows a face only while it is touched, so Đóm stays the only one that always looks around. Keep to one glowing light per group.

- The tab bar hangs on a thread that gives way over the open tab. A light sits there and shines on the icon. Đóm takes its place on a page without a time marker.
- A switch is a light that slides along its thread. The whole row is the control, never the light alone. With two choices side by side a tap anywhere changes to the other.
- Hours before a deadline or an exam are lights on one thread that ends in the thing itself. One of several steps is a light that slides, and can be dragged, down a thread.
- Pulling a page down bends a thread. Work going on is a light running along it. Hoàn tác shows the time left as a thread getting shorter. A field being typed in gets a blue thread along its foot.

Buttons stay round blocks, blue for the one main action. With reduced motion everything goes straight to its end.

## Pressing

A touch leaves a warm light under the finger, behind the words, inside the shape of what was pressed. Buttons and tabs also sink a little. A page row gets a round ground 12dp wider than its text (`rowGround`, or `rowBleed` inside the page margin), so text stays on the 22dp edge.

An empty search field and the Hỏi Lumus draft have a round microphone button. While dictating, show live text and a blue stop button that pulses gently unless reduced motion is on.

## Course blocks

Keep the course colour across the calendar, a subject tile and a task heading. Ten paper and ink pairs live in the theme. The light sheet mixes white into the upper left and tapers the 62° hatch towards the text. The next class has a subtle shadow. A scheduled exam reverses the emphasis with a solid course colour. Rows for work use a circle on the left and the due time on the right.

## A day on a phone

The five labelled tabs are Hôm nay, Deadline, Lịch, Môn học and Tin trường. The bell and gear close the header of all five, after the page's own actions. Hỏi Lumus floats over the lower right of all five; it leaves while a list is read downwards, and every list ends with room for it. A lesson, an exam and a task's page open it too: the chat then names that item above the field ("Đang mở: …") and offers only requests about it. A title shrinks before it wraps. Lịch puts Tuần and Tháng under the title. On a low screen the tab labels sit beside their icons. Search, filters and add actions belong to the relevant page. A detail view has a way back.

- [Hôm nay](../../docs/android-today.png) puts the next room and time first. Later classes are compact. After the last class, show the next available lesson. Keep a missing timetable distinct from a free day. The next exam, any change awaiting confirmation, work due today, tomorrow and finished items follow as applicable.
- Đóm stands on the time line, reacts to touch and eats a tick. Holding and releasing changes theme. Pull the line down to refresh. Keep the marker usable with Đóm off. Respect reduced motion.
- [Deadline](../../docs/android-deadline.png) leads with the closest open task, then groups the list. A tick marks completion on this device. Actual submission needs review and confirmation.
- [Lịch](../../docs/android-week.png) has a week strip and the selected day's hours. Month cells show a scheduled exam, a count of open tasks or a dot. Upcoming exams and the full exam list follow the timetable.
- [Môn học](../../docs/android-subjects.png) uses a grid with the next lesson or exam, task count and unread materials when known. The detail view keeps downloads and browser links distinct. New or changed items lead their section. A Classroom link opens in a browser.
- Tin trường opens with six drawn objects, each with its name, on one thread. A tap or a drag sets the light under a topic; a second tap, Back or Xem tất cả shows every post again. Sắp hết hạn holds at most three posts due within 14 days, only those most students must act on. Events, jobs, scholarships and loans join it once saved, given a reminder or filtered to. Its × means Không quan tâm and can be undone. The rest stand under Hôm nay, Hôm qua, Tuần này… An unread title is bold and its object carries a light.
- An article shows its whole text with its own headings, and no folding. The deadline card keeps Nhắc tôi and Xem câu ghi hạn, which goes to the sentence. From three headings on, a thread with a knot for each runs beside the text. Mở bài gốc comes last. Nhắc tôi opens a review of suggested dates. Only confirmation saves work.
- A notice keeps its title, type, time and source together. Tài liệu mới offers Mở môn học. Keep pin, read and delete actions in the overflow menu.

## Setup and settings

First run offers Xem thử trước, then faculty, programme when needed and Courses sign-in or Để sau. Bật nhắc requests notification permission. Settings fits one screen at the default text size and has no section headings: Courses, Khoa, Google và Portal (a sheet with Classroom, Calendar and Portal), Nhắc nhở và thông báo (one page that also fits one screen: on or off, hours before a deadline and an exam, quiet hours, mode, then Tuỳ chỉnh with each type and the refresh interval), Nền tối, Cỡ chữ, Đóm, Hướng dẫn and Góp ý, then a footer with privacy, device data and the version (update checks). Some actions are unavailable during sample mode.

Lists have no lines between rows. Row text sits on the same left edge as the page title. A subject page lists materials, then teachers, then other actions, and ends with a quiet Không còn buổi học pill, which becomes Mở lại môn once the course is closed.

Use short Vietnamese labels. Keep optional access separate from required sign-in. Show the source before applying changes, allow undo where supported and acknowledge failed syncs without discarding the last readable data.
