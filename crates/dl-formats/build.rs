use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let ids_dir = Path::new(&manifest).join("ids");
    let mut files: Vec<(String, String)> = Vec::new();
    if let Ok(rd) = fs::read_dir(&ids_dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|e| e.to_str()) != Some("txt") {
                continue;
            }
            let stem = p.file_stem().unwrap().to_string_lossy().to_string();
            files.push((stem, p.to_string_lossy().replace('\\', "/")));
        }
    }
    files.sort();
    let mut out = String::from("// Generated from the MIT-licensed DL2 Save Editor ID tables.\npub static ID_FILES: &[(&str, &str)] = &[\n");
    for (name, path) in &files {
        out.push_str(&format!("    ({:?}, include_str!({:?})),\n", name, path));
    }
    out.push_str("];\n");
    let out_dir = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out_dir).join("ids_generated.rs"), out).unwrap();
    println!("cargo:rerun-if-changed=ids");
}
