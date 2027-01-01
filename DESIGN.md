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

Start with the two questions across the top, the short promise and the download beside them, then the working window below. The window shows real pictures of the app with buttons where the app has them. At 680 px and below it shows the phone pictures. Mark the example “Dữ liệu mẫu” once. Use the app’s local Lumus Sans regular and semibold fonts. Body text is 18 px, 17 px on phones.

Use blue for actions, selected items and the time line. Courses carry their own colours. Keep the room large and leave clear paper behind the title and time. The tapered lines thicken towards the lower right. Resize the SVG to the actual course block. A fixed vector supplies the same texture without scripting. Keep decoration outside the course blocks to a minimum.

## The page, top to bottom

- The window: tabs, Hỏi, search, notifications and settings change the picture. A tick on Hôm nay sends a crumb to Đóm. Check the button positions against the pictures whenever the app header or the phone bar changes.
- Nhờ Lumus dời buổi học: a sentence, the card, Đồng ý, Sửa or Thôi, then Hoàn tác. Beside it, editing by hand and a personal mark next to the real deadline.
- Khi trường báo đổi lịch: one school notice that covers several classes, a changed room and a make-up lesson, each with its own choice.
- Đọc tin, quét ảnh và kiểm tra bài: news closing soon, a scanned notice and the file check before handing in.
- The week on the desktop, then the phone with its own thread and light.
- Data, film with chapters, downloads with the install guides, questions, and Đóm asleep on the last line. A file under /assets is cached for a week, so raise its ?v= number when its content changes.

The controls borrow the app’s small tricks: feelers on a hovered menu link and the current chapter, wings on the main download button, the moon turning into a sun, and Đóm standing on the time field. Keep them to the controls that the app also has.

## Reading and maintenance

The static pages in [site](site/) have no build step or tracking. Keep all fonts, vectors, screens, film and captions local. Use only real app captures, code drawings and type. Keep the largest screenshot source at least twice the displayed size. Reserve space for media before it loads. Keep text contrast at least 4.5 to 1, with a visible keyboard outline.

With reduced motion nothing travels: wings, feelers and Đóm appear where they belong. Without JavaScript the app pictures, sample posts, video controls, questions, links and installers remain in the page.

Keep the articles on [privacy](site/privacy/index.html) and [terms](site/terms/index.html) in the HTML. Both languages have direct anchors. On a wide screen the contents stay beside a reading column of up to 740 px. On phones the language links sit above the articles. Preserve the Google scope names and review the content security policy when changing any inline script.

Use [the release script](scripts/update-site-release.py) on a copy to check the version links before publishing. The Android package label follows the release script’s exact format. The main button takes its file from the matching installation section.
