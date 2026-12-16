---
name: CourseFlow website
description: The public site for CourseFlow, drawn in the desktop app's own light world.
colors:
  blue: "#1d5fbf"
  blue-deep: "#174c99"
  tint: "#eaf3ff"
  sun: "#ffbf57"
  ink: "#161719"
  muted: "#64676e"
  rule: "#c9cbd0"
  line: "#e6e7ea"
  hover: "#eff0f2"
  sky: "#f7f8f9"
  paper: "#ffffff"
  band-text: "#dce8fb"
typography:
  display:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "clamp(46px, 5.9vw, 84px)"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "-0.038em"
  headline:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "clamp(34px, 3.6vw, 52px)"
    fontWeight: 600
    lineHeight: 1.06
    letterSpacing: "-0.03em"
  title:
    fontFamily: "Geist, system-ui, sans-serif"
    fontSize: "clamp(30px, 2.7vw, 40px)"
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
  section: "clamp(80px, 12vh, 140px)"
  container: "1312px"
components:
  button-primary:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.paper}"
    typography: "{typography.nav}"
    rounded: "{rounded.control}"
    padding: "0 20px"
    height: "46px"
  button-primary-hover:
    backgroundColor: "{colors.blue-deep}"
    textColor: "{colors.paper}"
  button-primary-big:
    backgroundColor: "{colors.blue}"
    textColor: "{colors.paper}"
    rounded: "14px"
    padding: "0 26px"
    height: "54px"
  button-light:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.blue}"
    rounded: "{rounded.control}"
    padding: "0 20px"
    height: "46px"
  button-light-hover:
    backgroundColor: "{colors.tint}"
    textColor: "{colors.blue-deep}"
  tab:
    textColor: "{colors.ink}"
    typography: "{typography.nav}"
    rounded: "{rounded.tab}"
    padding: "0 11px"
    height: "42px"
  tab-hover:
    backgroundColor: "{colors.hover}"
  tab-active:
    backgroundColor: "{colors.hover}"
    textColor: "{colors.ink}"
    padding: "0 14px"
  tab-indicator:
    backgroundColor: "{colors.blue}"
    rounded: "3px"
    width: "36px"
    height: "3px"
  tab-tooltip:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
    rounded: "{rounded.sm}"
    padding: "5px 10px"
  window-frame:
    backgroundColor: "{colors.paper}"
    rounded: "{rounded.window}"
  window-chrome:
    backgroundColor: "{colors.sky}"
    height: "40px"
    padding: "0 12px"
  notice-card:
    backgroundColor: "{colors.sky}"
    textColor: "{colors.ink}"
    rounded: "{rounded.card}"
    padding: "22px 24px"
  change-card:
    backgroundColor: "{colors.tint}"
    textColor: "{colors.ink}"
    rounded: "{rounded.card}"
    padding: "22px 24px"
  change-card-ask:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    rounded: "{rounded.card}"
    padding: "22px 24px"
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
    backgroundColor: "{colors.blue}"
    textColor: "{colors.paper}"
    padding: "clamp(64px, 10vh, 112px) 0"
  command-strip:
    backgroundColor: "rgb(0 0 0 / 0.2)"
    textColor: "{colors.paper}"
    rounded: "{rounded.control}"
    padding: "10px 12px 10px 16px"
---

# Design System: CourseFlow website

Scope: the static website in `site/` (home, `/privacy`, `/terms`). The desktop app in `apps/desktop` is native Iced and is out of scope here, but the two share their tokens: every colour above except `blue-deep` and `band-text` is the app's light theme from `apps/desktop/src/ui.rs`, and `sun` comes from the logo. Geist is the same face the app ships. If a shared token changes, change it in the app first and then copy it here.

## Overview

**Creative North Star: "The Window Itself"**

The website is a CourseFlow window. The top bar is the app's own tab bar, the hero is the real Hôm nay screen in a framed window, and scrolling the page plays the app's tab switch: the tab lights, the underline slides, the picture in the window crossfades. Visitors learn the app's navigation before they install it.

The world is the app's light theme and nothing more: white paper, near-black ink, one working blue, a pale blue tint for things the app has done for you, hairline rules, and the logo's sun-yellow used only as dots. Density is calm and roomy, with an 18px reading body, display headlines tracked tight, ruled lists where another site would use cards. The only depth on the page belongs to the app windows. Everything else is flat and separated by tone or a 1px line.

The legal pages are the same world in Read mode. They have no tour, a sticky side column with a language switch and a table of contents for each language, and a 68ch measure.

**Key Characteristics:**
- The app's tab bar, with one sliding blue underline, is the site navigation.
- Real app screenshots in rounded, softly lifted window frames, always captioned as sample data.
- Flat tonal surfaces: sky for what the school said, tint for what CourseFlow did.
- Ruled lists with hairline dividers, bulleted with sun dots.
- One full field of blue, the download band, near the end of the page.
- Geist in two weights only, 400 and 600.

## Colors

Cool, quiet neutrals with one confident blue and a single warm accent that never grows larger than a dot.

### Primary
- **Courses Blue** (`blue`): the action colour. Primary buttons, links, the active tab's icon, the sliding tab underline, focus rings, the emphasised half of the hero headline, and the download band's field.
- **Pressed Blue** (`blue-deep`): hover state for blue buttons and links. Site-only, because the app has no hover-darkened link.
- **Done-For-You Tint** (`tint`): the background for things CourseFlow produced or summarised, such as an applied schedule change, the legal summary panel, and text selection. Also the hover state of light buttons.

### Secondary
- **Logo Sun** (`sun`): taken from the logo's dot. Used only as small round marks: ruled-list bullets (7px), the period-dot after the download headline (0.22em), and the logo itself.

### Neutral
- **Ink** (`ink`): all body and heading text, the tooltip background.
- **Muted Slate** (`muted`): secondary prose, ledes, captions, labels, inactive TOC and language options.
- **Rule Grey** (`rule`): stronger dividers (table head underline, the divider between language versions), list markers on legal pages, the flow arrow between notice and change, the scrollbar thumb.
- **Hairline** (`line`): every 1px border. Window frames, chrome bottom, list dividers, table rows, the scrolled header's bottom edge.
- **Hover Grey** (`hover`): tab hover and active background, the language switch track.
- **Sky** (`sky`): window chrome, the notice card (the school's original words), inline code on legal pages.
- **Paper** (`paper`): the page background. The header is paper at 82% with a 14px blur (94% where backdrop-filter is unsupported).
- **Band Text** (`band-text`): secondary text on the blue download band only.

### Named Rules
**The Borrowed World Rule.** The site invents no colour. A new surface uses the app's tokens, and a genuinely new role is added to the app's theme first.

**The One Field Rule.** Blue fills a large area exactly once per page: the download band. Everywhere else blue is a line, a word, an icon, or a button.

**The Sun Is a Dot Rule.** Sun-yellow is always a small circle. It is never text, a fill, a border, or a background.

## Typography

**Display Font:** Geist (self-hosted woff2, fallback system-ui, sans-serif)
**Body Font:** Geist
**Label/Mono Font:** ui-monospace stack for commands and code only

**Character:** One neutral grotesk in two weights. Headlines get their character from tight negative tracking and balanced wrapping, never from a second family.

### Hierarchy
- **Display** (600, clamp 46 to 84px, line-height 1, -0.038em): the hero headline only, max 13ch. The second clause may be set in blue.
- **Headline** (600, clamp 34 to 52px, 1.06, -0.03em): section headings on the home page, max 20ch. The remind and download headings sit on the same scale (up to 48px and 64px).
- **Title** (600, clamp 30 to 40px, 1.12, -0.025em): tour chapter headings.
- **Doc heading** (600, 26px, 1.2): legal section headings. Legal h1 runs clamp 38 to 56px and h3 runs 19px.
- **Body** (400, 18px, 1.55; 17px under 520px): prose. Ledes run 19 to 20px in muted. Legal paragraphs cap at 68ch, home ledes at 46 to 58ch.
- **Body small** (400, 16px): ruled list items, table cells, footer-adjacent links.
- **Nav** (600, 16px): tab labels and buttons (17px in buttons, 18px in the big button).
- **Label** (600, 14px, sentence case): card status labels ("Đã tự cập nhật"), table headers, captions in 400.

### Named Rules
**The Two Weights Rule.** Geist 400 and 600 are the only weights shipped. Emphasis is 600 or blue, never italic (the hero `em` is upright blue).

**The Own Fonts Rule.** Fonts are served from `site/assets/fonts`. Nothing loads from a third-party font host.

## Layout

A single centred container (max 1312px) with a fluid gutter (clamp 20 to 64px). Sections open with generous fluid space (clamp 80 to 140px), and the tour and download band take more (up to 150 and 160px).

- **Hero:** headline, then a row with the lede on the left and the actions on the right (wrapping), then a full-width window whose bottom edge is cut by the fold.
- **Tour:** a two-column grid with a text column (300 to 400px) beside a sticky window (top 100px). Each chapter is about one viewport tall (min(78vh, 700px)), so one chapter matches one tab. The reminders section reuses the same two columns.
- **Notice to change pairs:** a three-track grid (1fr, 56px arrow, 1fr).
- **Legal Read layout:** a 220px sticky side column next to an article column of at most 720px.
- **Breakpoints:** at 1080px the tour collapses to one column. The sticky window hides and each chapter shows its own screenshot inline. At 820px the tabs drop their labels, the pairs stack with the arrow turned down, the download rows stack, the flows table becomes stacked rows, and the legal TOC hides (the language switch stays). At 520px the header button becomes a 46px icon-only square.
- Anchor scrolling is smooth with a 96px scroll padding for the sticky header.

## Elevation & Depth

Flat by default. Depth comes from tone (paper, sky, tint, hover) and 1px hairlines. The one lifted object is the app window, because it stands in for a real window on a desktop.

### Shadow Vocabulary
- **Window lift** (`box-shadow: 0 1px 2px rgb(22 23 25 / 0.06), 0 28px 60px -28px rgb(22 23 25 / 0.32)`): window frames only.
- **Inline shot lift** (`box-shadow: 0 24px 50px -30px rgb(22 23 25 / 0.35)`): the per-chapter screenshot on narrow screens, which is the same window idea without chrome.
- **Selected segment** (`box-shadow: 0 1px 2px rgb(22 23 25 / 0.1)`): the active option in the language switch.
- **Glass header** (`backdrop-filter: blur(14px) saturate(1.4)` over 82% paper): the sticky top bar. It gains a hairline bottom border once scrolled.

### Named Rules
**The Only Windows Float Rule.** Cards, panels, buttons, and bands never carry a shadow. If something needs to stand apart, give it a tonal background or a hairline.

## Shapes

Soft, consistent rounding taken from the app, scaled by object size: 6px for inline code, 8px for small chips and tooltips, 10px for tabs, 12px for buttons, command strips, and the language switch, 14px for the big button and inline shots, 16px for cards and panels, and 18px for window frames. Circles are kept for dots (sun bullets, chrome site dots). The tab indicator is a 3px pill. Borders are always 1px. Window frames clip their contents (`overflow: hidden`).

## Components

### Buttons
Solid, compact, and unadorned, matching the app's buttons.
- **Shape:** gently rounded (12px; 14px on the big hero button).
- **Primary:** blue with white text, 600 weight, 46px tall with 20px side padding, a leading 20px stroke download icon, and a 10px gap.
- **Hover / Active:** background shifts to pressed blue. On press it moves down 1px (0.2s with the house ease).
- **Light:** white with blue text, used only on the blue download band. Hover goes to tint.
- **Copy button:** a white 8px chip with blue 600 text inside the command strip. Its label changes to "Đã chép" for 2s.

### Navigation (the app tab bar)
- The brand (36px logo and 24px 600 wordmark), then five icon tabs, then the download button pushed right.
- Tabs are 42px tall with a 10px radius, ink icons (20px stroke SVG, stroke width 1.8), and no label at rest. Hover shows the hover-grey background and an ink tooltip under the tab.
- **Active:** hover-grey background, label shown, icon turns blue, and extra side padding.
- **Indicator:** a single 36px by 3px blue pill under the tab bar, centred under the active tab. It slides with `translate 0.45s cubic-bezier(0.16, 1, 0.3, 1)`. It is driven by scroll position (one section per tab) and by clicking. With reduced motion it jumps. Without JS, a static underline sits under the current tab.
- On mobile, labels hide, padding tightens, and the wordmark hides.

### Window Frame (signature)
- A paper body, 18px radius, a hairline border, and the window lift. Above the image is a 40px sky chrome strip. Below it is a hairline-topped caption in 14px muted that always states the shot is the real app with sample data.
- On the hero, the chrome starts as five URL pills (the five school sites). They fold away one by one (0.7s each, 90ms stagger), and the centred "CourseFlow" title appears. This plays once and is skipped with reduced motion.
- In the tour window, the screenshots stack and crossfade (opacity plus a 6px rise, 0.45s) as the active tab changes.

### Notice to Change Pair (signature)
- **Notice:** a sky card with a hairline border and 16px radius. It holds a 14px muted label, the school's words as a 19px quotation, and an optional muted citation.
- **Arrow:** a 28px stroke arrow in rule grey, turned 90 degrees when stacked.
- **Change (applied):** a tint card with no border, a muted label, the course name in 21px 600, the new detail in tabular numbers, and the action ("Hoàn tác") as blue 600 text.
- **Change (needs confirmation):** a paper card with a hairline border, a blue primary action, and a muted secondary action.

### Ruled List
- No bullets by default. The list has a hairline top, each item has 11px vertical padding and a hairline bottom, and items set in 16px.
- Reminder-style lists add a 7px sun dot before each item, aligned to the baseline.
- The data-flows table follows the same idea: hairline rows, a rule-grey head underline, 14px muted heads, row heads in 600, and the last column muted.

### Download Band
- The page's one field of blue, full bleed. The headline ends in a sun dot, secondary text uses band text, and dividers are white at 28% opacity.
- Each OS row is a grid (220px name, description, light button). A full-width command strip uses 20% black, a 12px radius, white monospace text, and the copy button.
- Focus rings turn white inside the band.

### Legal Read Layout
- **Language switch:** a hover-grey segmented track (12px radius, 4px padding). The active option is a paper segment with ink text and the selected-segment shadow, and inactive options are muted 600. The active option follows whichever language article is in view.
- **TOC:** an ordered list without numbers, with a hairline left edge, muted links in 15px (ink on hover), and a separate list for each language (`ol[lang]`). Only the list for the article in view is shown.
- **Article:** a summary panel in tint (16px radius), 68ch paragraphs, rule-grey list markers, and inline code in sky with a hairline and 6px radius. The two language versions are separated by a rule-grey divider and an "about the other language" link.

### Focus
2px blue outline with a 3px offset and an 8px radius on every focusable element (white on the blue band).

## Do's and Don'ts

### Do:
- **Do** take colours from the app's light theme (`apps/desktop/src/ui.rs`) and keep the two in step.
- **Do** show the product with real app screenshots in a window frame, captioned as sample data.
- **Do** use the single sliding blue underline for any tab-style navigation, with one indicator per bar.
- **Do** separate content with 1px hairlines (`line`) and tonal fills before reaching for a container.
- **Do** keep sun-yellow to small round dots.
- **Do** use stroke SVG icons at 20px with stroke width 1.8 and round caps, inlined as symbols.
- **Do** respect `prefers-reduced-motion`: the fold, crossfade, and underline slide all reduce to instant states.

### Don't:
- **Don't** add colours, gradients, or a second accent that the app does not have.
- **Don't** put shadows on cards, panels, or buttons. Only window frames float.
- **Don't** fill large areas with blue except the download band.
- **Don't** use weights other than 400 and 600, or a second typeface for display.
- **Don't** present features as a grid of icon cards. Features are shown as screenshots plus ruled lists.
- **Don't** use mock or illustrated UI, invented metrics, or testimonials.
- **Don't** load fonts or scripts from third-party hosts or add analytics.
