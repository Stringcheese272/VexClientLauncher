use std::io::Write;
use std::path::Path;

fn main() {
    // Every picture the UI ships with, embedded so the launcher is one exe.
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui");
    let mut out = String::from("pub static ASSETS: &[(&str, &[u8])] = &[\n");
    let mut add = |rel: &str| {
        let p = ui.join(rel);
        println!("cargo:rerun-if-changed={}", p.display());
        out.push_str(&format!("    ({rel:?}, include_bytes!({:?})),\n", p.canonicalize().unwrap()));
    };
    for f in ["logo.png", "update-bg.webp", "window-icon.png", "cosmetics/materials.png", "cosmetics/meshes.js"] {
        add(f);
    }
    for dir in ["covers", "capes"] {
        let mut names: Vec<String> = std::fs::read_dir(ui.join(dir)).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for n in names {
            add(&format!("{dir}/{n}"));
        }
    }
    let mut skies: Vec<String> = std::fs::read_dir(&ui).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("sky-")).collect();
    skies.sort();
    for n in skies {
        add(&n);
    }
    add("../icons/icon.png");
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("assets.rs");
    std::fs::File::create(dest).unwrap().write_all(out.as_bytes()).unwrap();

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("../icons/icon.ico", "32512");
        res.set("ProductName", "VexClient Launcher");
        res.set("FileDescription", "VexClient Launcher");
        res.set("CompanyName", "VexClient");
        res.compile().expect("icon resource");
    }
}
