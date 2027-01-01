use super::*;
use flate2::read::GzDecoder;
use regex_lite::Regex;
use reqwest::Url;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc;

pub(super) const ALLOWED_HOSTS: &[&str] = &[
    "hcmus.edu.vn",
    "ctsv.hcmus.edu.vn",
    "ktdbcl.hcmus.edu.vn",
    "www.ctda.hcmus.edu.vn",
    "ctda.hcmus.edu.vn",
    "www.fit.hcmus.edu.vn",
    "fit.hcmus.edu.vn",
    "math.hcmus.edu.vn",
    "phys.hcmus.edu.vn",
    "vlhn-hcmus.com",
    "www.vlhn-hcmus.com",
    "oceanology.hcmus.edu.vn",
    "chemistry.hcmus.edu.vn",
    "fetel.hcmus.edu.vn",
    "www.fetel.hcmus.edu.vn",
    "fbb.hcmus.edu.vn",
    "geology.hcmus.edu.vn",
    "environment.hcmus.edu.vn",
    "mst.hcmus.edu.vn",
    "fis.hcmus.edu.vn",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Rss,
    WpJson,
    CtsvJson,
    ChemJson,
    PhysJson,
    FitHtml,
    FbbHtml,
    MstHtml,
    VlhnHtml,
    OceanHtml,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SourceSpec {
    pub(super) origin: &'static str,
    pub(super) kind: Kind,
    pub(super) url: &'static str,
    pub(super) limit: usize,
    pub(super) timeout_secs: u64,
    pub(super) paginated: bool,
    pub(super) force_jobs: bool,
}

const fn spec(
    origin: &'static str,
    kind: Kind,
    url: &'static str,
    limit: usize,
    timeout_secs: u64,
    paginated: bool,
    force_jobs: bool,
) -> SourceSpec {
    SourceSpec {
        origin,
        kind,
        url,
        limit,
        timeout_secs,
        paginated,
        force_jobs,
    }
}

pub(super) fn school_link(raw: &str) -> Option<String> {
    let url = Url::parse(raw.trim()).ok()?;
    let host = url.host_str()?;
    (url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && ALLOWED_HOSTS.contains(&host))
    .then(|| url.to_string())
}

pub(super) fn origin_from_url(link: &str) -> &'static str {
    let Some(host) = Url::parse(link)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
    else {
        return "hcmus";
    };
    match host.as_str() {
        "ctsv.hcmus.edu.vn" => "ctsv",
        "ktdbcl.hcmus.edu.vn" => "ktdbcl",
        "www.ctda.hcmus.edu.vn" | "ctda.hcmus.edu.vn" => "ctda",
        "www.fit.hcmus.edu.vn" | "fit.hcmus.edu.vn" => "cntt",
        "math.hcmus.edu.vn" => "toan",
        "phys.hcmus.edu.vn"
        | "vlhn-hcmus.com"
        | "www.vlhn-hcmus.com"
        | "oceanology.hcmus.edu.vn" => "vatly",
        "chemistry.hcmus.edu.vn" => "hoa",
        "fetel.hcmus.edu.vn" | "www.fetel.hcmus.edu.vn" => "dtvt",
        "fbb.hcmus.edu.vn" => "sinh",
        "geology.hcmus.edu.vn" => "diachat",
        "environment.hcmus.edu.vn" => "moitruong",
        "mst.hcmus.edu.vn" => "vatlieu",
        "fis.hcmus.edu.vn" => "liennganh",
        _ => "hcmus",
    }
}

pub(super) fn origin_label(origin: &str) -> Option<&'static str> {
    match origin {
        "ctsv" => Some("CTSV"),
        "ktdbcl" => Some("Khảo thí"),
        "ctda" => Some("CTĐA"),
        "cntt" => Some("Khoa CNTT"),
        "toan" => Some("Khoa Toán – Tin học"),
        "vatly" => Some("Khoa Vật lý"),
        "dtvt" => Some("Khoa ĐTVT"),
        "vatlieu" => Some("Khoa KH&CN Vật liệu"),
        "hoa" => Some("Khoa Hóa học"),
        "sinh" => Some("Khoa Sinh học"),
        "diachat" => Some("Khoa Địa chất"),
        "moitruong" => Some("Khoa Môi trường"),
        "liennganh" => Some("Khoa KH Liên ngành"),
        _ => None,
    }
}

fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "hellip" => '…',
        "deg" => '°',
        "times" => '×',
        "agrave" => 'à',
        "aacute" => 'á',
        "acirc" => 'â',
        "atilde" => 'ã',
        "egrave" => 'è',
        "eacute" => 'é',
        "ecirc" => 'ê',
        "igrave" => 'ì',
        "iacute" => 'í',
        "ograve" => 'ò',
        "oacute" => 'ó',
        "ocirc" => 'ô',
        "otilde" => 'õ',
        "ugrave" => 'ù',
        "uacute" => 'ú',
        "yacute" => 'ý',
        "Agrave" => 'À',
        "Aacute" => 'Á',
        "Acirc" => 'Â',
        "Atilde" => 'Ã',
        "Egrave" => 'È',
        "Eacute" => 'É',
        "Ecirc" => 'Ê',
        "Igrave" => 'Ì',
        "Iacute" => 'Í',
        "Ograve" => 'Ò',
        "Oacute" => 'Ó',
        "Ocirc" => 'Ô',
        "Otilde" => 'Õ',
        "Ugrave" => 'Ù',
        "Uacute" => 'Ú',
        "Yacute" => 'Ý',
        _ => return None,
    })
}

pub(super) fn unescape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';').filter(|&i| i > 0 && i <= 10) {
            let entity = &after[..semi];
            let decoded = if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = entity.strip_prefix('#') {
                dec.parse::<u32>().ok().and_then(char::from_u32)
            } else {
                named_entity(entity)
            };
            if let Some(ch) = decoded {
                out.push(ch);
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

fn strip_tag_block(html: &str, tag: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(html.len());
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find(&open) {
        let start = pos + rel;
        let after_name = start + open.len();
        if !lower
            .as_bytes()
            .get(after_name)
            .is_none_or(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/'))
        {
            out.push_str(&html[pos..after_name]);
            pos = after_name;
            continue;
        }
        out.push_str(&html[pos..start]);
        let Some(end_rel) = lower[after_name..].find(&close) else {
            return out;
        };
        pos = after_name + end_rel + close.len();
    }
    out.push_str(&html[pos..]);
    out
}

pub(super) fn plain(html: &str) -> String {
    let mut cleaned = strip_tag_block(html, "script");
    for tag in ["style", "noscript", "nav"] {
        cleaned = strip_tag_block(&cleaned, tag);
    }
    let mut inside = false;
    let text: String = cleaned
        .chars()
        .filter_map(|c| match c {
            '<' => {
                inside = true;
                Some(' ')
            }
            '>' if inside => {
                inside = false;
                None
            }
            _ => (!inside).then_some(c),
        })
        .collect();
    unescape_html(&text)
}

fn has_class_token(tag_lower: &str, class_name: &str) -> bool {
    if !tag_lower.contains("class=") {
        return false;
    }
    tag_lower.match_indices(class_name).any(|(pos, _)| {
        let before = tag_lower.as_bytes().get(pos.wrapping_sub(1)).copied();
        let after = tag_lower.as_bytes().get(pos + class_name.len()).copied();
        let ok = |b: Option<u8>| {
            b.is_none_or(|c| c.is_ascii_whitespace() || matches!(c, b'"' | b'\'' | b'='))
        };
        (pos == 0 || ok(before)) && ok(after)
    })
}

fn find_tag_start<'a>(
    lower: &'a str,
    base: usize,
    marker: &str,
    require_class: bool,
) -> Option<(&'a str, usize)> {
    lower[base..].match_indices(marker).find_map(|(rel, _)| {
        let i = base + rel;
        let tag_rel = lower[base..i].rfind('<')?;
        let tag_start = base + tag_rel;
        if lower[tag_start..i].contains('>') {
            return None;
        }
        let tag_end_rel = lower[tag_start..].find('>')?;
        let tag_slice = &lower[tag_start..tag_start + tag_end_rel];
        if require_class && !has_class_token(tag_slice, marker) {
            return None;
        }
        let tag_name = tag_slice[1..]
            .split(|c: char| c.is_ascii_whitespace() || c == '/' || c == '>')
            .next()
            .unwrap_or("");
        (!tag_name.is_empty()).then_some((tag_name, tag_start + tag_end_rel + 1))
    })
}

fn balanced_slice<'a>(slice: &'a str, tag: &str) -> &'a str {
    if !matches!(tag, "div" | "article" | "section") {
        return slice;
    }
    let lower = slice.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut depth = 1usize;
    let mut pos = 0usize;
    while pos < lower.len() {
        let next_open = lower[pos..].find(&open).map(|r| pos + r);
        let next_close = lower[pos..].find(&close).map(|r| pos + r);
        match (next_open, next_close) {
            (Some(o), Some(c)) if o < c => {
                let after = o + open.len();
                if lower
                    .as_bytes()
                    .get(after)
                    .is_none_or(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/'))
                {
                    depth += 1;
                }
                pos = after;
            }
            (_, Some(c)) => {
                depth -= 1;
                if depth == 0 {
                    return &slice[..c];
                }
                pos = c + close.len();
            }
            _ => break,
        }
    }
    slice
}

pub(super) fn extract_content(html: &str) -> &str {
    const CLASS_MARKERS: [&str; 7] = [
        "the_content_wrapper",
        "post-wrapper-content",
        "entry-content",
        "post-content",
        "the-content",
        "nm-content",
        "dd-article",
    ];
    let lower = html.to_ascii_lowercase();
    let base = lower.find("</head>").map_or(0, |i| i + "</head>".len());
    let container = CLASS_MARKERS
        .iter()
        .find_map(|&m| find_tag_start(&lower, base, m, true))
        .or_else(|| find_tag_start(&lower, base, "itemprop=\"articlebody\"", false))
        .or_else(|| find_tag_start(&lower, base, "itemprop='articlebody'", false))
        .or_else(|| {
            lower[base..]
                .match_indices("<article")
                .find_map(|(rel, _)| {
                    let tag_start = base + rel;
                    let after = tag_start + "<article".len();
                    if !lower
                        .as_bytes()
                        .get(after)
                        .is_none_or(|b| b.is_ascii_whitespace() || *b == b'>')
                    {
                        return None;
                    }
                    let tag_end = lower[tag_start..].find('>')?;
                    Some(("article", tag_start + tag_end + 1))
                })
        });
    let mut slice = match container {
        Some((tag, start)) => balanced_slice(&html[start..], tag),
        None => &html[base..],
    };
    let slice_lower = slice.to_ascii_lowercase();
    let mut cut = slice.len();
    for stop in [
        "</article>",
        "<footer",
        "class=\"post-views",
        "class=\"post-nav",
        "class=\"post-related",
        "class=\"related-posts",
    ] {
        if let Some(i) = slice_lower.find(stop) {
            cut = cut.min(i);
        }
    }
    slice = &slice[..cut];
    slice
}

pub(super) fn specs_for(studies: &Studies) -> Vec<SourceSpec> {
    let mut out = vec![
        spec(
            "hcmus",
            Kind::WpJson,
            "https://hcmus.edu.vn/wp-json/wp/v2/posts?categories=3&per_page=10&_fields=date,link,title,content",
            10,
            10,
            true,
            false,
        ),
        spec(
            "ctsv",
            Kind::CtsvJson,
            "https://ctsv.hcmus.edu.vn/api/news",
            10,
            10,
            true,
            false,
        ),
        spec(
            "ktdbcl",
            Kind::Rss,
            "https://ktdbcl.hcmus.edu.vn/index.php/thong-bao?format=feed&type=rss",
            8,
            10,
            false,
            false,
        ),
    ];

    let Some(faculty) = studies.faculty else {
        return out;
    };
    match faculty.key {
        "cntt" => {
            out.extend([
                spec(
                    "cntt",
                    Kind::FitHtml,
                    "https://www.fit.hcmus.edu.vn/tin-tuc/c/thong-bao-chung",
                    6,
                    10,
                    true,
                    false,
                ),
                spec(
                    "cntt",
                    Kind::FitHtml,
                    "https://www.fit.hcmus.edu.vn/tin-tuc/c/thong-tin-hoc-bong",
                    5,
                    10,
                    true,
                    false,
                ),
                spec(
                    "cntt",
                    Kind::FitHtml,
                    "https://www.fit.hcmus.edu.vn/tin-tuc/c/thong-tin-tuyen-dung",
                    5,
                    10,
                    true,
                    true,
                ),
            ]);
            if matches!(studies.program, Some(ENGLISH | ADVANCED)) {
                out.extend([
                    spec(
                        "ctda",
                        Kind::WpJson,
                        "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/posts?categories_exclude=9,20,22,16,13,61,44,59,1241,1244&per_page=10&_fields=date,link,title,content",
                        10,
                        10,
                        true,
                        false,
                    ),
                    spec(
                        "ctda",
                        Kind::WpJson,
                        "https://www.ctda.hcmus.edu.vn/wp-json/wp/v2/posts?categories=9&per_page=5&_fields=date,link,title,content",
                        5,
                        10,
                        true,
                        true,
                    ),
                ]);
            } else {
                out.extend([
                    spec(
                        "cntt",
                        Kind::FitHtml,
                        "https://www.fit.hcmus.edu.vn/tin-tuc/c/thong-bao-he-chinh-quy",
                        8,
                        10,
                        true,
                        false,
                    ),
                    spec(
                        "cntt",
                        Kind::FitHtml,
                        "https://www.fit.hcmus.edu.vn/tin-tuc/c/tot-nghiep-qui-trinh-thuc-hien",
                        6,
                        10,
                        true,
                        false,
                    ),
                    spec(
                        "cntt",
                        Kind::FitHtml,
                        "https://www.fit.hcmus.edu.vn/tin-tuc/c/lich-truc-co-van-hoc-tap",
                        3,
                        10,
                        false,
                        false,
                    ),
                ]);
            }
        }
        "toan" => {
            out.extend([
                spec(
                    "toan",
                    Kind::Rss,
                    "https://math.hcmus.edu.vn/tin-tuc/tin-giao-vu?format=feed&type=rss",
                    8,
                    12,
                    false,
                    false,
                ),
                spec(
                    "toan",
                    Kind::Rss,
                    "https://math.hcmus.edu.vn/tin-tuc/tin-hoc-bong-viec-lam?format=feed&type=rss",
                    8,
                    12,
                    false,
                    false,
                ),
                spec(
                    "toan",
                    Kind::Rss,
                    "https://math.hcmus.edu.vn/tin-tuc/thong-tin-hoat-dong-khoa?format=feed&type=rss",
                    5,
                    12,
                    false,
                    false,
                ),
            ]);
        }
        "vatly" => {
            out.extend([
                spec(
                    "vatly",
                    Kind::PhysJson,
                    "https://phys.hcmus.edu.vn/be/posts/public/list?category=educational-news&pageSize=8",
                    8,
                    10,
                    true,
                    false,
                ),
                spec(
                    "vatly",
                    Kind::PhysJson,
                    "https://phys.hcmus.edu.vn/be/posts/public/list?category=scholarship&pageSize=5",
                    5,
                    10,
                    true,
                    false,
                ),
                spec(
                    "vatly",
                    Kind::PhysJson,
                    "https://phys.hcmus.edu.vn/be/posts/public/list?category=event&pageSize=3",
                    3,
                    10,
                    false,
                    false,
                ),
                spec(
                    "vatly",
                    Kind::PhysJson,
                    "https://phys.hcmus.edu.vn/be/posts/public/list?category=recruitment&pageSize=5",
                    5,
                    10,
                    true,
                    true,
                ),
            ]);
            let major = studies.major.map(|m| m.0);
            if matches!(major, None | Some("Kỹ thuật hạt nhân" | "Vật lý y khoa")) {
                out.push(spec(
                    "vatly",
                    Kind::VlhnHtml,
                    "https://vlhn-hcmus.com/",
                    8,
                    10,
                    false,
                    false,
                ));
            }
            if major == Some("Hải dương học") {
                out.push(spec(
                    "vatly",
                    Kind::OceanHtml,
                    "https://oceanology.hcmus.edu.vn/category/dao-tao-dh/",
                    6,
                    2,
                    false,
                    false,
                ));
            }
        }
        "hoa" => {
            let acad_url = match studies.major.map(|m| m.0) {
                Some("Hóa học") => {
                    "https://chemistry.hcmus.edu.vn/api/blog-posts?size=10&sort=id,desc&categoryId.in=1603,1602,1851,1901,1853,1854"
                }
                Some("Công nghệ kỹ thuật hóa học") => {
                    "https://chemistry.hcmus.edu.vn/api/blog-posts?size=10&sort=id,desc&categoryId.in=1606,1605,1851,1901,1853,1854"
                }
                _ => {
                    "https://chemistry.hcmus.edu.vn/api/blog-posts?size=10&sort=id,desc&categoryId.in=1603,1602,1606,1605,1851,1901,1853,1854"
                }
            };
            out.extend([
                spec("hoa", Kind::ChemJson, acad_url, 10, 10, true, false),
                spec(
                    "hoa",
                    Kind::ChemJson,
                    "https://chemistry.hcmus.edu.vn/api/blog-posts?size=5&sort=id,desc&categoryId.equals=1852",
                    5,
                    10,
                    true,
                    true,
                ),
            ]);
        }
        "dtvt" => {
            out.extend([
                spec(
                    "dtvt",
                    Kind::WpJson,
                    "https://fetel.hcmus.edu.vn/wp-json/wp/v2/posts?categories=62,60,201&categories_exclude=64&per_page=10&_fields=date,link,title,content",
                    10,
                    10,
                    true,
                    false,
                ),
                spec(
                    "dtvt",
                    Kind::WpJson,
                    "https://fetel.hcmus.edu.vn/wp-json/wp/v2/posts?categories=59&per_page=5&_fields=date,link,title,content",
                    5,
                    10,
                    true,
                    true,
                ),
            ]);
        }
        "sinh" => {
            out.extend([
                spec(
                    "sinh",
                    Kind::FbbHtml,
                    "https://fbb.hcmus.edu.vn/tin-tu-khoa.html",
                    8,
                    10,
                    false,
                    false,
                ),
                spec(
                    "sinh",
                    Kind::FbbHtml,
                    "https://fbb.hcmus.edu.vn/dao-tao.html",
                    8,
                    10,
                    false,
                    false,
                ),
                spec(
                    "sinh",
                    Kind::FbbHtml,
                    "https://fbb.hcmus.edu.vn/hoc-bong.html",
                    6,
                    10,
                    false,
                    false,
                ),
                spec(
                    "sinh",
                    Kind::FbbHtml,
                    "https://fbb.hcmus.edu.vn/chuong-trinh-trao-doi/khoa-hoc.html",
                    4,
                    10,
                    false,
                    false,
                ),
                spec(
                    "sinh",
                    Kind::FbbHtml,
                    "https://fbb.hcmus.edu.vn/nguoi-hoc.html",
                    5,
                    10,
                    false,
                    true,
                ),
            ]);
        }
        "diachat" => {
            out.extend([
                spec(
                    "diachat",
                    Kind::WpJson,
                    "https://geology.hcmus.edu.vn/wp-json/wp/v2/posts?categories=28,30,35,177&categories_exclude=36,201&per_page=10&_fields=date,link,title,content",
                    10,
                    10,
                    true,
                    false,
                ),
                spec(
                    "diachat",
                    Kind::WpJson,
                    "https://geology.hcmus.edu.vn/wp-json/wp/v2/posts?categories=31&per_page=5&_fields=date,link,title,content",
                    5,
                    10,
                    true,
                    true,
                ),
            ]);
        }
        "moitruong" => {
            out.extend([
                spec(
                    "moitruong",
                    Kind::WpJson,
                    "https://environment.hcmus.edu.vn/wp-json/wp/v2/posts?categories=190,194,188&categories_exclude=192,184,186&per_page=10&_fields=date,link,title,content",
                    10,
                    10,
                    true,
                    false,
                ),
                spec(
                    "moitruong",
                    Kind::WpJson,
                    "https://environment.hcmus.edu.vn/wp-json/wp/v2/posts?categories=196&per_page=5&_fields=date,link,title,content",
                    5,
                    10,
                    true,
                    true,
                ),
            ]);
        }
        "vatlieu" => {
            out.extend([
                spec(
                    "vatlieu",
                    Kind::MstHtml,
                    "https://mst.hcmus.edu.vn/dao-tao-dai-hoc/thong-bao",
                    8,
                    10,
                    true,
                    false,
                ),
                spec(
                    "vatlieu",
                    Kind::MstHtml,
                    "https://mst.hcmus.edu.vn/hoc-bong-viec-lam/hoc-bong",
                    6,
                    10,
                    true,
                    false,
                ),
                spec(
                    "vatlieu",
                    Kind::MstHtml,
                    "https://mst.hcmus.edu.vn/thong-bao",
                    6,
                    10,
                    true,
                    false,
                ),
                spec(
                    "vatlieu",
                    Kind::MstHtml,
                    "https://mst.hcmus.edu.vn/hoc-bong-viec-lam/co-hoi-viec-lam",
                    5,
                    10,
                    false,
                    true,
                ),
            ]);
        }
        "liennganh" => {
            out.extend([
                spec(
                    "liennganh",
                    Kind::WpJson,
                    "https://fis.hcmus.edu.vn/wp-json/wp/v2/posts?categories=265,216,237,89,233&categories_exclude=267,235,239&per_page=10&_fields=date,link,title,content",
                    10,
                    12,
                    true,
                    false,
                ),
                spec(
                    "liennganh",
                    Kind::WpJson,
                    "https://fis.hcmus.edu.vn/wp-json/wp/v2/posts?categories=229&per_page=5&_fields=date,link,title,content",
                    5,
                    12,
                    true,
                    true,
                ),
            ]);
        }
        _ => {}
    }
    out
}

const HTTP_CACHE_LIMIT: usize = 32;
const HTTP_CACHE_BODY_LIMIT: usize = 800_000;

struct HttpCacheEntry {
    etag: Option<String>,
    last_modified: Option<String>,
    body: String,
    stored_at: i64,
}

static HTTP_CACHE: LazyLock<std::sync::Mutex<HashMap<String, HttpCacheEntry>>> =
    LazyLock::new(Default::default);
static HTTP_CACHE_SEQ: AtomicI64 = AtomicI64::new(1);

/// Decodes a response body with optional gzip decompression while enforcing `limit`.
pub(super) fn decode_response_body(
    reader: impl Read,
    is_gzip: bool,
    limit: usize,
) -> Option<String> {
    let mut buf = Vec::new();
    if is_gzip {
        let decoder = GzDecoder::new(reader.take(limit as u64 + 1));
        decoder.take(limit as u64 + 1).read_to_end(&mut buf).ok()?;
    } else {
        reader.take(limit as u64 + 1).read_to_end(&mut buf).ok()?;
    }
    if buf.len() > limit {
        return None;
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

pub(super) fn http_cache_lookup(url: &str) -> Option<(Option<String>, Option<String>, String)> {
    let cache = HTTP_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache
        .get(url)
        .map(|e| (e.etag.clone(), e.last_modified.clone(), e.body.clone()))
}

pub(super) fn http_cache_store(
    url: &str,
    etag: Option<String>,
    last_modified: Option<String>,
    body: String,
) {
    let mut cache = HTTP_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if !cache.contains_key(url)
        && cache.len() >= HTTP_CACHE_LIMIT
        && let Some(oldest_key) = cache
            .iter()
            .min_by_key(|(_, entry)| entry.stored_at)
            .map(|(k, _)| k.clone())
    {
        cache.remove(&oldest_key);
    }
    cache.insert(
        url.to_owned(),
        HttpCacheEntry {
            etag,
            last_modified,
            body,
            stored_at: HTTP_CACHE_SEQ.fetch_add(1, Ordering::Relaxed),
        },
    );
}

#[cfg(all(test, not(lumus_mobile)))]
pub(super) fn clear_http_cache() {
    HTTP_CACHE.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub(super) fn get_body(
    url: &str,
    timeout_secs: u64,
    limit: usize,
    accept: &str,
) -> Option<(u16, String)> {
    get_body_with_cache(url, timeout_secs, limit, accept, false)
}

fn get_body_with_cache(
    url: &str,
    timeout_secs: u64,
    limit: usize,
    accept: &str,
    use_cache: bool,
) -> Option<(u16, String)> {
    #[cfg(all(test, not(lumus_mobile)))]
    if let Some(hit) = evaluation::response(url, limit) {
        return hit;
    }
    let client = crate::client_with_timeout(Duration::from_secs(timeout_secs)).ok()?;
    let mut current = school_link(url)?;
    for hop in 0..=1 {
        let parsed = Url::parse(&current).ok()?;
        let mut req = client
            .get(parsed.clone())
            .header(reqwest::header::ACCEPT, accept)
            .header(reqwest::header::ACCEPT_ENCODING, "gzip");
        let cached = use_cache.then(|| http_cache_lookup(&current)).flatten();
        if let Some((ref etag, ref last_modified, _)) = cached {
            if let Some(etag) = etag {
                req = req.header(reqwest::header::IF_NONE_MATCH, etag);
            }
            if let Some(lm) = last_modified {
                req = req.header(reqwest::header::IF_MODIFIED_SINCE, lm);
            }
        }
        let response = req.send().ok()?;
        let code = response.status().as_u16();
        if matches!(code, 301 | 302 | 307 | 308) && hop == 0 {
            let loc = response
                .headers()
                .get(reqwest::header::LOCATION)?
                .to_str()
                .ok()?;
            let next = parsed.join(loc).ok()?;
            current = school_link(next.as_str())?;
            continue;
        }
        if code == 304 {
            return cached.map(|(_, _, body)| (200, body));
        }
        if code == 404 || code == 400 {
            return Some((code, String::new()));
        }
        if !response.status().is_success() {
            return None;
        }
        let header_val = |name| {
            response
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let etag = header_val(reqwest::header::ETAG);
        let last_modified = header_val(reqwest::header::LAST_MODIFIED);
        let is_gzip = response
            .headers()
            .get(reqwest::header::CONTENT_ENCODING)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.to_ascii_lowercase().contains("gzip"));
        let body = decode_response_body(response, is_gzip, limit)?;
        if use_cache
            && body.len() <= HTTP_CACHE_BODY_LIMIT
            && (etag.is_some() || last_modified.is_some())
        {
            http_cache_store(&current, etag, last_modified, body.clone());
        }
        return Some((code, body));
    }
    None
}

fn parse_iso_date(raw: &str) -> Option<NaiveDate> {
    let head = raw.trim().get(..10)?;
    NaiveDate::parse_from_str(head, "%Y-%m-%d").ok()
}

fn parse_dmy_date(raw: &str) -> Option<NaiveDate> {
    let clean = raw.trim();
    NaiveDate::parse_from_str(clean, "%d/%m/%Y")
        .or_else(|_| NaiveDate::parse_from_str(clean, "%d-%m-%Y"))
        .ok()
}

pub(super) fn extract_date_from_html(raw: &str) -> Option<NaiveDate> {
    static ISO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(202[3-9]-[01]\d-[0-3]\d)\b").unwrap());
    static DMY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b([0-3]?\d)[/-]([01]?\d)[/-](202[3-9])\b").unwrap());
    if let Some(c) = ISO.captures(raw)
        && let Some(d) = parse_iso_date(&c[1])
    {
        return Some(d);
    }
    DMY.captures(raw).and_then(|c| {
        let day: u32 = c[1].parse().ok()?;
        let month: u32 = c[2].parse().ok()?;
        let year: i32 = c[3].parse().ok()?;
        NaiveDate::from_ymd_opt(year, month, day)
    })
}

fn apply_topic(tags: &str, force_jobs: bool) -> &'static str {
    let base = topic(tags);
    if force_jobs && !matches!(base, "Học phí & học bổng" | "Tốt nghiệp") {
        TOPICS[5]
    } else {
        base
    }
}

#[allow(clippy::too_many_arguments)]
fn make_post(
    origin: &str,
    title: String,
    link: String,
    date: NaiveDate,
    body: String,
    source: String,
    files: String,
    extra_tags: &str,
    fetched: i64,
    force_jobs: bool,
) -> Post {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let w = words(&title);
    let mut tags = w.clone();
    if !extra_tags.is_empty() {
        tags.push(' ');
        tags.push_str(&words(extra_tags));
    }
    let mut post = Post {
        title,
        link,
        date,
        topic: apply_topic(&tags, force_jobs),
        words: w,
        tags,
        body,
        source,
        complete: false,
        files,
        fetched,
        origin: origin.to_owned(),
    };
    if !post.body.is_empty() && !force_jobs {
        post.classify();
    }
    post
}

pub(super) fn parse_rss(xml: &str, origin: &str, force_jobs: bool) -> Result<Vec<Post>> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| INVALID)?;
    let channel = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name("channel"))
        .ok_or(INVALID)?;
    let mut posts = Vec::new();
    for item in channel.children().filter(|n| n.has_tag_name("item")) {
        let field = |tag: &str| {
            item.children()
                .find(|n| n.has_tag_name(tag))?
                .text()
                .map(str::trim)
        };
        let Some(raw_title) = field("title")
            .map(unescape_html)
            .filter(|s| !s.trim().is_empty())
        else {
            continue;
        };
        let Some(link) = field("link").and_then(school_link) else {
            continue;
        };
        let Some(pub_raw) = field("pubDate") else {
            continue;
        };
        let date = if let Ok(dt) = chrono::DateTime::parse_from_rfc2822(pub_raw) {
            dt.with_timezone(&Local).date_naive()
        } else if let Some(d) = chrono::DateTime::parse_from_rfc3339(pub_raw)
            .ok()
            .map(|dt| dt.with_timezone(&Local).date_naive())
            .or_else(|| parse_iso_date(pub_raw))
        {
            d
        } else {
            continue;
        };
        let encoded = item
            .children()
            .find(|n| n.tag_name().name() == "encoded")
            .and_then(|n| n.text())
            .unwrap_or_default();
        let desc = field("description").unwrap_or_default();
        let snippet = if encoded.len() > desc.len() {
            encoded
        } else {
            desc
        };
        let (files, body) = extract_article_parts(snippet);
        let inline_source = clean_source(snippet);
        let full_inline = inline_source.chars().count() >= 120;
        let cats: Vec<_> = item
            .children()
            .filter(|n| n.has_tag_name("category"))
            .filter_map(|n| n.text())
            .collect();
        posts.push(make_post(
            origin,
            raw_title,
            link,
            date,
            body,
            if full_inline {
                inline_source
            } else {
                String::new()
            },
            files,
            &cats.join(" "),
            if full_inline {
                Local::now().timestamp()
            } else {
                0
            },
            force_jobs,
        ));
    }
    if posts.is_empty() && channel.children().any(|n| n.has_tag_name("item")) {
        return Err(INVALID);
    }
    Ok(posts)
}

pub(super) fn parse_wp_json_with_cursor(
    json_str: &str,
    origin: &str,
    force_jobs: bool,
) -> Result<(Vec<Post>, Option<String>, usize)> {
    let val: serde_json::Value = serde_json::from_str(json_str).map_err(|_| INVALID)?;
    let arr = val.as_array().ok_or(INVALID)?;
    let raw_len = arr.len();
    let now = Local::now().timestamp();
    let mut posts = Vec::new();
    let mut oldest_ts: Option<String> = None;
    for item in arr {
        if let Some(raw_date) = item["date"].as_str()
            && parse_iso_date(raw_date).is_some()
            && raw_date.len() >= 19
            && raw_date
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | ':' | '+' | 'T' | 'Z'))
            && oldest_ts.as_deref().is_none_or(|cur| raw_date < cur)
        {
            oldest_ts = Some(raw_date.to_owned());
        }
        let Some(link) = item["link"].as_str().and_then(school_link) else {
            continue;
        };
        if origin == "ctda" && Url::parse(&link).is_ok_and(|u| u.path().starts_with("/en/")) {
            continue;
        }
        let raw_title = item["title"]["rendered"].as_str().unwrap_or_default();
        let title = plain(raw_title);
        if title.trim().is_empty() {
            continue;
        }
        let Some(date) = item["date"].as_str().and_then(parse_iso_date) else {
            continue;
        };
        let rendered = item["content"]["rendered"].as_str().unwrap_or_default();
        let (files, body) = extract_article_parts(rendered);
        let source = clean_source(rendered);
        let complete = whole(&source);
        let mut post = make_post(
            origin,
            title,
            link,
            date,
            body,
            source,
            files,
            "",
            if rendered.is_empty() { 0 } else { now },
            force_jobs,
        );
        post.complete = complete;
        posts.push(post);
    }
    Ok((posts, oldest_ts, raw_len))
}

#[allow(dead_code)]
pub(super) fn parse_wp_json(json_str: &str, origin: &str, force_jobs: bool) -> Result<Vec<Post>> {
    Ok(parse_wp_json_with_cursor(json_str, origin, force_jobs)?.0)
}

pub(super) fn parse_ctsv_json_with_cursor(json_str: &str) -> Result<(Vec<Post>, u32, usize)> {
    let val: serde_json::Value = serde_json::from_str(json_str).map_err(|_| INVALID)?;
    let arr = val["data"].as_array().ok_or(INVALID)?;
    let raw_len = arr.len();
    let total_pages = val["meta"]["totalPages"].as_u64().unwrap_or(1) as u32;
    let now = Local::now().timestamp();
    let mut posts = Vec::new();
    for item in arr {
        // 10 = Học bổng sau đại học
        if item["categoryId"].as_i64() == Some(10) {
            continue;
        }
        let Some(slug) = item["slug"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(link) = school_link(&format!("https://ctsv.hcmus.edu.vn/news/{slug}")) else {
            continue;
        };
        let title = unescape_html(item["title"].as_str().unwrap_or_default());
        if title.trim().is_empty() {
            continue;
        }
        let Some(date) = item["createdAt"]
            .as_str()
            .or_else(|| item["updatedAt"].as_str())
            .and_then(parse_iso_date)
        else {
            continue;
        };
        let att_names: Vec<_> = item["attachments"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a["fileName"].as_str())
            .collect();
        let files = words(&att_names.join(" "));
        let content_html = item["content"].as_str().unwrap_or_default();
        let text_body = words(&plain(content_html));
        let body: String = if files.is_empty() {
            text_body
        } else {
            format!("{files} {text_body}")
        }
        .chars()
        .take(BODY_LIMIT)
        .collect();
        let source = clean_source(content_html);
        let cat = item["category"]["name"].as_str().unwrap_or_default();
        let complete = whole(&source);
        let mut post = make_post(
            "ctsv", title, link, date, body, source, files, cat, now, false,
        );
        post.complete = complete;
        posts.push(post);
    }
    Ok((posts, total_pages, raw_len))
}

#[allow(dead_code)]
pub(super) fn parse_ctsv_json(json_str: &str) -> Result<Vec<Post>> {
    Ok(parse_ctsv_json_with_cursor(json_str)?.0)
}

pub(super) fn parse_chem_json_with_cursor(
    json_str: &str,
    force_jobs: bool,
) -> Result<(Vec<Post>, Option<u64>, usize)> {
    let val: serde_json::Value = serde_json::from_str(json_str).map_err(|_| INVALID)?;
    let arr = val.as_array().ok_or(INVALID)?;
    let raw_len = arr.len();
    let mut posts = Vec::new();
    let mut min_id: Option<u64> = None;
    for item in arr {
        let Some(id) = item["id"].as_u64() else {
            continue;
        };
        min_id = Some(min_id.map_or(id, |cur| cur.min(id)));
        let slug = item["blogPostSlug"].as_str().unwrap_or_default();
        let raw_url = if slug.is_empty() {
            format!("https://chemistry.hcmus.edu.vn/blog-post/{id}")
        } else {
            format!("https://chemistry.hcmus.edu.vn/blog-post/{id}/{slug}")
        };
        let Some(link) = school_link(&raw_url) else {
            continue;
        };
        let title = unescape_html(item["blogPostTitleVi"].as_str().unwrap_or_default());
        if title.trim().is_empty() {
            continue;
        }
        let Some(date) = item["timeToPublish"]
            .as_str()
            .or_else(|| item["createdTime"].as_str())
            .and_then(parse_iso_date)
        else {
            continue;
        };
        let desc = item["blogPostDescriptionVi"].as_str().unwrap_or_default();
        posts.push(make_post(
            "hoa",
            title,
            link,
            date,
            words(&plain(desc)),
            String::new(),
            String::new(),
            "",
            0,
            force_jobs,
        ));
    }
    Ok((posts, min_id, raw_len))
}

#[allow(dead_code)]
pub(super) fn parse_chem_json(json_str: &str, force_jobs: bool) -> Result<Vec<Post>> {
    Ok(parse_chem_json_with_cursor(json_str, force_jobs)?.0)
}

pub(super) fn parse_phys_json_with_cursor(
    json_str: &str,
    force_jobs: bool,
) -> Result<(Vec<Post>, bool, usize)> {
    let val: serde_json::Value = serde_json::from_str(json_str).map_err(|_| INVALID)?;
    let arr = val["items"].as_array().ok_or(INVALID)?;
    let raw_len = arr.len();
    let has_more = val["hasMore"].as_bool().unwrap_or(false);
    let mut posts = Vec::new();
    for item in arr {
        let Some(slug) = item["slug"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(link) = school_link(&format!("https://phys.hcmus.edu.vn/vi/tin-tuc/{slug}"))
        else {
            continue;
        };
        let title = item["title"]["vi"]
            .as_str()
            .or_else(|| item["title"]["en"].as_str())
            .map(unescape_html)
            .unwrap_or_default();
        if title.trim().is_empty() {
            continue;
        }
        let Some(date) = item["publishedAt"].as_str().and_then(parse_iso_date) else {
            continue;
        };
        let excerpt = item["excerpt"]["vi"]
            .as_str()
            .or_else(|| item["excerpt"]["en"].as_str())
            .unwrap_or_default();
        posts.push(make_post(
            "vatly",
            title,
            link,
            date,
            words(&plain(excerpt)),
            String::new(),
            String::new(),
            "",
            0,
            force_jobs,
        ));
    }
    Ok((posts, has_more, raw_len))
}

#[allow(dead_code)]
pub(super) fn parse_phys_json(json_str: &str, force_jobs: bool) -> Result<Vec<Post>> {
    Ok(parse_phys_json_with_cursor(json_str, force_jobs)?.0)
}

pub(super) fn parse_html_list(html: &str, spec: SourceSpec) -> Vec<(Post, bool)> {
    let fallback_date = Local::now().date_naive();
    match spec.kind {
        Kind::FitHtml => parse_fit_html(html, spec, fallback_date),
        Kind::FbbHtml => parse_fbb_html(html, spec, fallback_date),
        Kind::MstHtml => parse_mst_html(html, spec, fallback_date),
        Kind::VlhnHtml => parse_vlhn_html(html, spec, fallback_date),
        Kind::OceanHtml => parse_ocean_html(html, spec, fallback_date),
        _ => Vec::new(),
    }
}

fn parse_fit_html(html: &str, spec: SourceSpec, fallback: NaiveDate) -> Vec<(Post, bool)> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)<a\b[^>]*href=["']([^"']*/tin-tuc/d/[^"']+)["'][^>]*>(.*?)</a>"#)
            .unwrap()
    });
    static DATE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(\d{1,2}/\d{1,2}/20\d\d)").unwrap());
    static EXCERPT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<p\b[^>]*>(.*?)</p>").unwrap());
    let base = Url::parse("https://www.fit.hcmus.edu.vn/").unwrap();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for chunk in html.split("class=\"post-content\"").skip(1) {
        let block = chunk
            .split("class=\"post-content\"")
            .next()
            .unwrap_or(chunk);
        let Some(cap) = LINK.captures(block) else {
            continue;
        };
        let Ok(joined) = base.join(&unescape_html(&cap[1])) else {
            continue;
        };
        let Some(link) = school_link(joined.as_str()) else {
            continue;
        };
        if !seen.insert(link.clone()) {
            continue;
        }
        let title = plain(&cap[2]);
        if title.trim().is_empty() {
            continue;
        }
        // The excerpt may name other days, such as when a programme starts.
        let stamp = block.split_once("post-date").map_or(block, |(_, s)| s);
        let date = DATE
            .captures(stamp)
            .and_then(|c| parse_dmy_date(&c[1]))
            .filter(|d| *d <= fallback);
        let raw_exc = EXCERPT
            .captures(block)
            .map_or_else(String::new, |c| plain(&c[1]));
        let clean_exc: String = raw_exc.split_whitespace().collect::<Vec<_>>().join(" ");
        let body = words(&clean_exc);
        let skip_detail = spec.force_jobs && clean_exc.chars().count() >= 80;
        out.push((
            make_post(
                spec.origin,
                title,
                link,
                date.unwrap_or(fallback),
                body,
                if skip_detail {
                    clean_exc
                } else {
                    String::new()
                },
                String::new(),
                "",
                if skip_detail {
                    Local::now().timestamp()
                } else {
                    0
                },
                spec.force_jobs,
            ),
            date.is_some(),
        ));
    }
    out
}

fn parse_fbb_html(html: &str, spec: SourceSpec, fallback: NaiveDate) -> Vec<(Post, bool)> {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)<div\s+class=["']dstitle["'][^>]*>\s*<h\d[^>]*>\s*<a\b[^>]*href=["']([^"']+)["'][^>]*>(.*?)</a>"#).unwrap()
    });
    static VDATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?is)<div\s+class=["']vdateall["'][^>]*>\s*<span[^>]*>\s*(\d{1,2}/\d{1,2}/20\d\d)"#,
        )
        .unwrap()
    });
    let base = Url::parse("https://fbb.hcmus.edu.vn/").unwrap();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut last = 0;
    for m in TITLE.captures_iter(html) {
        let title = m.get(0).unwrap();
        // The date stands anywhere between the previous title and this one.
        let window = &html[std::mem::replace(&mut last, title.end())..title.start()];
        let Ok(joined) = base.join(&unescape_html(&m[1])) else {
            continue;
        };
        let Some(link) = school_link(joined.as_str()) else {
            continue;
        };
        if !seen.insert(link.clone()) {
            continue;
        }
        let title = plain(&m[2]);
        if title.trim().is_empty() {
            continue;
        }
        let date = VDATE
            .captures_iter(window)
            .last()
            .and_then(|c| parse_dmy_date(&c[1]));
        out.push((
            make_post(
                spec.origin,
                title,
                link,
                date.unwrap_or(fallback),
                String::new(),
                String::new(),
                String::new(),
                "",
                0,
                spec.force_jobs,
            ),
            date.is_some(),
        ));
    }
    out
}

fn parse_mst_html(html: &str, spec: SourceSpec, fallback: NaiveDate) -> Vec<(Post, bool)> {
    static HREF: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?is)<a\b[^>]*href=["']([^"']+\.html)["']"#).unwrap());
    static TTL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?is)class=["']news-ttl["'][^>]*>(.*?)</h\d>"#).unwrap());
    static DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)class=["']b02_main_date["'][^>]*>\s*(\d{1,2}/\d{1,2}/20\d\d)"#).unwrap()
    });
    let base = Url::parse("https://mst.hcmus.edu.vn/").unwrap();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for chunk in html.split("class=\"news-item\"").skip(1) {
        let block = chunk.split("class=\"news-item\"").next().unwrap_or(chunk);
        let Some(ttl) = TTL.captures(block) else {
            continue;
        };
        let Some(hcap) = HREF.captures(block) else {
            continue;
        };
        let Ok(joined) = base.join(&unescape_html(&hcap[1])) else {
            continue;
        };
        let Some(link) = school_link(joined.as_str()) else {
            continue;
        };
        if !seen.insert(link.clone()) {
            continue;
        }
        let title = plain(&ttl[1]);
        if title.trim().is_empty() {
            continue;
        }
        let date = DATE.captures(block).and_then(|c| parse_dmy_date(&c[1]));
        out.push((
            make_post(
                spec.origin,
                title,
                link,
                date.unwrap_or(fallback),
                String::new(),
                String::new(),
                String::new(),
                "",
                0,
                spec.force_jobs,
            ),
            date.is_some(),
        ));
    }
    out
}

fn parse_vlhn_html(html: &str, spec: SourceSpec, fallback: NaiveDate) -> Vec<(Post, bool)> {
    static ITEM: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)<a\b[^>]*href=["'](/thong-bao/(?:thong-bao-giao-vu|bang-tin-bo-mon)/\d+-[^"']+\.html)["'][^>]*>(.*?)</a>"#).unwrap()
    });
    static TAIL_DATE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\((\d{1,2}-\d{1,2}-20\d\d)\)\s*$").unwrap());
    let base = Url::parse("https://vlhn-hcmus.com/").unwrap();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for cap in ITEM.captures_iter(html) {
        let Ok(joined) = base.join(&unescape_html(&cap[1])) else {
            continue;
        };
        let Some(link) = school_link(joined.as_str()) else {
            continue;
        };
        if !seen.insert(link.clone()) {
            continue;
        }
        let raw_title = plain(&cap[2]);
        let date = TAIL_DATE
            .captures(raw_title.trim())
            .and_then(|c| parse_dmy_date(&c[1]));
        let title = TAIL_DATE.replace(raw_title.trim(), "").into_owned();
        if title.trim().is_empty() {
            continue;
        }
        out.push((
            make_post(
                spec.origin,
                title,
                link,
                date.unwrap_or(fallback),
                String::new(),
                String::new(),
                String::new(),
                "",
                0,
                spec.force_jobs,
            ),
            date.is_some(),
        ));
    }
    out
}

fn parse_ocean_html(html: &str, spec: SourceSpec, fallback: NaiveDate) -> Vec<(Post, bool)> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)<a\b[^>]*href=["'](https://oceanology\.hcmus\.edu\.vn/[^"']+)["'][^>]*>(.*?)</a>"#).unwrap()
    });
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for cap in LINK.captures_iter(html) {
        let Some(link) = school_link(&unescape_html(&cap[1])) else {
            continue;
        };
        if link.contains("/category/") || !seen.insert(link.clone()) {
            continue;
        }
        let title = plain(&cap[2]);
        if title.trim().chars().count() < 16 {
            continue;
        }
        out.push((
            make_post(
                spec.origin,
                title,
                link,
                fallback,
                String::new(),
                String::new(),
                String::new(),
                "",
                0,
                spec.force_jobs,
            ),
            false,
        ));
    }
    out
}

pub(super) fn extract_article_parts(html: &str) -> (String, String) {
    let article = extract_content(html);
    let mut files = Vec::new();
    for rest in article.split("href=").skip(1) {
        let q = rest.as_bytes().first().copied();
        let raw = if matches!(q, Some(b'"' | b'\'')) {
            let delim = q.unwrap() as char;
            rest[1..].split(delim).next().unwrap_or_default()
        } else {
            rest.split_whitespace().next().unwrap_or_default()
        };
        let clean_path = raw.split(['?', '#']).next().unwrap_or_default();
        let name = clean_path.rsplit('/').next().unwrap_or_default();
        if let Some((_, ext)) = name.rsplit_once('.')
            && FILES.contains(&ext.to_ascii_lowercase().as_str())
        {
            files.push(
                percent_encoding::percent_decode_str(name)
                    .decode_utf8_lossy()
                    .into_owned(),
            );
        }
    }
    let files = words(&files.join(" "));
    let body_text = plain(article);
    let body = if files.is_empty() {
        words(&body_text)
    } else {
        words(&format!("{files} {body_text}"))
    }
    .chars()
    .take(BODY_LIMIT)
    .collect();
    (files, body)
}

static BREAK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)<br\s*/?>|</?(?:p|div|ul|ol|table|tr|h[1-6]|blockquote|section)\b[^>]*>|</li>")
        .unwrap()
});
static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<li\b[^>]*>").unwrap());

// Keeps the article's own lines. A list item starts with a tab, and a table row is one line
// with CELL between its cells and LINE where a cell breaks. All of these are white space, so
// `Post::text` still reads the same words the parsers always got.
pub(super) fn clean_source(html: &str) -> String {
    let html = tables(extract_content(html));
    let html = ITEM.replace_all(&html, "\u{1}\u{2}");
    let text = plain(&BREAK.replace_all(&html, "\u{1}"));
    let mut out = String::new();
    let mut item = false;
    for line in text.split('\u{1}') {
        if line.contains('\u{3}') {
            out.push_str(if out.is_empty() { "" } else { "\n" });
            for (i, cell) in line.split('\u{3}').enumerate() {
                if i > 0 {
                    out.push(CELL);
                }
                if matches!(cell.trim_matches(' '), "\u{5}" | "\u{6}") {
                    out.push(if cell.contains('\u{5}') {
                        BESIDE
                    } else {
                        ABOVE
                    });
                    continue;
                }
                for (i, line) in cell.split('\u{4}').enumerate() {
                    if i > 0 && !out.ends_with(LINE) {
                        out.push(LINE);
                    }
                    push_line(&mut out, line, &mut item);
                }
            }
            continue;
        }
        let start = out.len();
        if start > 0 {
            out.push('\n');
        }
        if !push_line(&mut out, line, &mut item) {
            out.truncate(start);
        }
    }
    out.chars().take(BODY_LIMIT).collect()
}

fn push_line(out: &mut String, line: &str, item: &mut bool) -> bool {
    *item |= line.starts_with('\u{2}');
    let words: Vec<_> = line
        .split(|c: char| c.is_whitespace() || c == '\u{2}')
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return false;
    }
    if std::mem::take(item) {
        out.push('\t');
    }
    out.push_str(&words.join(" "));
    true
}

pub(super) const CELL: char = '\u{B}';
pub(super) const LINE: char = '\u{C}';
// A place taken by the cell on its left, or by the one above.
pub(super) const BESIDE: char = '\u{2029}';
pub(super) const ABOVE: char = '\u{2028}';

// Marks the rows and cells of every table that really is one. A single row or column only
// lays out a page, such as the signature under a notice, and is left as it was.
fn tables(html: &str) -> String {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)<(/?)(table|tr|td|th)\b([^>]*)>").unwrap());
    static SPAN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)\b(col|row)span\s*=\s*["']?(\d+)"#).unwrap());
    let mut out = String::with_capacity(html.len());
    let mut depth = 0;
    let (mut start, mut at, mut inside) = (0, 0, false);
    // A cell's text with the columns and rows it covers.
    let mut rows: Vec<Vec<(String, usize, usize)>> = Vec::new();
    let mut caption = String::new();
    for tag in TAG.captures_iter(html) {
        let all = tag.get(0).unwrap();
        let closing = !tag[1].is_empty();
        let name = tag[2].to_ascii_lowercase();
        // A table within a cell is only text there.
        let own = depth == usize::from(name != "table" || closing);
        if own && depth == 1 {
            let text = &html[at..all.start()];
            match rows.last_mut().and_then(|r| r.last_mut()) {
                Some(cell) if inside => cell.0.push_str(text),
                _ => caption.push_str(text),
            }
            inside = false;
        }
        match (name.as_str(), closing) {
            ("table", false) => {
                if depth == 0 {
                    out.push_str(&html[at..all.start()]);
                    start = all.start();
                    rows.clear();
                    caption.clear();
                }
                depth += 1;
            }
            ("table", true) if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    match grid(&rows) {
                        Some(rows) => out.extend(["\u{1}", &caption, &rows]),
                        None => out.push_str(&html[start..all.end()]),
                    }
                }
            }
            ("tr", false) if own => rows.push(Vec::new()),
            ("td" | "th", false) if own => {
                if rows.is_empty() {
                    rows.push(Vec::new());
                }
                let (mut wide, mut tall) = (1, 1);
                for span in SPAN.captures_iter(&tag[3]) {
                    let n = span[2].parse().unwrap_or(1).clamp(1, 50);
                    *(if span[1].eq_ignore_ascii_case("col") {
                        &mut wide
                    } else {
                        &mut tall
                    }) = n;
                }
                rows.last_mut().unwrap().push((String::new(), wide, tall));
                inside = true;
            }
            _ => {}
        }
        if own {
            at = all.end();
        }
    }
    // A page cut off inside a table keeps its plain text.
    out.push_str(&html[if depth > 0 { start } else { at }..]);
    out
}

fn grid(rows: &[Vec<(String, usize, usize)>]) -> Option<String> {
    let mut lines: Vec<Vec<String>> = Vec::new();
    // For each column, how many more rows the cell above still covers.
    let mut covered: Vec<usize> = Vec::new();
    for row in rows {
        let mut line = Vec::new();
        let mut cells = row.iter();
        loop {
            let column = line.len();
            if covered.get(column).is_some_and(|n| *n > 0) {
                covered[column] -= 1;
                line.push("\u{6}".to_owned());
                continue;
            }
            let Some((text, wide, tall)) = cells.next() else {
                break;
            };
            let text = ITEM.replace_all(text, "\u{4}\u{2}");
            line.push(BREAK.replace_all(&text, "\u{4}").into_owned());
            line.extend((1..*wide).map(|_| "\u{5}".to_owned()));
            covered.resize(covered.len().max(line.len()), 0);
            covered[column..line.len()].fill(tall - 1);
        }
        let empty = |cell: &String| {
            plain(cell)
                .trim_matches(|c: char| c.is_whitespace() || c.is_control())
                .is_empty()
        };
        if !line.iter().all(empty) {
            lines.push(line);
        }
    }
    let columns = lines.iter().map(Vec::len).max().unwrap_or(0);
    if lines.len() < 2 || columns < 2 {
        return None;
    }
    let mut out = String::from("\u{1}");
    for mut line in lines {
        line.resize(columns, String::new());
        out.push_str(&line.join("\u{3}"));
        out.push('\u{1}');
    }
    Some(out)
}

const BATCH_TARGET: usize = 20;
const BATCH_MAX: usize = 24;
const MAX_SOURCE_DEPTH: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SourceCursor {
    Initial,
    BeforeTimestamp(String),
    LessThanId(u64),
    CtsvPage { next_page: u32, total_pages: u32 },
    PhysPage { next_page: u32 },
    HtmlPage(u32),
    HtmlOffset(u32),
    Exhausted,
}

#[derive(Clone, Debug)]
struct SourceState {
    cursor: SourceCursor,
    oldest_date: Option<NaiveDate>,
    depth: u32,
}

#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct FeedCursor {
    sources: BTreeMap<&'static str, SourceState>,
    buffered: Vec<Post>,
    seen: BTreeSet<String>,
    central_seen: Vec<(String, NaiveDate)>,
}

impl FeedCursor {
    pub(super) fn is_exhausted(&self) -> bool {
        self.buffered.is_empty()
            && self
                .sources
                .values()
                .all(|s| matches!(s.cursor, SourceCursor::Exhausted))
    }

    pub(super) fn buffered(&self) -> &[Post] {
        &self.buffered
    }

    #[allow(dead_code)]
    pub(super) fn exhausted() -> Self {
        Self::default()
    }

    #[cfg(all(test, not(lumus_mobile)))]
    pub(super) fn has_more_for_test() -> Self {
        let mut sources = BTreeMap::new();
        sources.insert(
            "https://test.hcmus.edu.vn/",
            SourceState {
                cursor: SourceCursor::HtmlPage(2),
                oldest_date: None,
                depth: 1,
            },
        );
        Self {
            sources,
            ..Self::default()
        }
    }

    #[cfg(all(test, not(lumus_mobile)))]
    pub(super) fn with_buffered_for_test(buffered: Vec<Post>) -> Self {
        Self {
            buffered,
            ..Self::default()
        }
    }
}

pub(super) fn source_url_for(spec: SourceSpec, cursor: &SourceCursor) -> Option<String> {
    Some(match cursor {
        SourceCursor::Exhausted => return None,
        SourceCursor::Initial => match spec.kind {
            Kind::CtsvJson => format!("{}?page=1&limit={}", spec.url, spec.limit),
            Kind::PhysJson => format!("{}&page=1", spec.url),
            _ => spec.url.to_owned(),
        },
        SourceCursor::BeforeTimestamp(ts) => {
            let encoded = ts.replace('+', "%2B");
            format!("{}&before={encoded}", spec.url)
        }
        SourceCursor::LessThanId(id) => format!("{}&id.lessThan={id}", spec.url),
        SourceCursor::CtsvPage { next_page, .. } => {
            format!("{}?page={next_page}&limit={}", spec.url, spec.limit)
        }
        SourceCursor::PhysPage { next_page } => format!("{}&page={next_page}", spec.url),
        SourceCursor::HtmlPage(p) => format!("{}?page={p}", spec.url),
        SourceCursor::HtmlOffset(off) => format!("{}?start={off}", spec.url),
    })
}

fn fetch_spec_cursor(
    spec: SourceSpec,
    prev: &SourceCursor,
) -> Result<(Vec<(Post, bool)>, SourceCursor)> {
    let Some(url) = source_url_for(spec, prev) else {
        return Ok((vec![], SourceCursor::Exhausted));
    };
    let accept = match spec.kind {
        Kind::WpJson | Kind::CtsvJson | Kind::ChemJson | Kind::PhysJson => "application/json",
        _ => "*/*",
    };
    let limit = if spec.kind == Kind::Rss {
        1_000_000
    } else {
        1_500_000
    };
    let Some((code, body)) = get_body_with_cache(&url, spec.timeout_secs, limit, accept, true)
    else {
        return Err(NETWORK);
    };
    if code == 404
        || (code == 400 && !matches!(prev, SourceCursor::Initial) && spec.kind == Kind::WpJson)
    {
        return Ok((vec![], SourceCursor::Exhausted));
    }
    if code == 400 {
        return Err(NETWORK);
    }
    let (items, next) = match spec.kind {
        Kind::Rss => {
            let mut posts = parse_rss(&body, spec.origin, spec.force_jobs)?;
            if !spec.paginated {
                posts.truncate(spec.limit);
            }
            (
                posts.into_iter().map(|p| (p, true)).collect(),
                SourceCursor::Exhausted,
            )
        }
        Kind::WpJson => {
            let (posts, oldest_ts, raw_len) =
                parse_wp_json_with_cursor(&body, spec.origin, spec.force_jobs)?;
            let next = if !spec.paginated || raw_len < spec.limit {
                SourceCursor::Exhausted
            } else {
                oldest_ts.map_or(SourceCursor::Exhausted, SourceCursor::BeforeTimestamp)
            };
            (posts.into_iter().map(|p| (p, true)).collect(), next)
        }
        Kind::CtsvJson => {
            let (posts, total_pages, raw_len) = parse_ctsv_json_with_cursor(&body)?;
            let cur_page = match prev {
                SourceCursor::CtsvPage { next_page, .. } => *next_page,
                _ => 1,
            };
            let next = if !spec.paginated || raw_len == 0 || cur_page >= total_pages {
                SourceCursor::Exhausted
            } else {
                SourceCursor::CtsvPage {
                    next_page: cur_page + 1,
                    total_pages,
                }
            };
            (posts.into_iter().map(|p| (p, true)).collect(), next)
        }
        Kind::ChemJson => {
            let (posts, min_id, raw_len) = parse_chem_json_with_cursor(&body, spec.force_jobs)?;
            let next = if !spec.paginated || raw_len < spec.limit {
                SourceCursor::Exhausted
            } else {
                min_id.map_or(SourceCursor::Exhausted, SourceCursor::LessThanId)
            };
            (posts.into_iter().map(|p| (p, true)).collect(), next)
        }
        Kind::PhysJson => {
            let (posts, has_more, raw_len) = parse_phys_json_with_cursor(&body, spec.force_jobs)?;
            let cur_page = match prev {
                SourceCursor::PhysPage { next_page } => *next_page,
                _ => 1,
            };
            let next = if !spec.paginated || !has_more || raw_len == 0 {
                SourceCursor::Exhausted
            } else {
                SourceCursor::PhysPage {
                    next_page: cur_page + 1,
                }
            };
            (posts.into_iter().map(|p| (p, true)).collect(), next)
        }
        Kind::FitHtml => {
            let mut items = parse_html_list(&body, spec);
            if !spec.paginated {
                items.truncate(spec.limit);
            }
            let next = if !spec.paginated || items.is_empty() {
                SourceCursor::Exhausted
            } else {
                match prev {
                    SourceCursor::Initial => SourceCursor::HtmlPage(2),
                    SourceCursor::HtmlPage(p) => SourceCursor::HtmlPage(p + 1),
                    _ => SourceCursor::Exhausted,
                }
            };
            (items, next)
        }
        Kind::MstHtml => {
            let mut items = parse_html_list(&body, spec);
            if !spec.paginated {
                items.truncate(spec.limit);
            }
            let next = if !spec.paginated || items.is_empty() {
                SourceCursor::Exhausted
            } else {
                match prev {
                    SourceCursor::Initial => SourceCursor::HtmlOffset(12),
                    SourceCursor::HtmlOffset(off) => SourceCursor::HtmlOffset(off + 12),
                    _ => SourceCursor::Exhausted,
                }
            };
            (items, next)
        }
        _ => {
            let mut items = parse_html_list(&body, spec);
            if !spec.paginated {
                items.truncate(spec.limit);
            }
            (items, SourceCursor::Exhausted)
        }
    };
    let next = if &next == prev {
        SourceCursor::Exhausted
    } else {
        next
    };
    Ok((items, next))
}

fn fetch_chem_detail(link: &str) -> Option<(String, String, String)> {
    let rest = link.strip_prefix("https://chemistry.hcmus.edu.vn/blog-post/")?;
    let id = rest
        .split('/')
        .next()
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))?;
    let (_, raw) = get_body(
        &format!("https://chemistry.hcmus.edu.vn/api/blog-posts/{id}"),
        8,
        1_500_000,
        "application/json",
    )?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let html = val["blogPostContentVi"].as_str()?;
    let (files, body) = extract_article_parts(html);
    let source = clean_source(html);
    (!body.is_empty()).then_some((files, body, source))
}

fn priority(post: &Post) -> u8 {
    let topic_rank = u8::from(post.topic == TOPICS[5]);
    let origin_rank = match post.origin.as_str() {
        "hcmus" => 0,
        "ctsv" | "ktdbcl" => 1,
        "ctda" => 2,
        _ => 3,
    };
    topic_rank * 4 + origin_rank
}

fn horizon(cursor: &FeedCursor) -> Option<NaiveDate> {
    cursor
        .sources
        .values()
        .filter(|s| !matches!(s.cursor, SourceCursor::Exhausted))
        .filter_map(|s| s.oldest_date)
        .max()
}

fn safe_count(cursor: &FeedCursor, h: Option<NaiveDate>) -> usize {
    match h {
        None => cursor.buffered.len(),
        Some(limit) => cursor
            .buffered
            .iter()
            .take_while(|p| p.date >= limit)
            .count(),
    }
}

type SpecFetchResult = Result<(Vec<(Post, bool)>, SourceCursor)>;
type PendingItem = (&'static str, Post, bool);

fn load_known_posts() -> Vec<Post> {
    [
        super::cache_path(),
        platform::data_dir().join("news-front.json"),
    ]
    .into_iter()
    .filter_map(|p| fs::read(p).ok())
    .flat_map(|b| super::unpack(&b))
    .collect()
}

fn latest_cached_post<'a>(known: &'a [Post], link: &str) -> Option<&'a Post> {
    known
        .iter()
        .filter(|k| k.link == link && !k.body.is_empty())
        .max_by_key(|k| k.fetched)
}

fn hydrate_from_cache(post: &mut Post, known: &[Post], now: i64) -> bool {
    if post.fetched > 0 {
        return true;
    }
    if let Some(old) = latest_cached_post(known, &post.link)
        && !old.source.is_empty()
        && old.title == post.title
        && (0..86400).contains(&(now.saturating_sub(old.fetched)))
    {
        post.source.clone_from(&old.source);
        post.complete = old.complete;
        post.body.clone_from(&old.body);
        post.files.clone_from(&old.files);
        post.fetched = old.fetched;
        if post.topic != TOPICS[5] {
            post.classify();
        }
        return true;
    }
    false
}

// Nothing was cut off: not by our limit and not by the site's own "…".
fn whole(source: &str) -> bool {
    let end = source.trim_end_matches(']');
    !source.is_empty()
        && source.chars().count() < BODY_LIMIT
        && !end.ends_with('…')
        && !end.ends_with("...")
}

fn enrich_one(post: &mut Post, date_known: bool, known: &[Post], now: i64) {
    if hydrate_from_cache(post, known, now) {
        return;
    }
    if post.origin == "hoa"
        && post
            .link
            .starts_with("https://chemistry.hcmus.edu.vn/blog-post/")
    {
        if let Some((files, body, source)) = fetch_chem_detail(&post.link) {
            post.files = files;
            post.body = body;
            post.complete = whole(&source);
            post.source = source;
            post.fetched = now;
        }
    } else if let Some((_, html)) =
        get_body(&post.link, 8, 1_500_000, "*/*").filter(|(c, _)| *c == 200)
    {
        if !date_known
            && let Some(d) =
                extract_date_from_html(&html).filter(|d| *d <= Local::now().date_naive())
        {
            post.date = d;
        }
        let (files, body) = extract_article_parts(&html);
        let source = clean_source(&html);
        if !body.is_empty() {
            post.files = files;
            post.body = body;
            post.complete = whole(&source);
            post.source = source;
            post.fetched = now;
        }
    }
    if post.fetched == 0
        && let Some(old) = latest_cached_post(known, &post.link)
    {
        post.source.clone_from(&old.source);
        post.complete = old.complete;
        post.body.clone_from(&old.body);
        post.files.clone_from(&old.files);
        post.fetched = old.fetched;
    }
    if post.topic != TOPICS[5] {
        post.classify();
    }
}

/// Fetches full article details in parallel only for posts lacking a fresh cached body.
fn enrich_posts(posts: &mut Vec<Post>, known: &[Post]) {
    let now = Local::now().timestamp();
    let mut out: Vec<Option<Post>> = posts.drain(..).map(Some).collect();
    let slots: Vec<std::sync::Mutex<Option<(usize, Post)>>> = out
        .iter_mut()
        .enumerate()
        .filter_map(|(idx, slot)| {
            let post = slot.as_mut()?;
            if hydrate_from_cache(post, known, now) {
                None
            } else {
                Some(std::sync::Mutex::new(Some((idx, slot.take()?))))
            }
        })
        .collect();
    if !slots.is_empty() {
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..slots.len().min(10) {
                scope.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(slot) = slots.get(i) else {
                            break;
                        };
                        let (idx, mut post) = slot
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .take()
                            .unwrap();
                        enrich_one(&mut post, true, known, now);
                        *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some((idx, post));
                    }
                });
            }
        });
        for slot in slots {
            if let Some((idx, post)) = slot.into_inner().unwrap_or_else(|e| e.into_inner()) {
                out[idx] = Some(post);
            }
        }
    }
    *posts = out.into_iter().flatten().collect();
}

fn build_preview_posts(results: &[Option<SpecFetchResult>], known: &[Post], now: i64) -> Vec<Post> {
    let mut seen_links = BTreeSet::new();
    let mut central_seen: Vec<(String, NaiveDate)> = Vec::new();
    let mut preview = Vec::new();
    for slot in results {
        let Some(Ok((items, _))) = slot else {
            continue;
        };
        for (raw_post, _) in items {
            let mut post = raw_post.clone();
            hydrate_from_cache(&mut post, known, now);
            if post.fetched == 0 || !seen_links.insert(post.link.clone()) {
                continue;
            }
            if matches!(post.origin.as_str(), "hcmus" | "ctsv") && !post.words.is_empty() {
                if let Some(pos) = preview.iter().position(|existing: &Post| {
                    post.origin == "hcmus"
                        && existing.origin != "hcmus"
                        && existing.words == post.words
                        && (existing.date - post.date).num_days().abs() <= 3
                }) {
                    preview.remove(pos);
                } else if central_seen
                    .iter()
                    .any(|(w, d)| *w == post.words && (*d - post.date).num_days().abs() <= 3)
                {
                    continue;
                }
                central_seen.push((post.words.clone(), post.date));
            }
            preview.push(post);
        }
    }
    preview.sort_by_key(|p| (std::cmp::Reverse(p.date), priority(p)));
    preview.truncate(BATCH_MAX);
    preview
}

fn fetch_round(cursor: &mut FeedCursor, selected: &[SourceSpec], known: &[Post]) -> bool {
    fetch_round_streaming(cursor, selected, known, None)
}

fn fetch_round_streaming(
    cursor: &mut FeedCursor,
    selected: &[SourceSpec],
    known: &[Post],
    mut on_fast: Option<&mut dyn FnMut(Vec<Post>)>,
) -> bool {
    if selected.is_empty() {
        return false;
    }
    let next = AtomicUsize::new(0);
    let mut results: Vec<Option<SpecFetchResult>> = (0..selected.len()).map(|_| None).collect();
    let now = Local::now().timestamp();
    let mut hcmus_done = !selected.iter().any(|s| s.origin == "hcmus");
    let mut ctsv_done = !selected.iter().any(|s| s.origin == "ctsv");
    let mut preview_sent = false;
    let mut received = 0usize;

    let next_ref = &next;
    let sources_ref = &cursor.sources;
    std::thread::scope(|scope| {
        let (tx, rx) = mpsc::channel::<(usize, SpecFetchResult)>();
        let workers = selected.len().min(10);
        for _ in 0..workers {
            let tx = tx.clone();
            scope.spawn(move || {
                loop {
                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                    let Some(&spec) = selected.get(i) else {
                        break;
                    };
                    let prev_cur = sources_ref
                        .get(spec.url)
                        .map(|s| &s.cursor)
                        .unwrap_or(&SourceCursor::Initial);
                    let res = fetch_spec_cursor(spec, prev_cur);
                    let _ = tx.send((i, res));
                }
            });
        }
        drop(tx);
        while let Ok((i, res)) = rx.recv() {
            results[i] = Some(res);
            received += 1;
            match selected[i].origin {
                "hcmus" => hcmus_done = true,
                "ctsv" => ctsv_done = true,
                _ => {}
            }
            if !preview_sent
                && hcmus_done
                && ctsv_done
                && received < selected.len()
                && let Some(cb) = on_fast.as_deref_mut()
            {
                let preview = build_preview_posts(&results, known, now);
                if !preview.is_empty() {
                    cb(preview);
                    preview_sent = true;
                }
            }
        }
    });

    let mut any_ok = false;
    let mut pending: Vec<PendingItem> = Vec::new();
    let mut pending_cursors: Vec<(&'static str, SourceCursor)> = Vec::new();

    for (&spec, slot) in selected.iter().zip(results) {
        let Some(res) = slot else {
            continue;
        };
        match res {
            Ok((items, mut next_cursor)) => {
                any_ok = true;
                let prev_cur = cursor
                    .sources
                    .get(spec.url)
                    .map(|s| &s.cursor)
                    .unwrap_or(&SourceCursor::Initial);
                let mut unseen_for_spec = 0usize;
                for (post, date_known) in items {
                    if !cursor.seen.insert(post.link.clone()) {
                        continue;
                    }
                    if matches!(post.origin.as_str(), "hcmus" | "ctsv") && !post.words.is_empty() {
                        if let Some(pos) = cursor.buffered.iter().position(|existing| {
                            post.origin == "hcmus"
                                && existing.origin != "hcmus"
                                && existing.words == post.words
                                && (existing.date - post.date).num_days().abs() <= 3
                        }) {
                            cursor.buffered.remove(pos);
                        } else if cursor.central_seen.iter().any(|(w, d)| {
                            *w == post.words && (*d - post.date).num_days().abs() <= 3
                        }) {
                            continue;
                        }
                        cursor.central_seen.push((post.words.clone(), post.date));
                    }
                    unseen_for_spec += 1;
                    pending.push((spec.url, post, date_known));
                }
                if matches!(
                    prev_cur,
                    SourceCursor::HtmlPage(_) | SourceCursor::HtmlOffset(_)
                ) && unseen_for_spec == 0
                {
                    next_cursor = SourceCursor::Exhausted;
                }
                pending_cursors.push((spec.url, next_cursor));
            }
            Err(_) => {
                // Non-paginated feeds (such as oceanology) must not stall scroll batches if they fail once.
                if !spec.paginated {
                    pending_cursors.push((spec.url, SourceCursor::Exhausted));
                }
            }
        }
    }

    if !any_ok {
        for (url, next_cursor) in pending_cursors {
            if let Some(state) = cursor.sources.get_mut(url) {
                state.cursor = next_cursor;
            }
        }
        return false;
    }

    let mut pending_opts: Vec<Option<PendingItem>> = Vec::with_capacity(pending.len());
    let mut undated_slots: Vec<std::sync::Mutex<Option<(usize, PendingItem)>>> = Vec::new();
    for (idx, (spec_url, mut post, date_known)) in pending.into_iter().enumerate() {
        hydrate_from_cache(&mut post, known, now);
        if !date_known && post.fetched == 0 {
            pending_opts.push(None);
            undated_slots.push(std::sync::Mutex::new(Some((
                idx,
                (spec_url, post, date_known),
            ))));
        } else {
            pending_opts.push(Some((spec_url, post, date_known)));
        }
    }
    if !undated_slots.is_empty() {
        let enrich_idx = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..undated_slots.len().min(8) {
                scope.spawn(|| {
                    loop {
                        let i = enrich_idx.fetch_add(1, Ordering::Relaxed);
                        let Some(slot) = undated_slots.get(i) else {
                            break;
                        };
                        let (idx, (spec_url, mut post, date_known)) = slot
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .take()
                            .unwrap();
                        enrich_one(&mut post, date_known, known, now);
                        *slot.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some((idx, (spec_url, post, date_known)));
                    }
                });
            }
        });
        for slot in undated_slots {
            if let Some((idx, item)) = slot.into_inner().unwrap_or_else(|e| e.into_inner()) {
                pending_opts[idx] = Some(item);
            }
        }
    }

    let mut min_dates: BTreeMap<&'static str, NaiveDate> = BTreeMap::new();
    for (spec_url, post, _) in pending_opts.into_iter().flatten() {
        min_dates
            .entry(spec_url)
            .and_modify(|d| *d = (*d).min(post.date))
            .or_insert(post.date);
        cursor.buffered.push(post);
    }

    for (url, mut next_cursor) in pending_cursors {
        let state = cursor.sources.entry(url).or_insert(SourceState {
            cursor: SourceCursor::Initial,
            oldest_date: None,
            depth: 0,
        });
        state.depth = state.depth.saturating_add(1);
        if state.depth >= MAX_SOURCE_DEPTH {
            next_cursor = SourceCursor::Exhausted;
        }
        state.cursor = next_cursor;
        if let Some(&d) = min_dates.get(url) {
            state.oldest_date = Some(state.oldest_date.map_or(d, |cur| cur.min(d)));
        }
    }

    cursor
        .buffered
        .sort_by_key(|p| (std::cmp::Reverse(p.date), priority(p)));
    true
}

fn finish_batch(
    mut cursor: FeedCursor,
    specs: &[SourceSpec],
    known: &[Post],
    is_more: bool,
) -> Result<(Vec<Post>, FeedCursor)> {
    let h0 = horizon(&cursor);
    let sc0 = safe_count(&cursor, h0);
    let max_rounds = if is_more {
        2
    } else if sc0 < 10 && h0.is_some() {
        1
    } else {
        0
    };

    for round in 0..max_rounds {
        let h = horizon(&cursor);
        let sc = safe_count(&cursor, h);
        if sc >= BATCH_TARGET || h.is_none() {
            break;
        }
        for state in cursor.sources.values_mut() {
            if state.depth >= MAX_SOURCE_DEPTH {
                state.cursor = SourceCursor::Exhausted;
            }
        }
        let target_date = if is_more {
            cursor.buffered.get(BATCH_TARGET - 1).map(|p| p.date)
        } else {
            cursor.buffered.get(11).map(|p| p.date)
        };
        let mut selected: Vec<SourceSpec> = specs
            .iter()
            .copied()
            .filter(|spec| {
                cursor.sources.get(spec.url).is_some_and(|s| {
                    !matches!(s.cursor, SourceCursor::Exhausted)
                        && s.depth < MAX_SOURCE_DEPTH
                        && (s.oldest_date.is_none()
                            || target_date.is_none()
                            || s.oldest_date >= target_date)
                })
            })
            .collect();
        if selected.is_empty() {
            let h = horizon(&cursor);
            selected = specs
                .iter()
                .copied()
                .filter(|spec| {
                    cursor.sources.get(spec.url).is_some_and(|s| {
                        !matches!(s.cursor, SourceCursor::Exhausted)
                            && s.depth < MAX_SOURCE_DEPTH
                            && (h.is_none() || s.oldest_date == h)
                    })
                })
                .collect();
        }
        if selected.is_empty() {
            break;
        }
        if !fetch_round(&mut cursor, &selected, known) {
            if is_more && round == 0 && sc == 0 {
                return Err(NETWORK);
            }
            break;
        }
    }

    let h = horizon(&cursor);
    let sc = safe_count(&cursor, h);
    let n = if h.is_none() {
        cursor.buffered.len().min(BATCH_TARGET)
    } else if sc > 0 {
        sc.min(BATCH_MAX)
    } else {
        cursor.buffered.len().min(BATCH_TARGET)
    };
    let mut emitted: Vec<Post> = cursor.buffered.drain(..n).collect();
    enrich_posts(&mut emitted, known);
    emitted.sort_by_key(|p| (std::cmp::Reverse(p.date), priority(p)));
    Ok((emitted, cursor))
}

pub(super) fn fetch_initial_with_preview(
    studies: &Studies,
    mut on_fast: impl FnMut(Vec<Post>),
) -> Result<(Vec<Post>, FeedCursor)> {
    let specs = specs_for(studies);
    let known = load_known_posts();
    let mut cursor = FeedCursor::default();
    for &spec in &specs {
        cursor.sources.insert(
            spec.url,
            SourceState {
                cursor: SourceCursor::Initial,
                oldest_date: None,
                depth: 0,
            },
        );
    }
    if !fetch_round_streaming(&mut cursor, &specs, &known, Some(&mut on_fast)) {
        return Err(NETWORK);
    }
    finish_batch(cursor, &specs, &known, false)
}

pub(super) fn fetch_batch(
    prev: Option<&FeedCursor>,
    studies: &Studies,
) -> Result<(Vec<Post>, FeedCursor)> {
    let Some(prev_cursor) = prev else {
        return fetch_initial_with_preview(studies, |_| {});
    };
    let cursor = prev_cursor.clone();
    if cursor.is_exhausted() {
        return Ok((vec![], cursor));
    }
    let specs = specs_for(studies);
    let known = load_known_posts();
    finish_batch(cursor, &specs, &known, true)
}

#[cfg(all(test, not(lumus_mobile)))]
#[path = "notice_evaluation.rs"]
mod evaluation;

#[test]
fn only_a_whole_feed_article_is_complete() {
    let wp = |text: &str| {
        let feed = serde_json::json!([{
            "date": "2026-12-01T08:00:00",
            "link": "https://hcmus.edu.vn/tin/",
            "title": { "rendered": "Đăng ký học phần" },
            "content": { "rendered": format!("<p>{text}</p>") },
        }]);
        parse_wp_json(&feed.to_string(), "hcmus", false).unwrap()[0].complete
    };
    assert!(wp("Hạn đăng ký ngày 05/12/2026."));
    assert!(!wp("Hạn đăng ký […]") && !wp("Xem tiếp…") && !wp(""));
    assert!(!wp(&"a ".repeat(BODY_LIMIT)));
}

#[test]
fn a_faculty_post_keeps_its_date_behind_many_topic_links() {
    let spec = spec(
        "sinh",
        Kind::FbbHtml,
        "https://fbb.hcmus.edu.vn/tin-tu-khoa.html",
        8,
        10,
        false,
        false,
    );
    let item = |date: &str, topics: usize, slug: &str| {
        format!(
            r#"<div class="vdateall"> <span>{date}</span> </div>{}<div class="dstitle"><h3><a href="https://fbb.hcmus.edu.vn/{slug}.html">Tin {slug}</a></h3></div>"#,
            r#"<a href="https://fbb.hcmus.edu.vn/chu-de.html">Chủ đề của bài viết</a>"#
                .repeat(topics)
        )
    };
    let html = item("14/10/2026", 20, "a") + &item("12/10/2026", 0, "b");
    let day = |d| NaiveDate::from_ymd_opt(2026, 10, d).unwrap();
    let dates: Vec<_> = parse_fbb_html(&html, spec, day(1))
        .into_iter()
        .map(|(p, _)| p.date)
        .collect();
    assert_eq!(dates, [day(14), day(12)]);
}
