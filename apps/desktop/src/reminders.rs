use crate::alerts::{Flag::*, NONE, Preferences, window};
use crate::platform::{data_dir, notify};
use crate::{
    CONTENTS, DISCUSSIONS, FORUMS, INVALID_TOKEN, LIST, Result, SITES, Site,
    agenda::{self, Status, night_note},
    check, client, login, request,
};
use chrono::{Local, Timelike};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Write,
};

// Per account, store only assignment IDs, due timestamps and the last reminder window.
type History = BTreeMap<u64, (i64, i64)>;
// The deadlines last shown on this device.
#[cfg(not(lumus_mobile))]
pub(crate) const SAVED_ITEMS: &str = "items.json";
#[cfg(lumus_mobile)]
pub(crate) const SAVED_ITEMS: &str = "agenda.json";
// Sent notifications, newest first: (unix seconds, kind, body, Courses link, content).
pub type Notice = (i64, String, String, String, Article);
// Keep pre-existing plain strings readable, including pinned notifications.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum Article {
    Plain(String),
    Courses {
        text: String,
        anchors: Vec<(usize, usize, String)>,
    },
}
impl From<String> for Article {
    fn from(text: String) -> Self {
        Self::Plain(text)
    }
}
impl From<&str> for Article {
    fn from(text: &str) -> Self {
        Self::Plain(text.into())
    }
}
impl std::ops::Deref for Article {
    type Target = String;
    fn deref(&self) -> &String {
        match self {
            Self::Plain(s) | Self::Courses { text: s, .. } => s,
        }
    }
}
impl Article {
    #[cfg(lumus_mobile)]
    pub fn mobile(self) -> (String, Option<String>) {
        match self {
            Self::Plain(text) => (text, None),
            Self::Courses { text, anchors } => (text, serde_json::to_string(&anchors).ok()),
        }
    }
    #[cfg(not(lumus_mobile))]
    pub fn has_links(&self) -> bool {
        match self {
            Self::Plain(text) => text.contains("://"),
            Self::Courses { anchors, .. } => !anchors.is_empty(),
        }
    }
    pub fn parts(&self) -> Vec<(String, Option<String>)> {
        let Self::Courses { text, anchors } = self else {
            return agenda::article_parts(&agenda::readable_text(self));
        };
        let mut parts = Vec::new();
        let mut cursor = 0;
        for (start, end, url) in anchors {
            if *start < cursor || end <= start {
                continue;
            }
            let Some(label) = text.get(*start..*end) else {
                continue;
            };
            let Some(target) = agenda::browser_url(url) else {
                continue;
            };
            if cursor < *start {
                parts.push((text[cursor..*start].into(), None));
            }
            parts.push((label.into(), Some(target)));
            cursor = *end;
        }
        if cursor < text.len() {
            parts.push((text[cursor..].into(), None));
        }
        parts
    }
    fn join(self, separator: &str, other: Self) -> Self {
        let (mut text, mut anchors) = self.into_fields();
        let (tail, links) = other.into_fields();
        text.push_str(separator);
        let offset = text.len();
        anchors.extend(
            links
                .into_iter()
                .map(|(a, b, url)| (a + offset, b + offset, url)),
        );
        text.push_str(&tail);
        Self::Courses { text, anchors }
    }
    fn into_fields(self) -> (String, Vec<(usize, usize, String)>) {
        match self {
            Self::Plain(text) => (text, vec![]),
            Self::Courses { text, anchors } => (text, anchors),
        }
    }
    pub fn prepend(self, prefix: String) -> Self {
        if prefix.is_empty() {
            self
        } else {
            Self::Plain(prefix).join("\n", self)
        }
    }
}

type State = (std::path::PathBuf, Vec<u8>);
#[derive(Default)]
pub(crate) struct Pending {
    pub(crate) details: grouping::Details,
    silent: Vec<Notice>,
    notices: Vec<Notice>,
    files: Vec<State>,
    courses: Vec<(Site, agenda::Loaded)>,
}

pub(crate) fn filename(site: Site, kind: &str, account: u64) -> String {
    if site == SITES[0] {
        format!("{kind}-{account}.json")
    } else {
        format!("{kind}-{}-{account}.json", site.key)
    }
}
const KEPT: usize = 200;

const STATE_ERROR: &str =
    "Lumus chưa đọc hoặc ghi được lịch sử nhắc hạn. Kiểm tra quyền ghi trong thư mục dữ liệu.";

fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';').filter(|&i| i <= 12) {
            let entity = &after[..semi];
            if let Some(decoded) = decode_entity(entity) {
                out.push_str(decoded);
                rest = &after[semi + 1..];
                continue;
            }
            if let Some(ch) = decode_numeric_entity(entity) {
                if ch != '\0' && (!ch.is_control() || matches!(ch, '\t' | '\n' | '\r')) {
                    out.push(ch);
                }
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn decode_entity(entity: &str) -> Option<&'static str> {
    Some(match entity {
        "nbsp" | "ensp" | "emsp" | "thinsp" => " ",
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        "bull" => "•",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "laquo" => "«",
        "raquo" => "»",
        "rarr" => "→",
        "larr" => "←",
        "harr" => "↔",
        "times" => "×",
        "divide" => "÷",
        "le" => "≤",
        "ge" => "≥",
        "ne" => "≠",
        "plusmn" => "±",
        "copy" => "©",
        "reg" => "®",
        "deg" => "°",
        "shy" | "zwj" | "zwnj" => "",
        _ => return None,
    })
}

fn decode_numeric_entity(entity: &str) -> Option<char> {
    let num = entity.strip_prefix('#')?;
    let code = if let Some(hex) = num.strip_prefix(['x', 'X']) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        num.parse::<u32>().ok()?
    };
    char::from_u32(code)
}

fn parse_attr<'a>(mut attrs: &'a str, target: &str) -> Option<&'a str> {
    loop {
        attrs = attrs.trim_start();
        if attrs.is_empty() {
            return None;
        }
        let name_end = attrs
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/')
            .unwrap_or(attrs.len());
        if name_end == 0 {
            attrs = &attrs[1..];
            continue;
        }
        let name = &attrs[..name_end];
        attrs = attrs[name_end..].trim_start();
        let value = if let Some(after_eq) = attrs.strip_prefix('=') {
            let after_eq = after_eq.trim_start();
            if let Some(quote @ ('"' | '\'')) = after_eq.chars().next() {
                let inner = &after_eq[1..];
                let (val, rest) = inner.split_once(quote)?;
                attrs = rest;
                Some(val)
            } else {
                let end = after_eq
                    .find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(after_eq.len());
                let val = &after_eq[..end];
                attrs = &after_eq[end..];
                Some(val)
            }
        } else {
            None
        };
        if name.eq_ignore_ascii_case(target) {
            return value;
        }
    }
}

fn find_tag_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    for (i, &b) in bytes.iter().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
    }
    None
}

fn parse_tag(raw: &str) -> Option<(bool, bool, String, &str)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (closing, rest) = if let Some(after) = trimmed.strip_prefix('/') {
        (true, after.trim_start())
    } else {
        (false, trimmed)
    };
    let name_end = rest
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(rest.len());
    let name_raw = &rest[..name_end];
    if !name_raw
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic())
        || !name_raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b':')
    {
        return None;
    }
    let attrs_raw = rest[name_end..].trim();
    let (self_closing, attrs) = if !closing && let Some(before) = attrs_raw.strip_suffix('/') {
        (true, before.trim_end())
    } else {
        (false, attrs_raw)
    };
    Some((closing, self_closing, name_raw.to_ascii_lowercase(), attrs))
}

fn is_skip_tag(tag: &str) -> bool {
    matches!(
        tag,
        "style" | "script" | "head" | "title" | "xml" | "noscript" | "template"
    )
}

#[derive(Clone, Copy)]
enum ListKind {
    Unordered,
    Ordered(u64),
}

struct ListLevel {
    kind: ListKind,
    li_open: bool,
}

struct HtmlFormatter {
    out: String,
    pending_breaks: u8,
    from_br: bool,
    pending_space: bool,
    in_pre: usize,
    list_stack: Vec<ListLevel>,
    li_marker_start: Option<(usize, u8)>,
    in_cell: bool,
    row_cells: usize,
    cell_has_content: bool,
    row_has_content: bool,
    pending_cell_sep: bool,
    active_link: Option<(Option<usize>, String)>,
}

impl HtmlFormatter {
    fn new() -> Self {
        Self {
            out: String::new(),
            pending_breaks: 0,
            from_br: false,
            pending_space: false,
            in_pre: 0,
            list_stack: Vec::new(),
            li_marker_start: None,
            in_cell: false,
            row_cells: 0,
            cell_has_content: false,
            row_has_content: false,
            pending_cell_sep: false,
            active_link: None,
        }
    }

    fn in_li(&self) -> bool {
        self.list_stack.last().is_some_and(|l| l.li_open)
    }

    fn request_break(&mut self, level: u8) {
        if self.out.is_empty() {
            return;
        }
        self.pending_space = false;
        if level > self.pending_breaks {
            self.pending_breaks = level;
            self.from_br = false;
        }
    }

    fn request_br(&mut self) {
        if self.out.is_empty() {
            return;
        }
        self.pending_space = false;
        if self.pending_breaks == 0 {
            self.pending_breaks = 1;
            self.from_br = true;
        } else if self.pending_breaks == 1 && self.from_br {
            self.pending_breaks = 2;
        } else if self.pending_breaks >= 1 && !self.from_br {
            self.from_br = true;
        }
    }

    fn flush_before_content(&mut self, indent_continuation: bool) {
        if self.in_cell && self.pending_cell_sep {
            if self.row_has_content {
                self.out.push_str(" | ");
            }
            self.pending_cell_sep = false;
            self.pending_space = false;
        }
        if self.pending_breaks > 0 && !self.out.is_empty() {
            for _ in 0..self.pending_breaks {
                self.out.push('\n');
            }
            if indent_continuation && self.in_li() && self.li_marker_start.is_none() {
                for _ in 0..self.list_stack.len() {
                    self.out.push_str("  ");
                }
            }
            self.pending_breaks = 0;
            self.from_br = false;
            self.pending_space = false;
        } else if self.pending_space {
            if !self.out.is_empty() && !self.out.ends_with(['\n', ' ']) {
                self.out.push(' ');
            }
            self.pending_space = false;
        }
        // Separators, indentation and other pending layout belong outside the link.
        if let Some((start, _)) = &mut self.active_link {
            start.get_or_insert(self.out.len());
        }
    }

    fn close_link(&mut self, anchors: &mut Vec<(usize, usize, String)>) {
        if let Some((Some(start), url)) = self.active_link.take()
            && start < self.out.len()
        {
            anchors.push((start, self.out.len(), url));
        }
    }

    fn close_li(&mut self) {
        if let Some(level) = self.list_stack.last_mut()
            && level.li_open
        {
            level.li_open = false;
            if let Some((start, saved_breaks)) = self.li_marker_start.take() {
                self.out.truncate(start);
                self.pending_breaks = saved_breaks.max(if self.out.is_empty() { 0 } else { 1 });
                self.from_br = false;
            } else {
                self.request_break(1);
            }
            self.pending_space = false;
        }
    }

    fn push_text(&mut self, raw: &str) {
        let decoded = decode_entities(raw);
        if self.in_pre > 0 {
            let normalized = decoded.replace("\r\n", "\n").replace('\r', "\n");
            let cleaned: String = normalized
                .chars()
                .filter(|&c| !matches!(c, '\u{00AD}' | '\u{200B}' | '\u{FEFF}'))
                .collect();
            if cleaned.is_empty() {
                return;
            }
            self.li_marker_start = None;
            self.flush_before_content(false);
            self.out.push_str(&cleaned);
            if self.in_cell {
                self.cell_has_content = true;
                self.row_has_content = true;
            }
            return;
        }
        for ch in decoded.chars() {
            if matches!(ch, '\u{00AD}' | '\u{200B}' | '\u{FEFF}') {
                continue;
            }
            if ch.is_whitespace() || ch == '\u{00A0}' {
                if self.li_marker_start.is_none()
                    && !self.out.is_empty()
                    && self.pending_breaks == 0
                {
                    self.pending_space = true;
                }
                continue;
            }
            self.li_marker_start = None;
            self.flush_before_content(true);
            self.out.push(ch);
            if self.in_cell {
                self.cell_has_content = true;
                self.row_has_content = true;
            }
        }
    }

    fn push_inline_label(&mut self, label: &str) {
        self.li_marker_start = None;
        self.flush_before_content(true);
        self.out.push_str(label);
        if self.in_cell {
            self.cell_has_content = true;
            self.row_has_content = true;
        }
    }

    fn handle_tag(&mut self, closing: bool, self_closing: bool, tag: &str, attrs: &str) {
        match tag {
            "ul" | "ol" => {
                if closing {
                    self.close_li();
                    if self.list_stack.pop().is_some() {
                        self.request_break(1);
                    }
                } else if !self_closing {
                    let nested = !self.list_stack.is_empty();
                    if nested {
                        self.li_marker_start = None;
                        self.request_break(1);
                    } else {
                        self.request_break(2);
                    }
                    let kind = if tag == "ol" {
                        let start = parse_attr(attrs, "start")
                            .and_then(|v| decode_entities(v).trim().parse::<u64>().ok())
                            .unwrap_or(1);
                        ListKind::Ordered(start)
                    } else {
                        ListKind::Unordered
                    };
                    self.list_stack.push(ListLevel {
                        kind,
                        li_open: false,
                    });
                }
            }
            "li" => {
                if closing {
                    self.close_li();
                } else {
                    if self.list_stack.is_empty() {
                        self.request_break(2);
                        self.list_stack.push(ListLevel {
                            kind: ListKind::Unordered,
                            li_open: false,
                        });
                    } else {
                        self.close_li();
                        let depth = self.list_stack.len();
                        let break_level = if depth == 1 && self.pending_breaks >= 2 {
                            2
                        } else {
                            1
                        };
                        self.request_break(break_level);
                    }
                    let saved_breaks = self.pending_breaks;
                    let marker_start = self.out.len();
                    self.flush_before_content(false);
                    let depth = self.list_stack.len();
                    for _ in 0..depth.saturating_sub(1) {
                        self.out.push_str("  ");
                    }
                    if let Some(level) = self.list_stack.last_mut() {
                        match &mut level.kind {
                            ListKind::Unordered => self.out.push_str("• "),
                            ListKind::Ordered(n) => {
                                self.out.push_str(&format!("{n}. "));
                                *n += 1;
                            }
                        }
                        level.li_open = true;
                    }
                    self.li_marker_start = Some((marker_start, saved_breaks));
                }
            }
            "tr" => {
                self.request_break(1);
                self.in_cell = false;
                self.row_cells = 0;
                self.cell_has_content = false;
                self.row_has_content = false;
                self.pending_cell_sep = false;
            }
            "td" | "th" => {
                if closing {
                    self.in_cell = false;
                    self.cell_has_content = false;
                    self.pending_space = false;
                } else {
                    if self.row_cells > 0 {
                        self.pending_cell_sep = true;
                    }
                    self.row_cells += 1;
                    self.in_cell = true;
                    self.cell_has_content = false;
                    self.pending_space = false;
                }
            }
            "table" => {
                self.in_cell = false;
                self.row_cells = 0;
                self.cell_has_content = false;
                self.row_has_content = false;
                self.pending_cell_sep = false;
                self.request_break(if closing { 1 } else { 2 });
            }
            "pre" => {
                if closing {
                    self.in_pre = self.in_pre.saturating_sub(1);
                    self.request_break(1);
                } else if !self_closing {
                    self.request_break(2);
                    self.in_pre += 1;
                }
            }
            "br" if !closing => {
                if self.li_marker_start.is_some() {
                    return;
                }
                if self.in_cell {
                    if self.cell_has_content {
                        self.pending_space = true;
                    }
                    return;
                }
                if self.in_li() {
                    self.request_break(1);
                } else {
                    self.request_br();
                }
            }
            "hr" if !closing => {
                self.li_marker_start = None;
                self.request_break(2);
                self.flush_before_content(false);
                self.out.push_str("───");
                self.request_break(2);
            }
            "img" if !closing => {
                let alt = parse_attr(attrs, "alt")
                    .map(|raw| {
                        decode_entities(raw)
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .filter(|s| !s.is_empty());
                match alt {
                    Some(alt) if alt.chars().count() <= 80 => {
                        self.push_inline_label(&format!("[Ảnh: {alt}]"));
                    }
                    _ => self.push_inline_label("[Ảnh]"),
                }
            }
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" => {
                if self.li_marker_start.is_some() {
                    return;
                }
                if self.in_cell {
                    if self.cell_has_content {
                        self.pending_space = true;
                    }
                    return;
                }
                if self.in_li() {
                    self.request_break(1);
                } else {
                    self.request_break(2);
                }
            }
            "div" | "section" | "article" | "header" | "footer" | "main" | "nav" | "aside"
            | "address" | "center" | "figure" | "figcaption" | "details" | "summary" | "dl"
            | "dt" | "dd" | "caption" => {
                if self.li_marker_start.is_some() {
                    return;
                }
                if self.in_cell {
                    if self.cell_has_content {
                        self.pending_space = true;
                    }
                    return;
                }
                self.request_break(1);
            }
            _ => {}
        }
    }

    fn finish(mut self, mut anchors: Vec<(usize, usize, String)>) -> Article {
        self.close_li();
        // Trimming trailing whitespace must also shift the byte ranges on later lines.
        let mut text = String::new();
        let mut raw = 0;
        let mut ends = anchors.iter_mut().flat_map(|(a, b, _)| [a, b]).peekable();
        for line in self.out.split_inclusive('\n') {
            let trimmed = line.trim_end();
            while let Some(pos) = ends.next_if(|pos| **pos < raw + line.len()) {
                *pos = text.len() + pos.saturating_sub(raw).min(trimmed.len());
            }
            raw += line.len();
            text.push_str(trimmed);
            if line.ends_with('\n') && !text.is_empty() {
                text.push('\n');
            }
        }
        text.truncate(text.trim_end().len());
        for pos in ends {
            *pos = text.len();
        }
        anchors.retain_mut(|(a, b, _)| {
            *b = (*b).min(text.len());
            *a < *b
        });
        Article::Courses { text, anchors }
    }
}

pub(crate) fn html_text(html: &str) -> String {
    html_article(html, "").into_fields().0
}

pub(crate) fn html_article(html: &str, base: &str) -> Article {
    let mut anchors = Vec::new();
    let mut fmt = HtmlFormatter::new();
    let mut rest = html;
    let mut skip_tag: Option<String> = None;

    while let Some(lt) = rest.find('<') {
        if skip_tag.is_none() && lt > 0 {
            fmt.push_text(&rest[..lt]);
        }
        let after_lt = &rest[lt + 1..];
        // An unclosed comment, CDATA or declaration falls through and keeps its "<" as text.
        if let Some(after_comment) = after_lt.strip_prefix("!--")
            && let Some(end) = after_comment.find("-->")
        {
            rest = &after_comment[end + 3..];
            continue;
        }
        if let Some(after_cdata) = after_lt.strip_prefix("![CDATA[")
            && let Some(end) = after_cdata.find("]]>")
        {
            if skip_tag.is_none() {
                fmt.push_text(&after_cdata[..end]);
            }
            rest = &after_cdata[end + 3..];
            continue;
        }
        if after_lt.starts_with('?')
            && let Some(end) = after_lt.find("?>")
        {
            rest = &after_lt[end + 2..];
            continue;
        }
        if after_lt.starts_with('!')
            && !after_lt.starts_with("!--")
            && !after_lt.starts_with("![CDATA[")
            && let Some(end) = find_tag_end(after_lt)
        {
            rest = &after_lt[end + 1..];
            continue;
        }
        let starts_tag = match after_lt.as_bytes() {
            [b'/', b, ..] => b.is_ascii_alphabetic(),
            [b, ..] => b.is_ascii_alphabetic(),
            _ => false,
        };
        if starts_tag
            && let Some(end) = find_tag_end(after_lt)
            && let Some((closing, self_closing, name, attrs)) = parse_tag(&after_lt[..end])
        {
            if let Some(ref skipping) = skip_tag {
                if closing && &name == skipping {
                    skip_tag = None;
                }
            } else if !closing && !self_closing && is_skip_tag(&name) {
                skip_tag = Some(name);
            } else {
                if name == "a" && !base.is_empty() {
                    fmt.close_link(&mut anchors);
                    if !closing
                        && !self_closing
                        && let Some(raw) = parse_attr(attrs, "href")
                        && let Some(url) = course_url(base, raw)
                    {
                        fmt.active_link = Some((None, url));
                    }
                }
                fmt.handle_tag(closing, self_closing, &name, attrs);
            }
            rest = &after_lt[end + 1..];
            continue;
        }
        if skip_tag.is_none() {
            fmt.push_text("<");
        }
        rest = after_lt;
    }
    if skip_tag.is_none() && !rest.is_empty() {
        fmt.push_text(rest);
    }
    fmt.close_link(&mut anchors);
    fmt.finish(anchors)
}

fn course_url(base: &str, raw: &str) -> Option<String> {
    let decoded = decode_entities(raw);
    let href = decoded.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let url = reqwest::Url::parse(base).ok()?.join(href).ok()?;
    agenda::browser_url(url.as_str())
}

// Assignment pages use the course module ID, not the assignment ID.
pub(crate) fn assign_page(site: Site, a: &Value) -> (String, Article) {
    let link = a["cmid"]
        .as_u64()
        .map(|cmid| format!("{}/mod/assign/view.php?id={cmid}", site.url))
        .unwrap_or_default();
    let mut parts: Vec<Article> = ["intro", "activity"]
        .iter()
        .filter_map(|key| a[key].as_str())
        .map(|h| html_article(h, if link.is_empty() { site.url } else { &link }))
        .filter(|text| !text.is_empty())
        .collect();
    parts.dedup();
    (
        link,
        parts
            .into_iter()
            .reduce(|a, b| a.join("\n\n", b))
            .unwrap_or_else(|| "".into()),
    )
}

fn plan(
    previous: Option<(i64, i64)>,
    due: i64,
    now: i64,
    prefs: &Preferences,
) -> Option<&'static str> {
    if due <= now {
        return None;
    }
    // Older versions used 25 as the sentinel above their single 24-hour threshold.
    let previous = previous.map(|(at, sent)| (at, if sent == 25 { NONE } else { sent }));
    match previous {
        None => Some("Bài tập mới"),
        Some((old, _)) if old != due => Some("Hạn nộp đã thay đổi"),
        Some((_, sent)) if window(due - now, &prefs.task_hours) < sent => Some("Sắp đến hạn"),
        _ => None,
    }
}

// Assignments without a deadline to track are announced once; returns the new seen list.
fn undated(
    site: Site,
    list: &Value,
    seen: Option<&BTreeSet<u64>>,
    batch: &mut Vec<Notice>,
) -> BTreeSet<u64> {
    let mut ids = seen.cloned().unwrap_or_default();
    for course in list["courses"].as_array().into_iter().flatten() {
        let name = course["fullname"].as_str().unwrap_or_default();
        for a in course["assignments"].as_array().into_iter().flatten() {
            let Some(id) = a["id"].as_u64() else { continue };
            if a["duedate"] != 0 && a["nosubmissions"] != 1 {
                continue;
            }
            let past = a["duedate"]
                .as_i64()
                .is_some_and(|due| due != 0 && due <= chrono::Utc::now().timestamp());
            if ids.insert(id) && seen.is_some() && !past {
                let (link, intro) = assign_page(site, a);
                batch.push((
                    chrono::Utc::now().timestamp(),
                    "Bài tập mới".into(),
                    format!("{}\n{name}", a["name"].as_str().unwrap_or_default()),
                    link,
                    intro,
                ));
            }
        }
    }
    ids
}

// One popup per run, however many items it found.
// Notices keep " · " between the parts of their second line, which other code reads back. Shown
// to the student, those parts are separated by commas instead.
pub(crate) fn tidy(text: &str) -> String {
    text.replace(" · ", ", ")
}

fn summary(batch: &[Notice]) -> Option<(String, String)> {
    const LINES: usize = 4;
    match batch {
        [] => None,
        [(_, kind, body, ..)] => Some((kind.clone(), tidy(body))),
        _ => {
            let mut lines: Vec<String> = batch
                .iter()
                .take(LINES)
                .map(|(_, kind, body, ..)| {
                    format!("{kind}: {}", tidy(body.lines().next().unwrap_or("")))
                })
                .collect();
            if batch.len() > LINES {
                lines.push(format!("và {} thông báo khác", batch.len() - LINES));
            }
            Some((format!("{} thông báo mới", batch.len()), lines.join("\n")))
        }
    }
}

// Anchor notification history to the profile, never to the updated executable.
static INSTALLED: std::sync::OnceLock<i64> = std::sync::OnceLock::new();

#[cfg(lumus_mobile)]
pub(crate) fn set_installed(at: i64) {
    let _ = INSTALLED.set(at);
}

fn installed() -> i64 {
    *INSTALLED.get_or_init(|| {
        let dir = data_dir();
        let path = dir.join("notification-start");
        if let Ok(text) = fs::read_to_string(&path)
            && let Ok(at) = text.trim().parse::<i64>()
            && at > 0
        {
            return at;
        }
        // Existing profiles predate this marker. Use their birth time where available.
        let now = Local::now().timestamp();
        // Inno keeps the same installation directory across in-place upgrades.
        #[cfg(windows)]
        let installed_dir = std::env::var_os("LOCALAPPDATA")
            .map(|root| std::path::PathBuf::from(root).join(r"Programs\Lumus"))
            .filter(|path| path.join("Lumus.exe").is_file());
        #[cfg(not(windows))]
        let installed_dir: Option<std::path::PathBuf> = None;
        let at = [dir.clone(), crate::platform::config_dir()]
            .into_iter()
            .chain(installed_dir)
            .filter_map(|d| fs::metadata(d).ok()?.created().ok())
            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).timestamp())
            .filter(|&at| at > 0 && at <= now)
            .min()
            .unwrap_or(now);
        if fs::create_dir_all(&dir).is_ok() {
            let _ = save(&path, at.to_string().as_bytes());
        }
        at
    })
}

fn retain_since(list: &mut Vec<Notice>, start: i64) {
    let day =
        chrono::DateTime::from_timestamp(start, 0).map(|t| t.with_timezone(&Local).date_naive());
    list.retain(|n| n.0 >= start && (n.1 != "Tin trường" || notice_day(n) >= day));
}

// Keep the original timestamp for notice IDs, read state and pins.
pub(crate) fn notice_day(n: &Notice) -> Option<chrono::NaiveDate> {
    if n.1 == "Tin trường"
        && let Some((_, date)) = n.2.rsplit_once(" · ")
        && let Ok(day) = chrono::NaiveDate::parse_from_str(date, "%d/%m/%Y")
    {
        return Some(day);
    }
    chrono::DateTime::from_timestamp(n.0, 0).map(|t| t.with_timezone(&Local).date_naive())
}

pub(crate) fn newest_first(list: &mut [Notice]) {
    list.sort_by_cached_key(|n| std::cmp::Reverse((notice_day(n), n.0)));
}

pub fn pinned() -> Vec<Notice> {
    let mut list = read_notices(&data_dir().join("pinned.json"));
    newest_first(&mut list);
    list
}
pub(crate) fn save_pinned(list: &[Notice]) -> Result<()> {
    let path = data_dir().join("pinned.json");
    crate::read_optional::<Vec<Notice>>(path.clone())
        .map_err(|_| "Không đọc được thông báo đã ghim.")?;
    write_notices(&path, list)
}
fn write_notices(path: &std::path::Path, list: &[Notice]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|_| STATE_ERROR)?;
    }
    save(path, &serde_json::to_vec(list).map_err(|_| STATE_ERROR)?)
}

// An unreadable log only empties the list; it must not stop reminders.
fn read_notices(path: &std::path::Path) -> Vec<Notice> {
    try_read_notices(path).unwrap_or_default()
}

pub fn recent() -> Vec<Notice> {
    try_recent().unwrap_or_default()
}

pub(crate) fn try_recent() -> Result<Vec<Notice>> {
    let mut list = try_read_notices(&data_dir().join("notices.json"))?;
    retain_since(&mut list, installed());
    newest_first(&mut list);
    Ok(list)
}

pub(crate) fn try_read_notices(path: &std::path::Path) -> Result<Vec<Notice>> {
    match fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|_| STATE_ERROR),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(_) => Err(STATE_ERROR),
    }
}

// Drop one notice from the recent list. Hold the reminder lock so a running check
// cannot write the old list back over this change.
pub(crate) fn forget(notices: &[Notice]) -> Result<()> {
    let _lock = lock()?;
    let path = data_dir().join("notices.json");
    let mut all = try_read_notices(&path)?;
    if all.iter().any(|n| notices.contains(n)) {
        all.retain(|n| !notices.contains(n));
        write_notices(&path, &all)?;
    }
    Ok(())
}

// Put back what was just forgotten.
pub(crate) fn restore(notices: &[Notice]) -> Result<()> {
    let _lock = lock()?;
    record(&data_dir().join("notices.json"), notices.iter().cloned())
}

fn record(path: &std::path::Path, batch: impl IntoIterator<Item = Notice>) -> Result<()> {
    let mut incoming = batch.into_iter().peekable();
    if incoming.peek().is_none() {
        return Ok(());
    }
    let mut all = try_read_notices(path)?;
    for notice in incoming {
        if notice.1 == FORUM_EDIT {
            all.retain(|old| old.3 != notice.3);
        }
        if !all.contains(&notice) {
            all.push(notice);
        }
    }
    // Backfilled posts must not push more recent activity from another site out of the inbox.
    newest_first(&mut all);
    all.truncate(KEPT);
    save(path, &serde_json::to_vec(&all).map_err(|_| STATE_ERROR)?)
}

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn save(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    write(path, bytes, true)
}
/// Without waiting for the disk, for choices made in the window: waiting would hold up the frame,
/// and a power cut loses only the last choice.
#[cfg(not(lumus_mobile))]
pub(crate) fn save_quick(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    write(path, bytes, false)
}
fn write(path: &std::path::Path, bytes: &[u8], settled: bool) -> Result<()> {
    // The desktop and reminder service can refresh the exam cache concurrently.
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp = path.with_extension(format!("{}.{seq}.tmp", std::process::id()));
    let mut file = File::create(&temp).map_err(|_| STATE_ERROR)?;
    let write = file
        .write_all(bytes)
        .and_then(|_| file.flush())
        .and_then(|_| if settled { file.sync_all() } else { Ok(()) });
    drop(file);
    if write.and_then(|_| fs::rename(&temp, path)).is_err() {
        let _ = fs::remove_file(&temp);
        return Err(STATE_ERROR);
    }
    Ok(())
}

fn lock_file(dir: &std::path::Path) -> Result<File> {
    fs::create_dir_all(dir).map_err(|_| STATE_ERROR)?;
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("reminders.lock"))
        .map_err(|_| STATE_ERROR)
}
/// Waits for the service to finish, as long as `wanted`. None when it took too long or nobody
/// wants the lock any more: that is no fault of the disk.
pub(crate) fn wait_lock(
    longest: std::time::Duration,
    wanted: impl Fn() -> bool,
) -> Result<Option<File>> {
    let lock = lock_file(&data_dir())?;
    let end = std::time::Instant::now() + longest;
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(Some(lock)),
            Err(std::fs::TryLockError::Error(_)) => return Err(STATE_ERROR),
            Err(std::fs::TryLockError::WouldBlock) => {}
        }
        if !wanted() || std::time::Instant::now() > end {
            return Ok(None);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

pub(crate) fn lock() -> Result<File> {
    lock_in(&data_dir())
}

pub(crate) fn lock_in(dir: &std::path::Path) -> Result<File> {
    let lock = lock_file(dir)?;
    lock.try_lock()
        .map_err(|_| "Lumus đang kiểm tra nhắc hạn ở nền. Đợi một chút rồi thử lại.")?;
    Ok(lock)
}
pub fn run() -> Result<()> {
    run_with(None)
}

#[cfg(lumus_mobile)]
pub fn run_alarm(wanted: impl Fn() -> bool) -> Result<bool> {
    let Some(lock) = wait_lock(std::time::Duration::from_secs(120), &wanted)? else {
        return Ok(false);
    };
    if wanted() {
        run_with(Some(lock))?;
    }
    Ok(true)
}

#[cfg(lumus_mobile)]
pub(crate) static AGENDA_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(lumus_mobile)]
pub(crate) fn drop_submitted_notices(
    notices: &mut Vec<Notice>,
    submitted_pages: &BTreeSet<String>,
) {
    if submitted_pages.is_empty() {
        return;
    }
    notices.retain(|n| {
        !(!n.3.is_empty()
            && submitted_pages.contains(&n.3)
            && n.1 != FORUM_NEW
            && n.1 != FORUM_EDIT)
    });
}

#[cfg(lumus_mobile)]
pub(crate) fn merge_agenda(
    dir: &std::path::Path,
    fresh: Vec<(Site, agenda::Loaded)>,
    started_status: u64,
    ep: u64,
) {
    let _guard = AGENDA_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if crate::account::epoch() != ep {
        return;
    }
    let path = dir.join("agenda.json");
    let old = fs::read(&path)
        .ok()
        .and_then(|bytes| agenda::unpack(&bytes))
        .map(|(_, items)| items)
        .unwrap_or_default();
    let known: BTreeMap<(Site, u64, chrono::NaiveDateTime), Status> = old
        .iter()
        .filter(|i| matches!(i.status, Status::Open | Status::Draft | Status::Submitted))
        .map(|i| ((i.site, i.id, i.due), i.status))
        .collect();
    let refreshed: BTreeSet<Site> = fresh.iter().map(|(s, _)| *s).collect();
    let mut items: Vec<agenda::Item> = old
        .into_iter()
        .filter(|i| !refreshed.contains(&i.site))
        .collect();
    for (_, loaded) in fresh {
        for mut item in loaded.items {
            if let Some(status) =
                crate::api::committed_status_since(item.site, item.id, started_status, ep)
            {
                item.status = status;
            } else if item.status == Status::Pending
                && let Some(&status) = known.get(&(item.site, item.id, item.due))
            {
                item.status = status;
            }
            items.push(item);
        }
    }
    items.sort_by_key(agenda::Item::cursor);
    let _ = save(&path, &agenda::pack(Local::now().naive_local(), &items));
}

fn run_with(alarm_lock: Option<File>) -> Result<()> {
    let alarm = alarm_lock.is_some();
    let studies = crate::Studies::saved();
    let ready = studies
        .faculty
        .is_some_and(|f| f.key != crate::FACULTIES[0].key || studies.program.is_some());
    #[cfg(not(lumus_mobile))]
    if ready {
        crate::ui::gcal::classroom::background();
    }
    let dir = data_dir();
    let lock = match alarm_lock {
        Some(lock) => lock,
        None => lock()?,
    };
    let original_mask = lock.metadata().map_err(|_| STATE_ERROR)?.len();
    let mut mask = original_mask;
    let mut pending = Pending::default();
    let mut result = Ok(());
    let prefs = Preferences::load()?;
    let active = crate::synced_sites(&studies, &crate::saved_off());
    let quiet = prefs.quiet(Local::now().hour());
    // The timer fires every five minutes; Courses is asked once per chosen interval.
    let due = !alarm
        && sync_due(
            last_check_seconds(),
            Local::now().timestamp(),
            sync_minutes(),
        );
    #[cfg(lumus_mobile)]
    let (started_status, account_ep) = (crate::api::status_seq(), crate::account::epoch());
    let current = || {
        #[cfg(lumus_mobile)]
        return crate::account::epoch() == account_ep;
        #[cfg(not(lumus_mobile))]
        true
    };
    if due {
        crate::academic::refresh();
    }
    let sites = if due || alarm { active.as_slice() } else { &[] };
    let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let results = crate::across_sites(sites, |site| {
        let Some(token) = login::saved(site)? else {
            return Ok(None);
        };
        if alarm {
            let mut lookup = |item: &agenda::Item| {
                // Round down so the shared client pool keeps at most eight timeouts.
                let seconds = until
                    .saturating_duration_since(std::time::Instant::now())
                    .as_secs();
                if seconds == 0 || !current() {
                    return Err(crate::OFFLINE);
                }
                let http = crate::client_with_timeout(std::time::Duration::from_secs(seconds))?;
                agenda::lookup(item.id, item.team, |method, id| {
                    request(site, &http, &token, method, id)
                })
            };
            saved_reminders(
                &dir,
                site,
                &token,
                &agenda::completed()?,
                &prefs,
                quiet,
                Some(&mut lookup),
            )
            .map(Some)
        } else {
            sync(&dir, site, &token, &prefs, quiet, current).map(Some)
        }
    });
    if !current() {
        return Ok(());
    }
    for (site, sync_result) in sites.iter().zip(results) {
        let index = SITES.iter().position(|s| s == site).unwrap();
        if alarm {
            match sync_result {
                Ok(Some(data)) => pending.merge(index, data),
                Ok(None) => {}
                Err(e) => result = Err(e),
            }
            continue;
        }
        if let Err(e) = pending.collect(index, sync_result, &mut mask, |title, body, id| {
            if prefs.has(Enabled) && !quiet {
                notify(title, body, id)
            } else {
                Ok(())
            }
        }) {
            crate::shared::errlog::write(format_args!("{}: {e}", site.name));
            result = Err(e);
            if let Ok(Some(token)) = login::saved(*site) {
                let completed = agenda::completed().unwrap_or_default();
                match saved_reminders(&dir, *site, &token, &completed, &prefs, quiet, None) {
                    Ok(saved) => pending.merge(index, saved),
                    Err(e) => crate::shared::errlog::write(format_args!("{}: {e}", site.name)),
                }
            }
        }
    }
    if !prefs.has(Enabled) || quiet {
        mask = original_mask;
    }
    if ready
        && !alarm
        && let Err(e) = crate::ui::news::alerts(&studies, &active, &prefs, quiet, &mut pending)
    {
        crate::shared::errlog::write(format_args!("Tin trường: {e}"));
    }
    if !current() {
        return Ok(());
    }
    #[cfg(lumus_mobile)]
    if ready
        && !alarm
        && let Err(e) = crate::ui::adjust::mobile::background(
            pending.silent.iter().chain(&pending.notices).cloned(),
        )
    {
        crate::shared::errlog::write(format_args!("Lịch học: {e}"));
    }
    if ready
        && current()
        && let Err(e) =
            crate::ui::exams::alerts(&studies, &active, &prefs, quiet, !alarm, &mut pending)
    {
        crate::shared::errlog::write(format_args!("Lịch thi: {e}"));
    }
    if lock.set_len(mask).is_err() {
        result = Err(STATE_ERROR);
    }
    // Before the popup, whose failure ends the run; a calendar error never stops reminders.
    // Android runs calendar sync in ReminderWorker after acquiring a Google grant.
    #[cfg(not(lumus_mobile))]
    if let Err(e) = crate::ui::gcal::background(std::mem::take(&mut pending.courses)) {
        // A broken cache is rewritten by the window; failing here would ask Courses every pass.
        crate::shared::errlog::write(e);
    }
    #[cfg(lumus_mobile)]
    {
        if crate::account::epoch() != account_ep {
            return Ok(());
        }
        let mut submitted_pages: BTreeSet<String> = pending
            .courses
            .iter()
            .flat_map(|(_, loaded)| loaded.items.iter())
            .filter(|i| {
                !i.page.is_empty()
                    && crate::api::committed_status_since(i.site, i.id, started_status, account_ep)
                        == Some(Status::Submitted)
            })
            .map(|i| i.page.clone())
            .collect();
        // An in-app submission may have finished during the alarm's status check.
        if alarm
            && crate::api::status_seq() != started_status
            && let Ok(raw) = fs::read(dir.join(SAVED_ITEMS))
            && let Some((_, rows)) = agenda::unpack(&raw)
        {
            submitted_pages.extend(
                rows.into_iter()
                    .filter(|i| i.status == Status::Submitted)
                    .map(|i| i.page),
            );
        }
        drop_submitted_notices(&mut pending.notices, &submitted_pages);
        drop_submitted_notices(&mut pending.silent, &submitted_pages);
        if !pending.courses.is_empty() {
            merge_agenda(
                &dir,
                std::mem::take(&mut pending.courses),
                started_status,
                account_ep,
            );
        }
    }
    // Collect last, after the network work. Keep the same account through delivery
    // and history commit even if the user disconnects in another process.
    let classroom_guard = if ready {
        crate::classroom::guard()
            .inspect_err(|e| crate::shared::errlog::write(format_args!("Classroom: {e}")))
            .ok()
    } else {
        None
    };
    if classroom_guard.is_some() {
        match classroom_pass(&prefs, quiet) {
            Ok(batch) => {
                pending.notices.extend(batch.notices);
                pending.silent.extend(batch.silent);
                pending
                    .details
                    .assignments
                    .extend(batch.details.assignments);
                pending.files.extend(batch.files);
            }
            Err(e) => crate::shared::errlog::write(format_args!("Classroom: {e}")),
        }
    }
    // State is saved only after the popup, so a failed one is retried next run.
    retain_since(&mut pending.notices, installed());
    retain_since(&mut pending.silent, installed());
    newest_first(&mut pending.notices);
    #[cfg(lumus_mobile)]
    if crate::account::epoch() != account_ep {
        return Ok(());
    }
    let mut groups = grouping::Index::load(&dir)
        .inspect_err(|e| crate::shared::errlog::write(e))
        .ok();
    let mut popups = match &mut groups {
        Some(index) => index.prepare(&pending),
        None => pending.notices.clone(),
    };
    let offset = pending.notices.len();
    if let Err(e) = crate::ui::personal::alerts(&prefs, quiet, &mut pending) {
        crate::shared::errlog::write(e);
    }
    if let Err(e) = crate::ui::edits::alerts(&prefs, quiet, &mut pending) {
        crate::shared::errlog::write(e);
    }
    for n in &pending.notices[offset..] {
        if let Some(idx) = &mut groups {
            idx.personal_reminder(n);
        }
        popups.push(n.clone());
    }
    newest_first(&mut popups);
    #[cfg(lumus_mobile)]
    if crate::account::epoch() != account_ep {
        return Ok(());
    }
    if let Some((title, body)) = summary(&popups) {
        // A single item opens itself; a group opens the notification list.
        let id = match popups.as_slice() {
            [one] => crate::platform::notice_id(one),
            _ => String::new(),
        };
        // Moodle text may contain NUL, which cannot be passed as a process argument.
        let body = body.replace('\0', "�");
        #[cfg(not(lumus_mobile))]
        notify(&title, &body, &id)?;
        #[cfg(lumus_mobile)]
        crate::platform::notify_batch(
            &title,
            &body,
            &id,
            pending.notices.iter().any(classroom_notice),
        )?;
    }
    record(
        &dir.join("notices.json"),
        pending.silent.into_iter().chain(pending.notices),
    )?;
    if let Some(mut groups) = groups
        && !groups.groups.is_empty()
    {
        #[cfg(lumus_mobile)]
        let pins = crate::read_optional::<BTreeSet<String>>(dir.join("notice-pins.json"))
            .map(Option::unwrap_or_default);
        #[cfg(not(lumus_mobile))]
        let pins = try_read_notices(&dir.join("pinned.json"))
            .map(|list| list.iter().map(grouping::alias).collect::<BTreeSet<_>>());
        if let (Ok(mut keep), Ok(tasks), Ok(recent)) =
            (pins, crate::ui::personal::inferred_ids(), try_recent())
        {
            keep.extend(recent.iter().map(grouping::alias));
            groups.compact(&keep, &tasks);
        }
        groups.save(&dir)?;
    }
    for (path, bytes) in pending.files {
        if let Err(e) = save(&path, &bytes) {
            result = Err(e);
        }
    }
    drop(classroom_guard);
    if due && result.is_ok() {
        // Only a clean run counts, so a stale time in the app points at trouble.
        let _ = save(
            &dir.join("last-check"),
            Local::now().timestamp().to_string().as_bytes(),
        );
    }
    drop(lock);
    #[cfg(not(lumus_mobile))]
    if due && ready {
        crate::ui::school::background(&studies);
    }
    result
}

fn last_check_seconds() -> Option<i64> {
    fs::read_to_string(data_dir().join("last-check"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

// When the background reminder check last finished cleanly.
pub fn last_check() -> Option<chrono::NaiveDateTime> {
    Some(
        chrono::DateTime::from_timestamp(last_check_seconds()?, 0)?
            .with_timezone(&Local)
            .naive_local(),
    )
}

// Minutes between Courses refreshes, for the window and the background check alike.
pub const SYNC_CHOICES: [u32; 5] = [5, 10, 15, 30, 60];
pub fn sync_minutes() -> u32 {
    fs::read_to_string(crate::platform::config_dir().join("sync-minutes"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .filter(|m| SYNC_CHOICES.contains(m))
        .unwrap_or(SYNC_CHOICES[0])
}

// The 90 seconds absorb the timer's drift and the length of the previous run.
fn sync_due(last: Option<i64>, now: i64, minutes: u32) -> bool {
    last.is_none_or(|t| t > now || now - t + 90 >= i64::from(minutes) * 60)
}

#[test]
fn courses_are_asked_once_per_chosen_interval() {
    assert!(sync_due(None, 1000, 60));
    assert!(sync_due(Some(1000 - 295), 1000, 5));
    assert!(!sync_due(Some(1000 - 295), 1000, 10));
    assert!(sync_due(Some(1000 - 595), 1000, 10));
    assert!(!sync_due(Some(1000 - 1800), 1000, 60));
    assert!(sync_due(Some(2000), 1000, 60));
}

impl Pending {
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.notices.len()
    }
    #[cfg(test)]
    pub(crate) fn counts(&self) -> (usize, usize) {
        (self.notices.len(), self.silent.len())
    }
    // What would pop up, and what would only be recorded.
    #[cfg(test)]
    pub(crate) fn queued(&self) -> (&[Notice], &[Notice]) {
        (&self.notices, &self.silent)
    }
    pub(crate) fn queue(&mut self, notice: Notice, silent: bool) {
        if silent {
            self.silent.push(notice)
        } else {
            self.notices.push(notice)
        }
    }
    pub(crate) fn store(
        &mut self,
        path: std::path::PathBuf,
        data: &impl serde::Serialize,
    ) -> Result<()> {
        self.files
            .push((path, serde_json::to_vec(data).map_err(|_| STATE_ERROR)?));
        Ok(())
    }

    fn merge(&mut self, index: usize, data: Pending) {
        for (silent, list) in [(false, data.notices), (true, data.silent)] {
            for (at, kind, body, link, content) in list {
                let body = format!("{} · {body}", SITES[index].name);
                self.queue((at, kind, body, link, content), silent);
            }
        }
        self.details
            .forum_revisions
            .extend(data.details.forum_revisions);
        self.details.assignments.extend(data.details.assignments);
        self.files.extend(data.files);
        self.courses.extend(data.courses);
    }

    fn collect(
        &mut self,
        index: usize,
        result: Result<Option<Pending>>,
        mask: &mut u64,
        send: impl FnOnce(&str, &str, &str) -> Result<()>,
    ) -> Result<()> {
        // Lock length 1 retains the original FIT sign-in warning.
        let bit = 1 << index;
        match result {
            Ok(Some(data)) => {
                self.merge(index, data);
                *mask &= !bit;
            }
            Ok(None) => *mask &= !bit,
            Err(INVALID_TOKEN) if *mask & bit == 0 => {
                send(
                    "Cần đăng nhập lại",
                    &format!(
                        "Mở Lumus để đăng nhập lại {} và tiếp tục nhận nhắc hạn.",
                        SITES[index].name
                    ),
                    "",
                )?;
                *mask |= bit;
                return Err(INVALID_TOKEN);
            }
            Err(e) => return Err(e),
        }
        Ok(())
    }
}

pub(crate) const FORUM_NEW: &str = "Bài mới trên diễn đàn";
pub(crate) const FORUM_EDIT: &str = "Bài diễn đàn đã chỉnh sửa";
pub(crate) const MATERIALS_NEW: &str = "Tài liệu mới";

// Legacy histories can have a zero cutoff. Clamp them to the installation below.
// Older installations stored only the IDs. Establish their baseline without replaying them.
type ForumHistory = BTreeMap<u64, String>;
fn forum_history(bytes: &[u8]) -> Result<(i64, ForumHistory)> {
    if let Ok(history) = serde_json::from_slice(bytes) {
        return Ok(history);
    }
    let (since, ids): (i64, BTreeSet<u64>) =
        serde_json::from_slice(bytes).map_err(|_| STATE_ERROR)?;
    Ok((
        since,
        ids.into_iter().map(|id| (id, String::new())).collect(),
    ))
}

fn fresh<'a>(data: &'a Value, since: i64, seen: &mut ForumHistory) -> Vec<(&'a Value, bool)> {
    use sha2::{Digest, Sha256};
    data["discussions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let id = d["discussion"].as_u64()?;
            let created = d["created"].as_i64()?;
            // Reply counts and discussion timestamps also change on replies.
            let content = (
                &d["name"],
                &d["message"],
                &d["attachments"],
                &d["messageinlinefiles"],
            );
            let fingerprint = format!("{:x}", Sha256::digest(serde_json::to_vec(&content).ok()?));
            match seen.entry(id) {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(fingerprint);
                    (created > since).then_some((d, false))
                }
                std::collections::btree_map::Entry::Occupied(mut e) => {
                    if *e.get() == fingerprint {
                        return None;
                    }
                    (!e.insert(fingerprint).is_empty()).then_some((d, true))
                }
            }
        })
        .collect()
}

fn forums(
    site: Site,
    dir: &std::path::Path,
    account: u64,
    courses: &Value,
    forums: Result<Value>,
    fetch: impl Fn(&str, Option<u64>) -> Result<Value> + Sync,
    pending: &mut Pending,
) -> Result<State> {
    let batch = &mut pending.notices;
    let path = dir.join(filename(site, "forums", account));
    let (since, mut seen) = match fs::read(&path) {
        Ok(bytes) => forum_history(&bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (0, ForumHistory::new()),
        Err(_) => return Err(STATE_ERROR),
    };
    // fresh() uses a strict comparison. Keep posts created in the install second.
    let since = since.max(installed().saturating_sub(1));
    let forums = forums?;
    let active: Vec<&Value> = forums
        .as_array()
        .ok_or("Chưa đọc được dữ liệu diễn đàn từ Courses.")?
        .iter()
        .filter(|forum| forum["id"].as_u64().is_some() && forum["numdiscussions"] != 0)
        .collect();
    for chunk in active.chunks(4) {
        let fetched: Vec<_> = std::thread::scope(|scope| {
            let jobs: Vec<_> = chunk
                .iter()
                .map(|forum| {
                    let id = forum["id"].as_u64().unwrap();
                    let fetch = &fetch;
                    scope.spawn(move || (forum, fetch(DISCUSSIONS, Some(id))))
                })
                .collect();
            jobs.into_iter().map(|job| job.join().unwrap()).collect()
        });
        for (forum, result) in fetched {
            let data = match result {
                Ok(data) => data,
                Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
                // One closed forum must not hide the others.
                Err(e) => {
                    crate::shared::errlog::write(e);
                    continue;
                }
            };
            let course = courses["courses"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["id"] == forum["course"])
                .and_then(|c| c["fullname"].as_str())
                .or(forum["name"].as_str())
                .unwrap_or_default();
            for (post, edited) in fresh(&data, since, &mut seen) {
                let topic = post["discussion"].as_u64().unwrap();
                let title = post["name"].as_str().unwrap_or_default();
                let author = post["userfullname"].as_str().unwrap_or_default();
                let at = if edited {
                    chrono::Utc::now().timestamp()
                } else {
                    post["created"].as_i64().unwrap()
                };
                let page = format!("{}/mod/forum/discuss.php?d={topic}", site.url);
                if let Some(modified) = post["modified"].as_i64().filter(|m| *m > 0) {
                    pending
                        .details
                        .forum_revisions
                        .insert(page.clone(), modified);
                }
                let content = html_article(post["message"].as_str().unwrap_or_default(), &page);
                batch.push((
                    at,
                    if edited { FORUM_EDIT } else { FORUM_NEW }.into(),
                    format!("{title}\n{course} · {author}"),
                    page,
                    content,
                ));
            }
        }
    }
    batch.sort_by_key(|n| n.0);
    if batch.len() > KEPT {
        batch.drain(..batch.len() - KEPT);
    }
    let bytes = serde_json::to_vec(&(since, seen)).map_err(|_| STATE_ERROR)?;
    Ok((path, bytes))
}

// Asks Courses whether an item was handed in.
type Lookup<'a> = dyn FnMut(&agenda::Item) -> Result<Status> + 'a;

enum Source<'a> {
    Live(&'a mut Lookup<'a>),
    Saved(Option<&'a mut Lookup<'a>>),
}

// The one deadline step: what to send now for these items, and what to remember.
fn remind(
    items: &mut [agenda::Item],
    history: &mut History,
    completed: &agenda::Completed,
    prefs: &Preferences,
    quiet: bool,
    mut source: Source,
    pending: &mut Pending,
) -> Result<()> {
    for item in items {
        if completed.contains(&item.completion_key()) {
            continue;
        }
        let due = item.due.and_utc().timestamp();
        let now = Local::now().naive_local().and_utc().timestamp();
        let old = history.get(&item.id).copied();
        let Some(kind) = plan(old, due, now, prefs) else {
            continue;
        };
        let status = match &mut source {
            Source::Live(lookup) if item.status == Status::Pending => lookup(item)?,
            Source::Live(_) => item.status,
            Source::Saved(lookup) => {
                // Only a full sync can announce new or moved deadlines.
                if old.is_none_or(|(d, _)| d != due)
                    || item.status == Status::Submitted
                    || prefs.holds(quiet, Local::now().naive_local(), item.due, 3600)
                {
                    continue;
                }
                let saved = if item.status == Status::Pending {
                    Status::Unknown
                } else {
                    item.status
                };
                lookup
                    .as_mut()
                    .and_then(|check| check(item).ok())
                    .unwrap_or(saved)
            }
        };
        item.status = status;
        let left = (item.due - Local::now().naive_local()).num_seconds();
        if left <= 0 {
            continue;
        }
        let mut mark = window(left, &prefs.task_hours);
        let event = match old {
            None => NewTask,
            Some((d, _)) if d != due => ChangedTask,
            _ => DueTask,
        };
        let held = prefs.holds(quiet, Local::now().naive_local(), item.due, 3600);
        // Not recorded, so the first pass after quiet hours sends it.
        if held && event == DueTask && status != Status::Submitted && prefs.allows(Deadline, event)
        {
            continue;
        }
        if status == Status::Submitted {
            mark = 0;
        } else if prefs.allows(Deadline, event) {
            let note = if status == Status::Unknown {
                " · Cần kiểm tra trạng thái"
            } else {
                ""
            };
            let mut due = item.due.format("%H:%M ngày %d/%m").to_string();
            if let Some(night) = night_note(item.due) {
                due = format!("{due} ({night})");
            }
            let body = format!("{}\n{} · {due}{note}", item.title, item.course);
            pending.details.assignments.insert(
                item.page.clone(),
                (item.completion_key(), item.due.and_utc().timestamp(), mark),
            );
            pending.queue(
                (
                    chrono::Utc::now().timestamp(),
                    kind.to_string(),
                    body,
                    item.page.clone(),
                    item.description.clone(),
                ),
                quiet && !(prefs.has(Urgent) && left <= 3600),
            );
            // A new or changed item's silent entry does not use up its due reminder.
            if held {
                mark = NONE;
            }
        } else if event != DueTask && prefs.has(DueTask) {
            mark = NONE;
        }
        history.insert(item.id, (due, mark));
    }
    Ok(())
}

const CLASSROOM_HISTORY: &str = "classroom-reminders.json";

fn classroom_notice(n: &Notice) -> bool {
    n.2.starts_with("Classroom · ") && n.3.starts_with("https://classroom.google.com/")
}

// Caller holds the Classroom lock. Never acquire the reminder lock in reverse order.
pub(crate) fn clear_classroom() -> Result<()> {
    let dir = data_dir();
    if let Err(e) = fs::remove_file(dir.join(CLASSROOM_HISTORY))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(STATE_ERROR);
    }
    // What was new and what was seen, for whichever account.
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if (name.starts_with("materials-classroom-")
            || name.starts_with("materials-seen-classroom-"))
            && fs::remove_file(entry.path()).is_err()
        {
            return Err(STATE_ERROR);
        }
    }
    for file in ["notices.json", "pinned.json"] {
        let path = dir.join(file);
        let mut rows = try_read_notices(&path)?;
        let len = rows.len();
        rows.retain(|n| !classroom_notice(n));
        if len != rows.len() {
            write_notices(&path, &rows)?;
        }
    }
    grouping::prune_owner("classroom")?;
    agenda::clear_classroom_completed()
}

fn classroom_remind(
    batch: &mut crate::classroom::ReminderItems,
    history: &mut History,
    completed: &agenda::Completed,
    prefs: &Preferences,
    quiet: bool,
    pending: &mut Pending,
) -> Result<()> {
    let ids: BTreeSet<_> = batch.rows.iter().map(|i| i.id).collect();
    history.retain(|id, _| ids.contains(id));
    for item in &batch.rows {
        let due = item.due.and_utc().timestamp();
        if item.status == Status::Submitted {
            history.insert(item.id, (due, 0));
        } else if history.get(&item.id) == Some(&(due, 0)) {
            let reopened = batch
                .reopened
                .get(&item.id)
                .and_then(|t| chrono::DateTime::from_timestamp(*t, 0))
                .map(|t| t.with_timezone(&Local).naive_local())
                .unwrap_or_else(|| Local::now().naive_local());
            let mark = window((item.due - reopened).num_seconds(), &prefs.task_hours);
            history.insert(item.id, (due, mark));
        } else if batch.offline && history.get(&item.id).is_none_or(|(at, _)| *at != due) {
            // The last successful foreground fetch is authoritative even if the
            // very first background refresh fails. Only send due reminders.
            history.insert(item.id, (due, NONE));
        }
    }
    // Classroom already supplies submission status. Never ask Moodle for it.
    let mut lookup = |_: &agenda::Item| Ok(Status::Unknown);
    remind(
        &mut batch.rows,
        history,
        completed,
        prefs,
        quiet,
        if batch.offline {
            Source::Saved(None)
        } else {
            Source::Live(&mut lookup)
        },
        pending,
    )
}

fn classroom_pass(prefs: &Preferences, quiet: bool) -> Result<Pending> {
    let mut batch = crate::classroom::reminder_items()?;
    let path = data_dir().join(CLASSROOM_HISTORY);
    let mut history: History = crate::read_optional(path.clone())
        .map_err(|_| STATE_ERROR)?
        .unwrap_or_default();
    let mut pending = Pending::default();
    if !history.is_empty() || !batch.rows.is_empty() {
        let before = history.clone();
        classroom_remind(
            &mut batch,
            &mut history,
            &agenda::completed()?,
            prefs,
            quiet,
            &mut pending,
        )?;
        if history != before {
            pending.store(path, &history)?;
        }
    }
    // Trouble with materials must not stop deadline reminders.
    match crate::classroom::data().and_then(|data| {
        crate::ui::subjects::updates::classes(
            &data_dir(),
            &data.classes,
            chrono::Utc::now().timestamp(),
            prefs.has(Enabled) && prefs.has(Materials),
            quiet,
            &mut pending,
        )
    }) {
        Ok(state) => pending.files.extend(state),
        Err(e) => crate::shared::errlog::write(format_args!("Classroom: {e}")),
    }
    for n in pending.notices.iter_mut().chain(&mut pending.silent) {
        n.2.insert_str(0, "Classroom · ");
    }
    Ok(pending)
}

// Called under the reminder lock after Moodle verifies the new account.
pub(crate) fn prepare_login(site: Site, account: u64) -> Result<bool> {
    let dir = data_dir();
    if !account_changed(&dir, site, account)? {
        return Ok(false);
    }
    grouping::prune_owner(site.key)?;
    let prefix = format!("{}/", site.url);
    let name = format!("{} · ", site.name);
    for file in ["notices.json", "pinned.json"] {
        let path = dir.join(file);
        let mut list = try_read_notices(&path)?;
        let len = list.len();
        list.retain(|n| !n.3.starts_with(&prefix) && !n.2.starts_with(&name));
        if list.len() != len {
            write_notices(&path, &list)?;
        }
    }
    Ok(true)
}
fn account_changed(dir: &std::path::Path, site: Site, account: u64) -> Result<bool> {
    Ok(
        crate::read_optional::<(Vec<u8>, u64)>(dir.join(filename(site, "reminders", 0)))?
            .is_some_and(|(_, old)| old != account),
    )
}

// Which account a login belongs to, for when Courses cannot say. Account 0 does not exist, so the
// name is free, and wiping the histories removes it too.
fn account_record(dir: &std::path::Path, site: Site, token: &str, account: u64) -> Result<State> {
    let record = (Sha256::digest(token.as_bytes()).to_vec(), account);
    Ok((
        dir.join(filename(site, "reminders", 0)),
        serde_json::to_vec(&record).map_err(|_| STATE_ERROR)?,
    ))
}

// Saved deadlines use only this login's own history.
fn saved_reminders<'a>(
    dir: &std::path::Path,
    site: Site,
    token: &str,
    completed: &agenda::Completed,
    prefs: &Preferences,
    quiet: bool,
    lookup: Option<&'a mut Lookup<'a>>,
) -> Result<Pending> {
    let mut pending = Pending::default();
    let read = |name: String| fs::read(dir.join(name)).ok();
    let Some((login, account)) = read(filename(site, "reminders", 0))
        .and_then(|b| serde_json::from_slice::<(Vec<u8>, u64)>(&b).ok())
    else {
        return Ok(pending);
    };
    if login != Sha256::digest(token.as_bytes()).to_vec() || !prefs.allows(Deadline, DueTask) {
        return Ok(pending);
    }
    let name = filename(site, "reminders", account);
    let Some(mut history) =
        read(name.clone()).and_then(|b| serde_json::from_slice::<History>(&b).ok())
    else {
        return Ok(pending);
    };
    let Some((_, mut items)) = read(SAVED_ITEMS.into()).and_then(|b| agenda::unpack(&b)) else {
        return Ok(pending);
    };
    items.retain(|i| i.site == site);
    let before = history.clone();
    remind(
        &mut items,
        &mut history,
        completed,
        prefs,
        quiet,
        Source::Saved(lookup),
        &mut pending,
    )?;
    if history != before {
        pending.store(dir.join(name), &history)?;
    }
    Ok(pending)
}

// The active courses with their names; without a list of them, those that have assignments.
fn contents_courses(
    enrolled: Option<Value>,
    active: Option<&[u64]>,
    assignments: &Value,
) -> Vec<(u64, String)> {
    let named = |rows: &Value| -> Vec<(u64, String)> {
        rows.as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                Some((
                    c["id"].as_u64()?,
                    html_text(c["fullname"].as_str().unwrap_or_default()),
                ))
            })
            .collect()
    };
    match active {
        Some(ids) => {
            let mut rows = enrolled.as_ref().map(named).unwrap_or_default();
            rows.retain(|c| ids.contains(&c.0));
            rows
        }
        None => named(&assignments["courses"]),
    }
}

fn sync(
    dir: &std::path::Path,
    site: Site,
    token: &str,
    prefs: &Preferences,
    quiet: bool,
    current: impl Fn() -> bool + Sync,
) -> Result<Pending> {
    if !current() {
        return Err(crate::OFFLINE);
    }
    let client = client()?;
    let check_data = |data: Result<Value>| -> Result<Value> {
        let data = data?;
        // The forum list is a bare array, which carries no error fields.
        if !data.is_array() {
            check(&data)?;
        }
        Ok(data)
    };
    let fetch = |method: &str, id| {
        if !current() {
            return Err(crate::OFFLINE);
        }
        check_data(request(site, &client, token, method, id))
    };
    let info = crate::site_data(site, &client, token, false)?;
    let account = crate::account(&info)?;
    if !current() {
        return Err(crate::OFFLINE);
    }
    let course_ids = crate::active_courses(site, &client, token)?;
    if !current() {
        return Err(crate::OFFLINE);
    }
    let want_forums = prefs.has(Enabled) && prefs.has(Forum);
    let (list, quizzes, forum_list) = std::thread::scope(|scope| {
        let quiz = scope.spawn(|| {
            check_data(crate::request_courses(
                site,
                &client,
                token,
                crate::QUIZZES,
                course_ids.as_deref(),
            ))
        });
        let forum_job = want_forums.then(|| {
            scope.spawn(|| {
                check_data(crate::request_courses(
                    site,
                    &client,
                    token,
                    FORUMS,
                    course_ids.as_deref(),
                ))
            })
        });
        let list = check_data(crate::request_courses(
            site,
            &client,
            token,
            LIST,
            course_ids.as_deref(),
        ));
        let forum_list = forum_job.map(|job| job.join().unwrap());
        (list, quiz.join().unwrap(), forum_list)
    });
    let path = dir.join(filename(site, "reminders", account));
    let list = list?;
    let mut items = agenda::parse(site, &list)?;
    let quiz_missing = match quizzes {
        Ok(data) if data["quizzes"].is_array() => {
            agenda::add_quizzes(&mut items, site, &list, &data);
            false
        }
        _ => true,
    };
    let mut pending = Pending::default();
    // Forum trouble must not stop deadline reminders.
    let forum_state = if let Some(forum_list) = forum_list {
        match forums(site, dir, account, &list, forum_list, fetch, &mut pending) {
            Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
            Err(e) => {
                crate::shared::errlog::write(format_args!("Diễn đàn: {e}"));
                None
            }
            Ok(state) => Some(state),
        }
    } else {
        // Advance the cutoff without fetching discussions while notifications are off.
        Some((
            dir.join(filename(site, "forums", account)),
            serde_json::to_vec(&(chrono::Utc::now().timestamp(), BTreeSet::<u64>::new()))
                .map_err(|_| STATE_ERROR)?,
        ))
    };
    if quiet {
        pending.silent.append(&mut pending.notices);
    }
    let mut batch = vec![];
    let undated_path = dir.join(filename(site, "assigns", account));
    let seen: Option<BTreeSet<u64>> = match fs::read(&undated_path) {
        Ok(bytes) => Some(serde_json::from_slice(&bytes).map_err(|_| STATE_ERROR)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(STATE_ERROR),
    };
    let seen = undated(site, &list, seen.as_ref(), &mut batch);
    if prefs.allows(Deadline, NewTask) {
        for n in batch {
            pending.queue(n, quiet);
        }
    }
    let mut fresh_items = items.clone();
    let mut history: History = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| STATE_ERROR)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let now = Local::now().naive_local();
            // The first run only records what already exists.
            let initial = fresh_items
                .drain(..)
                .filter(|i| i.due > now)
                .map(|i| (i.id, (i.due.and_utc().timestamp(), NONE)))
                .collect::<History>();
            println!("Đã ghi nhận {} hạn nộp hiện có.", initial.len());
            initial
        }
        Err(_) => return Err(STATE_ERROR),
    };
    let completed = agenda::completed().unwrap_or_default();
    remind(
        &mut fresh_items,
        &mut history,
        &completed,
        prefs,
        quiet,
        Source::Live(
            &mut |item| match agenda::lookup(item.id, item.team, fetch) {
                Err(crate::INVALID_TOKEN) => Err(crate::INVALID_TOKEN),
                Err(e) => {
                    crate::shared::errlog::write(e);
                    Ok(Status::Unknown)
                }
                found => found,
            },
        ),
        &mut pending,
    )?;
    for seen in fresh_items {
        if let Some(row) = items.iter_mut().find(|row| row.id == seen.id) {
            row.status = seen.status;
        }
    }
    let mut files = vec![
        (path, serde_json::to_vec(&history).map_err(|_| STATE_ERROR)?),
        (
            undated_path,
            serde_json::to_vec(&seen).map_err(|_| STATE_ERROR)?,
        ),
    ];
    files.extend(forum_state);
    // Trouble with course contents must not stop deadline or forum notices.
    if current() {
        let courses = contents_courses(
            crate::site_data(site, &client, token, true).ok(),
            course_ids.as_deref(),
            &list,
        );
        match crate::ui::subjects::updates::check(
            site,
            dir,
            account,
            &courses,
            |id| fetch(CONTENTS, Some(id)),
            chrono::Utc::now().timestamp(),
            prefs.has(Enabled) && prefs.has(Materials),
            quiet,
            &mut pending,
        ) {
            Err(crate::INVALID_TOKEN) => return Err(crate::INVALID_TOKEN),
            Err(e) => crate::shared::errlog::write(format_args!("Tài liệu: {e}")),
            Ok(state) => files.extend(state),
        }
    }
    files.push(account_record(dir, site, token, account)?);
    pending.files = files;
    pending.courses.push((
        site,
        agenda::Loaded {
            items,
            quiz_missing,
        },
    ));
    Ok(pending)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn state_files_keep_fit_names() {
        for kind in ["reminders", "forums", "assigns"] {
            assert_eq!(filename(SITES[0], kind, 7), format!("{kind}-7.json"));
            assert_eq!(filename(SITES[2], kind, 7), format!("{kind}-ctda-7.json"));
            assert_eq!(filename(SITES[1], kind, 7), format!("{kind}-hcmus-7.json"));
        }
    }

    #[test]
    fn save_and_try_read_notices_handle_missing_and_dirs() {
        let dir = std::env::temp_dir().join(format!("lumus-rem-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("notices.json");
        assert_eq!(try_read_notices(&file).unwrap().len(), 0);
        // Reading a directory returns an I/O error rather than silently returning Ok(vec![]).
        assert!(try_read_notices(&dir).is_err());
        save(&file, b"[]").unwrap();
        assert_eq!(try_read_notices(&file).unwrap().len(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn expiry_and_failures_are_isolated() {
        let mut pending = Pending::default();
        let mut mask = 1;
        let mut alerts = vec![];
        for index in [0, 1, 1] {
            assert_eq!(
                pending.collect(index, Err(INVALID_TOKEN), &mut mask, |_, body, _| {
                    alerts.push(body.to_string());
                    Ok(())
                }),
                Err(INVALID_TOKEN)
            );
        }
        assert_eq!(mask, 3);
        assert_eq!(alerts.len(), 1);
        assert!(alerts[0].contains("HCMUS"));
        let success = Pending {
            details: Default::default(),
            courses: vec![],
            silent: vec![],
            notices: vec![(0, "New".into(), "Lab".into(), "".into(), "".into())],
            files: vec![("fit.json".into(), vec![1])],
        };
        pending
            .collect(0, Ok(Some(success)), &mut mask, |_, _, _| panic!())
            .unwrap();
        assert!(
            pending
                .collect(1, Err("offline"), &mut mask, |_, _, _| panic!())
                .is_err()
        );
        assert_eq!(mask, 2);
        assert_eq!(pending.files.len(), 1);
        assert_eq!(pending.notices.len(), 1);
        assert!(pending.notices[0].2.starts_with("FIT · "));
        // The stored form keeps its separator; the student sees commas.
        assert_eq!(
            tidy("Lab\nFIT · Hạn 23:59 · Nháp"),
            "Lab\nFIT, Hạn 23:59, Nháp"
        );
        pending
            .collect(1, Ok(None), &mut mask, |_, _, _| panic!())
            .unwrap();
        assert_eq!(mask, 0);
    }

    fn lab(due: chrono::NaiveDateTime) -> agenda::Item {
        agenda::Item {
            team: false,
            site: SITES[0],
            id: 7,
            title: "Lab".into(),
            course: "OS".into(),
            due,
            real: None,
            description: "".into(),
            page: "".into(),
            links: Default::default(),
            status: Status::Open,
        }
    }

    #[test]
    fn classroom_never_becomes_a_moodle_assignment_or_cached_export() {
        let mut item = lab(Local::now().naive_local());
        let mut rows = vec![item.clone()];
        item.site = agenda::CLASSROOM;
        assert!(!item.assignment() && !item.quiz());
        rows.push(item.clone());
        let packed = agenda::pack(item.due, &rows);
        assert!(!String::from_utf8_lossy(&packed).contains("classroom"));
        assert_eq!(agenda::unpack(&packed).unwrap().1.len(), 1);
    }

    #[test]
    fn classroom_reminders_handle_submission_reopening_and_removal() {
        let mut item = lab(Local::now().naive_local() + chrono::Duration::hours(20));
        item.site = agenda::CLASSROOM;
        item.page = "https://classroom.google.com/c/7".into();
        let prefs = Preferences {
            task_hours: BTreeSet::from([1, 24]),
            ..Default::default()
        };
        let mut history = History::new();
        let mut pass = |rows: &mut [agenda::Item]| {
            let mut pending = Pending::default();
            classroom_remind(
                &mut crate::classroom::ReminderItems {
                    rows: rows.to_vec(),
                    ..Default::default()
                },
                &mut history,
                &Default::default(),
                &prefs,
                false,
                &mut pending,
            )
            .unwrap();
            (pending.counts(), history.clone())
        };
        assert_eq!(pass(&mut [item.clone()]).0, (1, 0));
        assert_eq!(pass(&mut [item.clone()]).0, (0, 0));
        item.status = Status::Submitted;
        assert_eq!(pass(&mut [item.clone()]).1[&7].1, 0);
        item.status = Status::Open;
        assert_eq!(pass(&mut [item.clone()]).0, (0, 0));
        assert_eq!(pass(&mut [item.clone()]).1[&7].1, 24);
        item.due += chrono::Duration::hours(12);
        assert_eq!(pass(&mut [item]).0, (1, 0));
        assert!(pass(&mut []).1.is_empty());
    }

    #[test]
    fn classroom_first_offline_pass_and_alarm_after_reclaim() {
        let now = Local::now();
        let mut item = lab(now.naive_local() + chrono::Duration::minutes(59));
        item.site = agenda::CLASSROOM;
        let prefs = Preferences {
            task_hours: BTreeSet::from([1, 24]),
            ..Default::default()
        };
        for offline in [true, false] {
            let mut batch = crate::classroom::ReminderItems {
                rows: vec![item.clone()],
                offline,
                reopened: BTreeMap::from([(item.id, now.timestamp() - 3600)]),
            };
            let mut history = if offline {
                History::new()
            } else {
                History::from([(item.id, (item.due.and_utc().timestamp(), 0))])
            };
            let mut pending = Pending::default();
            for _ in 0..2 {
                classroom_remind(
                    &mut batch,
                    &mut history,
                    &Default::default(),
                    &prefs,
                    false,
                    &mut pending,
                )
                .unwrap();
            }
            assert_eq!(pending.counts(), (1, 0));
            assert_eq!(pending.notices[0].1, "Sắp đến hạn");
        }
    }

    #[test]
    fn a_deadline_reminder_held_by_quiet_hours_is_not_used_up() {
        let mut prefs = Preferences::default();
        prefs.flags.insert(crate::alerts::Flag::Quiet);
        // Quiet now, ending at the next full hour.
        let now = Local::now();
        (prefs.start, prefs.end) = (now.hour(), (now.hour() + 1) % 24);
        let due = now.naive_local() + chrono::Duration::hours(20);
        let at = due.and_utc().timestamp();
        for old in [(7, (at, NONE)), (8, (at, NONE))] {
            let mut history = History::from([old]);
            let mut pending = Pending::default();
            let run = |quiet, history: &mut History, pending: &mut Pending| {
                remind(
                    &mut [lab(due)],
                    history,
                    &Default::default(),
                    &prefs,
                    quiet,
                    Source::Live(&mut |_| Ok(Status::Open)),
                    pending,
                )
                .unwrap();
            };
            run(true, &mut history, &mut pending);
            // Known items stay silent and unrecorded; a new one is listed without its mark.
            let new = old.0 != 7;
            assert_eq!(pending.counts(), (0, usize::from(new)));
            assert_eq!(history.get(&7), Some(&(at, NONE)));
            run(false, &mut history, &mut pending);
            assert_eq!(pending.counts(), (1, usize::from(new)));
            assert_eq!(history[&7], (at, 24));
        }
    }

    #[test]
    fn saved_deadlines_are_reminded_once_when_courses_is_unreachable() {
        let dir = std::env::temp_dir().join(format!("lumus-offline-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let prefs = Preferences::default();
        let due = Local::now().naive_local() + chrono::Duration::hours(20);
        let at = due.and_utc().timestamp();
        let item = |id, status| agenda::Item {
            id,
            status,
            ..lab(due)
        };
        // 7 is due soon; 8 is new, 9 submitted, 10 moved and 11 marked done.
        let items = [
            item(7, Status::Pending),
            item(8, Status::Open),
            item(9, Status::Submitted),
            item(10, Status::Open),
            item(11, Status::Open),
        ];
        let history = History::from([
            (7, (at, NONE)),
            (9, (at, NONE)),
            (10, (at - 60, NONE)),
            (11, (at, NONE)),
        ]);
        let completed = BTreeSet::from([items[4].completion_key()]);
        fs::write(
            dir.join(SAVED_ITEMS),
            agenda::pack(due - chrono::Duration::days(1), &items),
        )
        .unwrap();
        fs::write(
            dir.join("reminders-5.json"),
            serde_json::to_vec(&history).unwrap(),
        )
        .unwrap();
        let run = |token| {
            saved_reminders(&dir, SITES[0], token, &completed, &prefs, false, None).unwrap()
        };
        // Nothing says whose history that is, or it belongs to another login.
        assert_eq!(run("mine").counts(), (0, 0));
        let (path, record) = account_record(&dir, SITES[0], "mine", 5).unwrap();
        fs::write(path, record).unwrap();
        assert!(!account_changed(&dir, SITES[0], 5).unwrap());
        assert!(account_changed(&dir, SITES[0], 6).unwrap());
        assert_eq!(run("other").counts(), (0, 0));
        let alarm = |status| {
            saved_reminders(
                &dir,
                SITES[0],
                "mine",
                &completed,
                &prefs,
                false,
                Some(&mut |item| {
                    assert_eq!(item.id, 7);
                    status
                }),
            )
            .unwrap()
        };
        assert_eq!(alarm(Ok(Status::Submitted)).counts(), (0, 0));
        let pending = alarm(Err(crate::OFFLINE));
        assert_eq!(pending.counts(), (1, 0));
        assert_eq!(pending.notices[0].1, "Sắp đến hạn");
        assert!(pending.notices[0].2.ends_with("Cần kiểm tra trạng thái"));
        for (path, bytes) in &pending.files {
            fs::write(path, bytes).unwrap();
        }
        assert_eq!(run("mine").counts(), (0, 0));
        assert_eq!(alarm(Ok(Status::Open)).counts(), (0, 0));
        // The live pass reads the same history, so it does not repeat the reminder.
        let saved: History =
            serde_json::from_slice(&fs::read(dir.join("reminders-5.json")).unwrap()).unwrap();
        let now = Local::now().naive_local().and_utc().timestamp();
        assert_eq!(plan(saved.get(&7).copied(), at, now, &prefs), None);
        assert_eq!(
            plan(saved.get(&7).copied(), at + 60, now, &prefs),
            Some("Hạn nộp đã thay đổi")
        );
        assert!(!saved.contains_key(&8) && saved[&10] == (at - 60, NONE));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn undated_assignments_are_announced_once() {
        let list = serde_json::json!({"courses":[{"fullname":"OS","assignments":[
            {"id":1,"cmid":9,"name":"Lab","duedate":0},
            {"id":2,"duedate":1800000000,"nosubmissions":0}
        ]}]});
        let mut batch = Vec::new();
        let first = undated(SITES[0], &list, None, &mut batch);
        assert!(batch.is_empty() && first.contains(&1) && !first.contains(&2));
        let seen = undated(SITES[0], &list, Some(&BTreeSet::new()), &mut batch);
        assert_eq!(batch.len(), 1);
        undated(SITES[0], &list, Some(&seen), &mut batch);
        assert_eq!(batch.len(), 1);
    }

    #[test]
    fn notices_keep_the_newest() {
        let path = std::env::temp_dir().join(format!("cf-notices-{}.json", std::process::id()));
        for at in 0..KEPT as i64 + 2 {
            let notice = (at, "Bài tập mới".into(), "Lab".into(), "".into(), "".into());
            record(&path, [notice]).unwrap();
        }
        let all = read_notices(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!(
            (all.len(), all[0].0, all[4].0),
            (KEPT, KEPT as i64 + 1, KEPT as i64 - 3)
        );
    }
    #[test]
    fn pinned_notices_round_trip_and_ignore_the_recent_limit() {
        let dir = std::env::temp_dir().join(format!("cf-pins-{}", std::process::id()));
        let path = dir.join("pinned.json");
        let list: Vec<Notice> = (0..KEPT as i64 + 3)
            .map(|at| {
                (
                    at,
                    "Sắp đến hạn".into(),
                    "Lab".into(),
                    "".into(),
                    "Nội dung".into(),
                )
            })
            .collect();
        write_notices(&path, &list).unwrap();
        let read = read_notices(&path);
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(read, list);
    }
    #[test]
    fn notice_content() {
        let list = serde_json::json!({"courses": [{"assignments": [
            {"id": 7, "cmid": 42, "intro": "<p>Nộp&nbsp;A &amp;lt; B</p>\n<ul><li>một</li></ul><br/>hết"}
        ]}]});
        let (link, text) = assign_page(SITES[1], &list["courses"][0]["assignments"][0]);
        assert_eq!(
            link,
            "https://courses.hcmus.edu.vn/mod/assign/view.php?id=42"
        );
        assert_eq!(text.as_str(), "Nộp A &lt; B\n\n• một\nhết");
        assert_eq!(html_text("a < b"), "a < b");
    }
    #[test]
    fn html_text_formats_moodle_lists_tables_styles_and_entities() {
        let seminar = "<p>Các nhóm nộp bản mô tả nội dung seminar.</p>\
            <p>1. Yêu cầu hình thức</p>\
            <ul>\
            <li><p>Độ dài: 2 trang A4.</p></li>\
            <li><p>&nbsp;</p></li>\
            <li><p>&#8203;</p></li>\
            <li><br/></li>\
            <li><p>Định dạng: File PDF hoặc Word (.docx).</p></li>\
            </ul>";
        assert_eq!(
            html_text(seminar),
            "Các nhóm nộp bản mô tả nội dung seminar.\n\n1. Yêu cầu hình thức\n\n• Độ dài: 2 trang A4.\n• Định dạng: File PDF hoặc Word (.docx)."
        );

        let ordered_nested = "<ol start=\"3\"><li><p>Mục ba</p><p>Chi tiết</p><ul><li>Con</li></ul></li><li>Mục bốn</li></ol>";
        assert_eq!(
            html_text(ordered_nested),
            "3. Mục ba\n  Chi tiết\n  • Con\n4. Mục bốn"
        );

        let word_table = "<style>p{color:red}</style><script>alert(1)</script><!--[if gte mso 9]><xml>bad</xml><![endif]-->\
            <P>Bảng &ndash; điểm &amp;lt; 10 &#x2019;ok&#8217; &#273;ủ</P>\
            <TABLE><TR><TD><P>Cột 1</P></TD><TD><P>Cột 2</P></TD></TR>\
            <TR><TD>A</TD><TD>B</TD></TR></TABLE>";
        assert_eq!(
            html_text(word_table),
            "Bảng – điểm &lt; 10 ’ok’ đủ\n\nCột 1 | Cột 2\nA | B"
        );

        let pre_and_attrs = "<p>Dùng <a title=\"a > b\">Link</a> khi x <= 5</p>\
            <pre><code>fn main() {\n  println!(\"hi\");\n}</code></pre>\
            <p><img src=\"x\"> <img src=\"y\" alt=\"Sơ đồ lớp\"></p>";
        assert_eq!(
            html_text(pre_and_attrs),
            "Dùng Link khi x <= 5\n\nfn main() {\n  println!(\"hi\");\n}\n\n[Ảnh] [Ảnh: Sơ đồ lớp]"
        );

        // Unclosed markup keeps the text before it once, and its "<" as text.
        assert_eq!(html_text("Trước <!-- chưa đóng"), "Trước <!-- chưa đóng");
        assert_eq!(html_text("Điểm <? 5"), "Điểm <? 5");
        assert_eq!(html_text("Lưu ý <!quan trọng"), "Lưu ý <!quan trọng");
        assert_eq!(html_text("A <![CDATA[ x"), "A <![CDATA[ x");
        assert_eq!(
            html_text(
                "<p>A</p><figure><img alt=\"Hình\"><figcaption>Chú thích</figcaption></figure>"
            ),
            "A\n\n[Ảnh: Hình]\nChú thích"
        );

        let dup = serde_json::json!({
            "cmid": 9,
            "intro": "<p>Nội dung trùng</p>",
            "activity": "<p>Nội dung trùng</p>"
        });
        assert_eq!(assign_page(SITES[0], &dup).1.as_str(), "Nội dung trùng");
    }
    #[test]
    fn school_notices_received_together_use_publication_day() {
        let mut list = ["07/11/2026", "30/11/2026", "03/12/2026"].map(|day| {
            (
                1800000000,
                "Tin trường".into(),
                format!("Bài {day}\nHọc vụ · {day}"),
                day.into(),
                "".into(),
            )
        });
        let old = list.clone();
        newest_first(&mut list);
        assert_eq!(list, [old[2].clone(), old[1].clone(), old[0].clone()]);
        assert!(
            summary(&list)
                .unwrap()
                .1
                .starts_with("Tin trường: Bài 03/12/2026")
        );
    }

    #[test]
    fn pre_install_notices_are_excluded_even_when_news_arrives_late() {
        let start = chrono::DateTime::parse_from_rfc3339("2026-12-20T10:00:00+07:00")
            .unwrap()
            .timestamp();
        let mut notices: Vec<Notice> = vec![
            (
                start + 1,
                "Tin trường".into(),
                "Tin cũ\nHọc vụ · 07/11/2026".into(),
                "".into(),
                "".into(),
            ),
            (
                start - 1,
                FORUM_NEW.into(),
                "Cũ".into(),
                "".into(),
                "".into(),
            ),
            (start, FORUM_NEW.into(), "Mới".into(), "".into(), "".into()),
            (
                start + 1,
                FORUM_EDIT.into(),
                "Đã sửa".into(),
                "".into(),
                "".into(),
            ),
        ];
        retain_since(&mut notices, start);
        assert_eq!(
            notices.iter().map(|n| n.2.as_str()).collect::<Vec<_>>(),
            ["Mới", "Đã sửa"]
        );
    }

    #[test]
    fn popups_are_grouped() {
        let one: Notice = (0, "K".into(), "Lab\nMôn".into(), "".into(), "".into());
        assert_eq!(summary(&[]), None);
        assert_eq!(
            summary(std::slice::from_ref(&one)),
            Some(("K".into(), "Lab\nMôn".into()))
        );
        let (title, body) = summary(&vec![one; 6]).unwrap();
        assert_eq!(title, "6 thông báo mới");
        assert_eq!(body.lines().count(), 5);
        assert!(body.starts_with("K: Lab\n") && body.ends_with("và 2 thông báo khác"));
    }
    #[test]
    fn only_recent_unseen_topics() {
        let data = serde_json::json!({"discussions": [
            {"discussion": 1, "created": 50, "name": "old", "userfullname": "A"},
            {"discussion": 2, "created": 150, "name": "seen", "userfullname": "A"},
            {"discussion": 3, "created": 150, "name": "new", "userfullname": "B"},
        ]});
        let (since, mut old) = forum_history(b"[100,[2]]").unwrap();
        assert_eq!(
            fresh(&data, since, &mut old),
            [(&data["discussions"][2], false)]
        );
        let mut seen = ForumHistory::new();
        assert_eq!(fresh(&data, 0, &mut seen).len(), 3);
        let mut edited = data.clone();
        edited["discussions"][0]["numreplies"] = 2.into();
        edited["discussions"][0]["timemodified"] = 500.into();
        assert!(fresh(&edited, 0, &mut seen).is_empty());
        edited["discussions"][1]["message"] = "Đổi phòng".into();
        assert_eq!(
            fresh(&edited, 0, &mut seen),
            [(&edited["discussions"][1], true)]
        );
        assert!(fresh(&edited, 0, &mut seen).is_empty());
        let raw = serde_json::to_vec(&(0, &seen)).unwrap();
        assert_eq!(forum_history(&raw).unwrap().1, seen);
    }
    #[test]
    fn multiple_thresholds_migrate_old_unsent_state_and_skip_duplicates() {
        let mut prefs = Preferences::default();
        prefs.preset(crate::alerts::Mode::Full);
        for (prior, hour) in [(25, 72), (72, 24), (24, 6), (6, 1)] {
            let due = hour * 3600;
            assert_eq!(
                plan(Some((due, prior)), due, 0, &prefs),
                Some("Sắp đến hạn")
            );
            assert_eq!(plan(Some((due, hour)), due, 0, &prefs), None);
        }
    }
    #[test]
    fn new_changed_or_24h() {
        let plan = |old, due, now| super::plan(old, due, now, &Preferences::default());
        assert_eq!(plan(None, 90000, 0), Some("Bài tập mới"));
        assert_eq!(plan(None, 100, 100), None);
        assert_eq!(plan(Some((86401, 25)), 86401, 0), None);
        assert_eq!(plan(Some((86400, 25)), 86400, 0), Some("Sắp đến hạn"));
        for sent in [24, 6, 1, 0] {
            assert_eq!(plan(Some((3600, sent)), 3600, 0), None);
        }
        for due in [91000, 3600] {
            assert_eq!(plan(Some((90000, 24)), due, 0), Some("Hạn nộp đã thay đổi"));
        }
    }

    #[cfg(all(target_os = "linux", not(lumus_mobile)))]
    #[test]
    fn background_updates_the_week_without_calendar() {
        // GLib caches XDG paths, so isolate the cache writer in its own process.
        if std::env::var_os("LUMUS_WEEK_TEST").is_none() {
            let root = std::env::temp_dir().join(format!("lumus-week-{}", std::process::id()));
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .arg("background_updates_the_week_without_calendar")
                .env("LUMUS_WEEK_TEST", "1")
                .env("XDG_DATA_HOME", &root)
                .env("XDG_CONFIG_HOME", &root)
                .env("XDG_CACHE_HOME", &root)
                .status()
                .unwrap();
            assert!(status.success());
            fs::remove_dir_all(root).unwrap();
            return;
        }
        let _pass = lock().unwrap();
        let _busy = crate::ui::gcal::lock().unwrap();
        let now = Local::now().naive_local();
        let mut item = lab(now + chrono::Duration::days(1));
        item.status = Status::Submitted;
        let path = data_dir().join(SAVED_ITEMS);
        save(&path, &agenda::pack(now, &[item.clone()])).unwrap();
        item.due += chrono::Duration::days(1);
        item.status = Status::Pending;
        crate::ui::gcal::background(vec![(
            item.site,
            agenda::Loaded {
                items: vec![item.clone()],
                quiz_missing: false,
            },
        )])
        .unwrap();
        let (_, rows) = agenda::unpack(&fs::read(path).unwrap()).unwrap();
        assert_eq!(
            rows[0].due.and_utc().timestamp(),
            item.due.and_utc().timestamp()
        );
        assert_eq!(rows[0].status, Status::Submitted);
    }

    #[cfg(not(lumus_mobile))]
    #[test]
    fn a_busy_service_is_waited_for_and_is_no_disk_fault() {
        let second = std::time::Duration::from_secs(1);
        let held = wait_lock(second * 20, || true).unwrap().unwrap();
        assert!(lock().is_err());
        assert!(matches!(wait_lock(second * 20, || false), Ok(None)));
        let free = std::thread::spawn(move || {
            std::thread::sleep(second / 2);
            drop(held);
        });
        assert!(matches!(wait_lock(second * 20, || true), Ok(Some(_))));
        free.join().unwrap();
    }
}

#[path = "reminders/grouping.rs"]
pub(crate) mod grouping;
