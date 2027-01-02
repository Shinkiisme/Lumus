// Explicit synthetic test. One process per size and switch position so
// model pages and caches from the other mode cannot affect the baseline.
use super::*;
use serde_json::{Value, json};
use std::time::Instant;

fn facts(n: usize) -> Vec<Fact> {
    (0..n)
        .map(|i| {
            let (kind, title) = match i % 10 {
                0 if i == 0 => ("lesson", "CS211 · Cấu trúc dữ liệu"),
                0 => ("lesson", "CS2110 · Cấu trúc dữ liệu nâng cao"),
                1 => ("lesson", "IT322 · Mạng máy tính"),
                2 => ("exam", "CS211 · Cấu trúc dữ liệu"),
                3 if i == 3 => ("open", "Bảng băm"),
                3 => ("open", "Duyệt cây theo chiều sâu"),
                4 => ("open", "Bài nhóm · Đồ án lập trình"),
                5 => ("submitted", "Bảng băm"),
                6 => ("draft", "Lab 7 · Danh sách liên kết"),
                7 => ("news", "Thông báo đăng ký học phần"),
                8 => ("personal", "Ôn tập đại số tuyến tính"),
                _ => ("lesson", "CS211 · Cấu trúc dữ liệu"),
            };
            Fact {
                kind: kind.into(),
                text: format!("{title} · {i}"),
                date: if i % 10 <= 2 {
                    "2026-12-22"
                } else {
                    "2026-12-21"
                }
                .into(),
                time: if kind == "lesson" {
                    "09:00-11:00"
                } else {
                    "14:00"
                }
                .into(),
            }
        })
        .collect()
}

// Linux and Android expose process RSS and its high water mark in KiB.
// Preserve missing metrics on platforms where /proc is unavailable.
fn memory() -> Value {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kib = |field: &str| -> Option<u64> {
        status
            .lines()
            .find_map(|line| line.strip_prefix(field))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    };
    json!({"rss_kib": kib("VmRSS:"), "peak_kib": kib("VmHWM:")})
}

fn latency(q: &str, day: NaiveDate, facts: &[Fact], expected: usize, n: usize) -> Value {
    let mut times = Vec::with_capacity(n);
    let mut correct = 0;
    for i in 0..(n + 3) {
        let start = Instant::now();
        let ids = std::hint::black_box(ask(q, day, facts));
        let elapsed = start.elapsed().as_secs_f64() * 1_000.;
        if i >= 3 {
            times.push(elapsed);
            if ids == [expected] {
                correct += 1;
            }
        }
    }
    times.sort_unstable_by(f64::total_cmp);
    json!({
        "p50_ms": times[n.div_ceil(2)-1],
        "p95_ms": times[(95*n).div_ceil(100)-1],
        "exact": correct
    })
}

#[test]
#[ignore = "Run scripts/intelligence/bench_v13.py on a standalone test binary"]
fn synthetic() {
    let Ok(mode) = std::env::var("LUMUS_BENCH_MODE") else {
        return;
    };
    assert!(matches!(mode.as_str(), "on" | "off"));
    let enabled = mode == "on";
    let parameter = |name| std::env::var(name).unwrap().parse::<usize>().unwrap();
    let size = parameter("LUMUS_BENCH_SIZE");
    let n = parameter("LUMUS_BENCH_SAMPLES");
    assert!(matches!(size, 500 | 1000 | 5000) && (1..=1000).contains(&n));
    let data = facts(size);
    let day = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
    let direct = "Lịch học CS211 ngày mai";
    let before = memory();
    let start = Instant::now();
    set_edge_ai_enabled(enabled);
    let ready = enabled && edge_ai_ready();
    let cold = ask(direct, day, &data);
    let cold_ms = start.elapsed().as_secs_f64() * 1_000.;
    let typical = latency(direct, day, &data, 0, n);
    let fallback = latency("Deadline Hash Table hôm nay", day, &data, 3, n);
    let after = memory();
    let result = json!({
        "os": std::env::consts::OS, "arch": std::env::consts::ARCH,
        "crate": env!("CARGO_PKG_NAME"), "debug_assertions": cfg!(debug_assertions),
        "mode": mode, "ready": ready, "size": size, "samples": n, "warmup": 3,
        "cold_ms": cold_ms, "cold_exact": cold == [0], "typical": typical,
        "semantic_fallback": fallback, "before": before, "after": after
    });
    println!("LUMUS_BENCH_RESULT {result}");
}
