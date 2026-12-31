use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub fn check(dir: &str) {
    let root = Path::new(dir);
    let manifest = root.join("SHA256SUMS");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let sums = fs::read_to_string(manifest).expect("missing E5 manifest");
    let mut lines = sums.lines();
    for file in [
        "h1.bin",
        "h1.json",
        "h1.onnx",
        "h2.bin",
        "h2.json",
        "h2.onnx",
        "labels.json",
        "ranker.json",
        "tokenizer.json",
    ] {
        let path = root.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        let data = fs::read(path).unwrap_or_else(|_| panic!("missing E5 {file}"));
        let digest = Sha256::digest(data);
        assert_eq!(
            lines.next(),
            Some(format!("{digest:x}  {file}").as_str()),
            "bad E5 {file}"
        );
    }
    assert!(lines.next().is_none());
}
