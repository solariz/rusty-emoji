//! Prepares the emoji list, compiles the C++ layer and links it with Qt and LayerShellQt.

use std::path::Path;
use std::{env, fs};

/// The comments are for readers of the source code, so they stay out of the program.
fn write_emoji_list() {
    println!("cargo:rerun-if-changed=data/emoji.tsv");
    let source = fs::read_to_string("data/emoji.tsv").expect("data/emoji.tsv is missing");
    let rows: String = source
        .split_inclusive('\n')
        .filter(|line| !line.starts_with('#'))
        .collect();
    let folder = env::var_os("OUT_DIR").expect("only cargo can run this");
    fs::write(Path::new(&folder).join("emoji.tsv"), rows).expect("cannot write the emoji list");
}

fn main() {
    write_emoji_list();
    println!("cargo:rerun-if-changed=cpp");

    let qt = pkg_config::Config::new()
        .atleast_version("6.8")
        .cargo_metadata(false)
        .probe("Qt6Widgets")
        .expect("Qt 6 Widgets not found, install qt6-base-dev");

    // The linker resolves from left to right, so our own library goes before the ones it uses.
    let mut build = cc::Build::new();
    // Times inside the app, see `cargo build --features bench`.
    if env::var_os("CARGO_FEATURE_BENCH").is_some() {
        build.define("RUSTY_EMOJI_BENCH", None);
    }
    build
        .cpp(true)
        .std("c++20")
        .flag("-fno-exceptions")
        .includes(&qt.include_paths)
        .files([
            "cpp/ui.cpp",
            "cpp/fonts.cpp",
            "cpp/grid.cpp",
            "cpp/mover.cpp",
            "cpp/widgets.cpp",
            "cpp/settings.cpp",
            "cpp/paint.cpp",
        ])
        .compile("ui");

    // LayerShellQt ships no pkg-config file, and its library is in the default search path.
    println!("cargo:rustc-link-lib=LayerShellQtInterface");
    // Qt needs it anyway. We call one function, which is no reason to ask for its development package.
    println!("cargo:rustc-link-arg=-l:libfontconfig.so.1");
    for path in &qt.link_paths {
        println!("cargo:rustc-link-search=native={}", path.display());
    }
    for lib in &qt.libs {
        println!("cargo:rustc-link-lib={lib}");
    }
}
