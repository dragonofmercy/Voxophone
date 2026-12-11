use std::path::{Path, PathBuf};

fn main() {
    tauri_build::build();
    build_rnnoise();
    build_shim();
}

/// Compiles RNNoise (fetched by scripts/build-pjsip.ps1) into a static lib the shim links.
fn build_rnnoise() {
    let rn = Path::new(env!("CARGO_MANIFEST_DIR")).join("../third_party/rnnoise");
    if !rn.join("src/rnnoise_data.c").exists() {
        panic!("RNNoise sources not found under {}: run scripts/build-pjsip.ps1 from build/ first", rn.display());
    }
    println!("cargo:rerun-if-changed=../third_party/rnnoise/src");

    let mut build = cc::Build::new();
    // shortcut: no runtime CPU dispatch (no src/x86 RTCD files, SSE2 only), add them if CPU use shows up
    for f in ["denoise", "rnn", "pitch", "kiss_fft", "celt_lpc", "nnet", "nnet_default", "parse_lpcnet_weights", "rnnoise_data", "rnnoise_tables"] {
        build.file(rn.join("src").join(format!("{f}.c")));
    }
    // MSVC defines no __SSE2__ and the generic vec.h path needs missing Opus headers: take the SSE2 path (always there on x64).
    build.include(rn.join("include")).include(rn.join("src")).static_crt(false).define("_USE_MATH_DEFINES", None).define("__SSE2__", None).warnings(false);
    build.opt_level(2).compile("rnnoise");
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
    build.include(Path::new(env!("CARGO_MANIFEST_DIR")).join("../third_party/rnnoise/include"));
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
    // The PJSIP libs name .pdb files that are not shipped with them: harmless, but one LNK4099 warning per object.
    println!("cargo:rustc-link-arg=/ignore:4099");
}
