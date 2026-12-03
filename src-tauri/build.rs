use std::path::{Path, PathBuf};

fn main() {
    tauri_build::build();
    build_shim();
}

/// Compiles the pjsua shim and links the PJSIP static libs built by scripts/build-pjsip.ps1.
fn build_shim() {
    let pj = Path::new(env!("CARGO_MANIFEST_DIR")).join("../third_party/pjproject");
    let lib_dirs: Vec<PathBuf> = ["pjlib", "pjlib-util", "pjnath", "pjmedia", "pjsip", "third_party"].iter().map(|d| pj.join(d).join("lib")).collect();
    let mut libs = Vec::new();
    for dir in &lib_dirs {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(stem) = name.strip_suffix("-Release-Dynamic.lib") {
                libs.push(format!("{stem}-Release-Dynamic"));
            }
        }
    }
    if !libs.iter().any(|l| l.starts_with("pjsua-lib")) {
        panic!("PJSIP libs not found under {}: run scripts/build-pjsip.ps1 from build/ first", pj.display());
    }

    println!("cargo:rerun-if-changed=pjsip/vox.c");
    println!("cargo:rerun-if-changed=pjsip/vox.h");
    println!("cargo:rerun-if-changed=../third_party/pjproject/voxophone.stamp");

    let mut build = cc::Build::new();
    build
        .file("pjsip/vox.c")
        .static_crt(false)
        .define("WIN64", None)
        .define("PJ_WIN64", "1")
        .define("PJ_M_X86_64", "1")
        .define("VOX_VERSION", format!("\"{}\"", env!("CARGO_PKG_VERSION")).as_str());
    for inc in ["pjlib", "pjlib-util", "pjnath", "pjmedia", "pjsip"] {
        build.include(pj.join(inc).join("include"));
    }
    build.compile("vox");

    for dir in &lib_dirs {
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
    for lib in libs {
        println!("cargo:rustc-link-lib=static={lib}");
    }
    for lib in ["ws2_32", "ole32", "winmm", "dsound", "iphlpapi", "advapi32", "user32", "gdi32"] {
        println!("cargo:rustc-link-lib={lib}");
    }
}
