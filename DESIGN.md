---
name: Lumus website
description: A Vietnamese student’s Monday, with a working time marker, real app screens and a local film.
colors:
  ink: "#121926"
  muted: "#5a6372"
  blue: "#164fda"
  tint: "#e9efff"
  paper: "#ffffff"
  rule: "#e8ebf0"
  soft: "#f1f3f7"
  night: "#0f1218"
  night-ink: "#f0f3f8"
  night-blue: "#9db8ff"
typography:
  display:
    fontFamily: "Lumus, sans-serif"
    fontSize: "clamp(40px, 4.1vw, 55px)"
    fontWeight: 600
    lineHeight: 1.18
    letterSpacing: "-0.04em"
  headline:
    fontFamily: "Lumus, sans-serif"
    fontSize: "clamp(30px, 3vw, 40px)"
    fontWeight: 600
    lineHeight: 1.18
    letterSpacing: "-0.04em"
  body:
    fontFamily: "Lumus, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.55
rounded:
  control: "13px"
  course: "20px"
  window: "22px"
spacing:
  gutter: "20px"
  container: "1120px"
---

# Lumus on the web

A student checking the site between lectures should be able to read the next room, try a tick and get the right file from the first screen. Write to that student in short Vietnamese sentences. Use the names on the buttons in Lumus. Keep the legal pages readable in Vietnamese and English.

## A Monday on white paper

The sample week starts on Monday 28 December 2026. The first view opens at 12:20 with Kỹ năng mềm in E202, Cơ sở dữ liệu in C23 and two assignments due that evening. Mark the example “Dữ liệu mẫu” once. The same courses, deadlines and rooms appear in the week view, the documents and the film.

Start with the two questions and the download on the left, the working sample on the right. At 850 px and below the questions sit above the sample. The small screen title scales from 33 to 42 px. Keep a 20 px margin on phones and cap the page at 1120 px. Use the app’s local Lumus Sans regular and semibold fonts. Body text is 16 px, introductory copy 18 px on wide screens and 16 px on phones.

Use blue for actions, selected items and the time line. Courses carry their own colours. Keep the room large and leave clear paper behind the title and time. The tapered lines thicken towards the lower right. Resize the SVG to the actual course block. A fixed vector supplies the same texture without scripting. Keep decoration outside the course blocks to a minimum.

## Follow the time line

- Đóm stands on the blue line, follows the pointer and reacts to a poke. A checked assignment sends its tick to Đóm above the rows. Keep the title and Hoàn tác visible. State that the check stays on this device. A submission to Courses needs confirmation in the app.
- Give the week its own wide window with one soft shadow. Show the Android week on phones. The capture can be opened at full size. Keep the other app screens available under the week.
- In Một ngày cùng Đóm, drag the marker or use the arrow keys from 07:00 to 23:00. Use a native range control and allow vertical touch scrolling. Follow Hôm nay for the countdown, current class, changed room, last class, next morning and completed work. At 18:00 the section takes the app’s dark palette. Đóm closes its eyes at 22:00. These are sample times for the site.
- Place the actual Tài liệu mới message beside the tall Android course. Preserve the filename, source labels and Mở môn học action at reading size. A separate forum excerpt offers Thêm hạn and Bỏ qua. Only the first choice adds a row to the example. Either choice can be undone.
- Lumus đọc giúp bạn puts the sentence from the post above what it did: a changed room with Hoàn tác, a make-up lesson that waits for Thêm vào lịch, a typed notice beside its Quét result, and a live review panel where adding the missing PDF changes the check line. Say once that this reading runs on the student’s own machine.
- Tin trường sits on a soft grey band as one live card: a short list beside the open post, where Nhắc tôi adds a reminder row.
- Hỏi Lumus is one narrow column of answers the app really gave. The follow-up appears after the first news question. Without JavaScript all three answers are shown.
- Let visitors start the film or jump to a chapter. Keep its 16:9 area reserved, with native playback controls and a Vietnamese caption track. Avoid autoplay. Chapter times have their own column so wrapped titles align. On a laptop the film and its chapters fit one screen side by side. On narrow screens the chapters sit below the film. A file under /assets is cached for a week, so raise its ?v= number when its content changes.
- End with a short privacy explanation, questions, installation instructions and Đóm asleep on the same line. Put warnings beside the relevant download. A visitor on iPhone can go straight to the instructions for Google Calendar.

## Reading and maintenance

The static pages in [site](site/) have no build step or tracking. Keep all fonts, vectors, screens, film and captions local. Use only real app captures, code drawings and type. Keep the largest screenshot source at least twice the displayed size. Reserve space for media before it loads. Keep text contrast at least 4.5 to 1, with a visible keyboard outline.

With reduced motion, show three still times instead of the slider. Keep ticking and choosing a deadline usable without travel animations. Without JavaScript the three times, sample post, app images, video controls, questions, links and installers remain in the page.

Keep the articles on [privacy](site/privacy/index.html) and [terms](site/terms/index.html) in the HTML. Both languages have direct anchors. On a wide screen the contents stay beside a reading column of up to 740 px. On phones the language links sit above the articles. Preserve the Google scope names and review the content security policy when changing any inline script.

Use [the release script](scripts/update-site-release.py) on a copy to check the version links before publishing. The Android package label follows the release script’s exact format. The main button takes its file from the matching installation section.
