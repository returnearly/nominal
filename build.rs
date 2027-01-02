use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
    println!("cargo::rerun-if-changed=database/schema");

    let mut names: Vec<String> = std::fs::read_dir("database/migrations")
        .expect("database/migrations exists")
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "rs").then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    names.sort();

    let out = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR is set")).join("migration_names.rs");
    std::fs::write(out, format!("&{names:?}")).expect("migration names can be written");
}
