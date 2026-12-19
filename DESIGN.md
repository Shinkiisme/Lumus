---
name: Lumus website
description: The public site for Lumus, with real desktop and Android screenshots and interactive examples.
colors:
  blue: "#164fda"
  blue-deep: "#1539af"
  tint: "#eaf3ff"
  stage: "#1448ca"
  ink: "#0b2247"
  muted: "#45516a"
  rule: "#c9cbd0"
  line: "#e6e7ea"
  hover: "#eff0f2"
  sky: "#f7f8f9"
  paper: "#ffffff"
typography:
  display:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "min(6.85vw, 94px)"
    fontWeight: 600
    lineHeight: 1.05
    letterSpacing: "-0.04em"
  headline:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "clamp(36px, 3.8vw, 56px)"
    fontWeight: 600
    lineHeight: 1.12
    letterSpacing: "-0.04em"
  title:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: 1.55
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
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    typography: "{typography.nav}"
    rounded: "{rounded.pill}"
    padding: "0 21px"
    height: "46px"
  button-primary-hover:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.paper}"
  button-primary-big:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.paper}"
    rounded: "{rounded.pill}"
    padding: "0 22px"
    height: "52px"
  button-primary-big-hover:
    backgroundColor: "{colors.blue-deep}"
  feature-tab-active:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.stage}"
    rounded: "{rounded.control}"
    height: "48px"
  feature-tab-active-compact:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.stage}"
    rounded: "{rounded.tab}"
    height: "46px"
  reminder-input:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.tab}"
    height: "46px"
    padding: "6px 10px"
  preview:
    rounded: "{rounded.card}"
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
    backgroundColor: "{colors.tint}"
    textColor: "{colors.ink}"
    padding: "clamp(76px, 8vw, 124px) 0"
  command-strip:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    rounded: "{rounded.control}"
    padding: "10px 12px 10px 16px"
---

# Design System: Lumus website

## Overview

**Creative North Star: "A student's schedule"**

The static website in `site/` uses the Lumus Prism logo, Geist type and screenshots from the desktop and Android apps. Its own palette and layout are independent of native app themes.

Use real app captures with sample data so students can see where to find a room, an exam or a deadline. The interactive planner and reminder let them try a change and see the result.

**Key Characteristics**

- Two questions about today's classes and assignments, the first in ink and the second in blue.
- Six fixed controls above matching desktop and Android screenshots of the selected feature.
- A visible sample data label on screenshots and the weekly planner.

## Colors

Use stage blue for the second question and the panel behind the screenshots. Use blue for links and primary actions on light backgrounds, deepening it on hover. The reminder example and footer use ink, the planner sits on pale grey, and the download area and legal summaries use the light blue tint.

**The Focus Rule.** Use a 2px blue focus outline on light backgrounds and a light outline on blue or ink. Inset the ring on controls inside the image viewer.

## Typography

Use self-hosted Geist 400 for prose and 600 for headings and actions. The title scales to `6.65vw` at 1150px, `6.2vw` at 960px and `min(11.4vw, 70px)` at 760px and below. Use tabular numerals for the schedule and reminder time. Set commands in the system monospace font. Geist uses the SIL Open Font License.

**The Vietnamese Type Rule.** Keep diacritics clear of adjacent lines.

## Layout

- Centre the page in a 1352px container with 20–64px gutters. Keep the white header sticky. At 760px and below, use a compact menu and stack the introduction above the actions.
- Keep all six controls in place above the captures. Above 960px, show desktop on the left and Android on the right in a 3.17 to 1 grid so both screenshots have the same height. Extend the blue panel into the gutters.
- From 561px to 960px show the desktop screen with a link to Android. At 560px and below show Android with a link to desktop. Split the six controls into two rows of three at 760px and below.
- Keep the data flow table under its own summary. Stack the cells at 820px and allow long destination names to wrap.

## Elevation & Depth

Place screenshots directly on the blue background. Use a soft shadow (`0 10px 42px -14px #00000028`) beneath the update prompt where it overlaps the weekly planner. Dim the page behind the image and video dialogs.

## Shapes

Use gently rounded corners (16px) for screenshots, the planner and sample notification. Use pill buttons for downloads and reminder choices. The selected feature has 12px corners, reduced to 10px at 960px and below. The blue panel has 24px corners, reduced to 18px at 760px and below.

## Components

### Product media

- Open on “Hôm nay” with “Dữ liệu mẫu” visible. The desktop images in `site/assets/app/` come from the captures in `docs/`.
- The six `android-*.webp` images come from Lumus Android v0.2.1 in sample mode on an emulator, with the system bar cropped out. Match the desktop example on Sunday 13 December 2026 at 18:30. The weekly planner shows 14–20 December.
- Change both screens, the explanation and the next action together. Support arrow keys, switching devices within a topic, zooming around the selected point and swiping between unzoomed images.
- Play `site/assets/lumus.mp4` only on request, inline in the FAQ or in a dialog with eight chapters. Use `site/assets/app/demo.webp` as the poster and `site/assets/lumus.vi.vtt` for Vietnamese captions.

### Interactive examples

- Let visitors add a make-up class, try a room change and undo either action in the sample planner. Keep the sample label visible.
- Use Lab 05 at 21:00 and SQL at 23:59 from the screenshots, plus a midnight example. Let visitors edit the deadline and select a reminder 15, 30 or 60 minutes earlier. Show the resulting day and time, including reminders on the previous day.

### Downloads

Use an ink download button in the home header and a blue one in the introduction. Centre the platform selector above the installer links and expandable instructions. Prefer the linked platform, then the detected system.

### Legal Read Layout
- **Language switch:** a hover-grey segmented track (12px radius, 4px padding). The active option is a paper segment with ink text and the selected-segment shadow, and inactive options are muted 600. The active option follows whichever language article is in view.
- **TOC:** an ordered list without numbers, with a hairline left edge, muted links in 15px (ink on hover), and a separate list for each language (`ol[lang]`). Only the list for the article in view is shown.
- **Article:** a summary panel in tint (16px radius), 68ch paragraphs, rule-grey list markers, and inline code in sky with a hairline and 6px radius. The two language versions are separated by a rule-grey divider and an "about the other language" link.

## Do's and Don'ts

### Do

- Keep diagrams and fonts local, preserve visible keyboard focus and make the page usable without animation.
- Keep sample data distinguishable from real student information.
- Use only published download links. Keep downloads and installation instructions accessible without scripting.

### Don't

- Avoid AI-generated imagery, decorative illustrations and simulated device frames on the landing page.
- Keep decorative illustrations off the legal pages.
- Avoid fabricated metrics, testimonials, third-party scripts and analytics.
