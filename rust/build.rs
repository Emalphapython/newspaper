use std::{env, fs, path::PathBuf};

fn main() {
    let dir = PathBuf::from("stopwords");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut table = String::from("pub const LANGUAGES: &[(&str, &str)] = &[\n");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    for path in paths {
        let Some(lang) = path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .strip_prefix("stopwords-")
            .and_then(|s| s.strip_suffix(".txt"))
        else {
            continue;
        };
        // A shared Cargo target can outlive a temporary wheel staging directory.
        // Resolve resources against the crate being compiled, even on cache hits.
        table.push_str(&format!(
            "({lang:?},include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/\", {path:?}))),\n"
        ));
    }
    table.push_str("];");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("languages.rs"),
        table,
    )
    .unwrap();
}
