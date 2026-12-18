---
name: Lumus website
description: The public site for Lumus, illustrated from morning classes to evening study.
colors:
  blue: "#164fda"
  blue-deep: "#1539af"
  tint: "#eaf3ff"
  lamplight: "#ffdb99"
  ink: "#0b2247"
  muted: "#45516a"
  rule: "#c9cbd0"
  line: "#e6e7ea"
  hover: "#eff0f2"
  sky: "#f7f8f9"
  paper: "#ffffff"
  morning: "#eef6ff"
  night: "#061331"
typography:
  display:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "clamp(78px, 7.6vw, 118px)"
    fontWeight: 600
    lineHeight: 1.02
    letterSpacing: "-0.058em"
  emphasis:
    fontFamily: "Newsreader, Georgia, serif"
    fontStyle: "italic"
    fontWeight: 500
    fontSize: "1.1em"
    lineHeight: 1
    letterSpacing: "-0.045em"
  headline:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "clamp(38px, 4.25vw, 68px)"
    fontWeight: 600
    lineHeight: 1.12
    letterSpacing: "-0.05em"
  title:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: 1.12
    letterSpacing: "-0.025em"
  doc-heading:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "26px"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.015em"
  body:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "18px"
    fontWeight: 400
    lineHeight: 1.55
  body-small:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.55
  nav:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 600
  label:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 600
  code:
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"
    fontSize: "0.86em"
    fontWeight: 400
rounded:
  xs: "6px"
  sm: "8px"
  tab: "10px"
  control: "12px"
  card: "16px"
  window: "18px"
  pill: "999px"
spacing:
  sm: "8px"
  md: "16px"
  lg: "24px"
  xl: "48px"
  gutter: "clamp(20px, 4.4vw, 64px)"
  section: "clamp(76px, 8vw, 124px)"
  container: "1352px"
components:
  button-primary:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.paper}"
    typography: "{typography.nav}"
    rounded: "{rounded.pill}"
    padding: "0 21px"
    height: "46px"
  button-primary-hover:
    backgroundColor: "{colors.blue-deep}"
    textColor: "{colors.paper}"
  button-primary-big:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.paper}"
    rounded: "{rounded.pill}"
    padding: "0 25px"
    height: "56px"
  campus-switch:
    backgroundColor: "#ffffffd9"
    textColor: "{colors.ink}"
    rounded: "22px"
    padding: "13px 15px 13px 21px"
  campus-switch-evening:
    backgroundColor: "#061331d9"
    textColor: "{colors.paper}"
  preview:
    backgroundColor: "#162030"
    rounded: "2.6% / 4%"
  summary-panel:
    backgroundColor: "{colors.tint}"
    textColor: "{colors.ink}"
    rounded: "{rounded.card}"
    padding: "20px 24px"
  lang-switch:
    backgroundColor: "{colors.hover}"
    rounded: "{rounded.control}"
    padding: "4px"
  lang-switch-option:
    textColor: "{colors.muted}"
    rounded: "9px"
    padding: "6px 12px"
  lang-switch-option-active:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
  download-band:
    backgroundColor: "#c2dbff"
    textColor: "{colors.ink}"
    padding: "max(120px, 9vw) 0 max(275px, 23vw)"
  command-strip:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    rounded: "{rounded.control}"
    padding: "10px 12px 10px 16px"
---

# Design System: Lumus website

The static website in `site/` uses the Lumus logo, Geist type and screenshots from the desktop and Android apps. Its own palette and layout are independent of native app themes.

## Direction

The students and bicycle on the path at the start of the page reappear on a hill at sunset. Between those scenes, show actual Lumus screenshots on a classroom desk, a weekly planner and a reminder beside a reading lamp. Use sample data in every demonstration.

## Typography

Use self-hosted Geist 400 and 600 for text and controls. Reserve Newsreader Medium Italic for “Lumus lo nhớ.” in the opening headline. Use upright Geist 600 for section headings and highlight the closing phrase in blue or warm yellow. Keep Vietnamese accents clear of adjacent lines. Set commands in the system monospace font. Both bundled fonts use the SIL Open Font License.

## Layout and components

- Centre the page in a 1352px container with 20–64px gutters. Keep the header transparent above the opening title and opaque while reading. On phones use a compact menu.
- Use the portrait campus paintings at 760px and below. Keep the students and path visible at the bottom. Match the initial scene to local time, with evening from 18:00 until 06:00. The switch pairs the 07:30 class with the 23:59 deadline. Both are examples.
- As the reader scrolls, the paper plane crosses the gap above the feature tour and descends towards the calendar. With reduced motion, keep the plane still and switch scenes instantly. Play the captioned video only on request.
- Place the feature choices above the classroom. At 760px and below use two rows, with the text above the devices. Keep keyboard controls and touch swipes in the image viewer.
- Let visitors add a make-up class, try a room change and undo either action in the sample planner. Keep the sample label visible.
- Place the reminder controls on the dark wall. Show the time of the sample notification for the selected lead time, including the previous day for midnight deadlines.
- Keep the data flow table under its own summary. Stack the cells at 820px and allow long destination names to wrap.
- Pair the backpack with the privacy explanation and the books with the FAQ. Keep legal pages free of the illustrative scenes.
- End with the platform selector in the open sky above the sunset. Prefer the linked platform, then the detected system. Keep downloads and installation instructions accessible without scripting.

### Legal Read Layout
- **Language switch:** a hover-grey segmented track (12px radius, 4px padding). The active option is a paper segment with ink text and the selected-segment shadow, and inactive options are muted 600. The active option follows whichever language article is in view.
- **TOC:** an ordered list without numbers, with a hairline left edge, muted links in 15px (ink on hover), and a separate list for each language (`ol[lang]`). Only the list for the article in view is shown.
- **Article:** a summary panel in tint (16px radius), 68ch paragraphs, rule-grey list markers, and inline code in sky with a hairline and 6px radius. The two language versions are separated by a rule-grey divider and an "about the other language" link.

### Focus
Use a 2px blue focus outline on light backgrounds and a warm yellow outline over the night sky. Inset the ring on controls inside the image viewer.

## Guardrails

Keep diagrams and fonts local, preserve visible keyboard focus and make the page usable without animation. Keep sample data distinguishable from real student information. Use only published download links. Avoid fabricated metrics, testimonials, third-party scripts and analytics.
