//! A file above 1 MiB (llms-full.txt of a big collection, a large index in public/) is precompressed with the fast
//! codecs even under the default `small` profile: the smallest codecs took minutes on one 12 MB file. Smaller files
//! keep the smallest codecs.
use std::process::{Command, Stdio};

fn brain(dir: &std::path::Path, args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_brain")).args(args).current_dir(dir).env("NO_COLOR", "1").stdin(Stdio::null()).output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn a_large_text_file_gets_the_fast_codecs_and_small_files_the_smallest() {
    let tmp = std::env::temp_dir().join(format!("blargez-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    assert!(brain(&tmp, &["new", "site", "--static"]).0);
    let dir = tmp.join("site");
    std::fs::create_dir_all(dir.join("public")).unwrap();
    let big: String = (0..40_000).map(|i| format!("line {i}: entry {} of the generated index\n", i * 7919 % 10007)).collect();
    assert!(big.len() > 1 << 20);
    std::fs::write(dir.join("public/index-data.txt"), &big).unwrap();
    let (ok, out) = brain(&dir, &["build", "--progress=off", "--site", "https://example.com"]);
    assert!(ok, "{out}");
    assert!(dir.join("dist/index-data.txt.gz").exists() && dir.join("dist/index-data.txt.br").exists());
    let cache = dir.join(".brain/cache");
    assert!(cache.join("br-9.1.1-q5-w22").is_dir(), "the large file used the fast brotli");
    assert!(cache.join("br-9.1.1-q11-w22").is_dir(), "the pages kept the smallest brotli");
    let _ = std::fs::remove_dir_all(&tmp);
}
