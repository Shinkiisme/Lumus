// Preflight the conventional end record before zip allocates its directory index.
// Leave multi-volume, ambiguous and ZIP64 archives to the student's own tools.
pub(super) fn names(bytes: &[u8]) -> Option<Vec<String>> {
    if bytes.len() > 32 * 1024 * 1024 {
        return None;
    }
    let tail = &bytes[bytes.len().saturating_sub(65557)..];
    let mut marks = tail
        .windows(4)
        .enumerate()
        .filter(|(_, w)| *w == b"PK\x05\x06");
    let (i, _) = marks.next()?;
    let end = tail.get(i..)?;
    if marks.next().is_some()
        || end.len() < 22
        || end[4..8] != [0; 4]
        || end[8..10] != end[10..12]
        || end.len() != 22 + u16::from_le_bytes([end[20], end[21]]) as usize
        || tail[..i].windows(4).any(|w| w == b"PK\x06\x07")
    {
        return None;
    }
    let count = u16::from_le_bytes([end[10], end[11]]) as usize;
    let size = u32::from_le_bytes(end[12..16].try_into().ok()?) as usize;
    let start = u32::from_le_bytes(end[16..20].try_into().ok()?) as usize;
    if count > 2000 || size > 512 * 1024 || start.checked_add(size)? != bytes.len() - end.len() {
        return None;
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    if zip.len() != count || zip.has_duplicate_names() {
        return None;
    }
    let mut remaining = 256 * 1024usize;
    let mut names = Vec::new();
    for i in 0..count {
        let f = zip.by_index_raw(i).ok()?;
        if f.encrypted() || f.is_symlink() || f.enclosed_name().is_none() {
            return None;
        }
        let name = f.name().ok()?;
        remaining = remaining.checked_sub(name.len())?;
        if name.starts_with(['/', '\\'])
            || name.contains(':')
            || name.to_ascii_lowercase().ends_with(".zip")
            || name.chars().any(char::is_control)
            || name.split(['/', '\\']).any(|s| s == "..")
        {
            return None;
        }
        if f.is_file() {
            names.push(name.into_owned())
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};
    fn sample(name: &str) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"data").unwrap();
        zip.finish().unwrap().into_inner()
    }
    #[test]
    fn directory_only() {
        assert_eq!(
            names(&sample("nhóm/report.pdf")),
            Some(vec!["nhóm/report.pdf".into()])
        );
        for bad in ["../outside.pdf", "sub/zip.ZIP", "/tmp/file"] {
            assert_eq!(names(&sample(bad)), None);
        }
        let mut data = sample("a.pdf");
        data.pop();
        assert_eq!(names(&data), None);
    }
}
