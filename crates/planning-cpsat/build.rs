//! Links OR-tools' shared library, and only with the `cpsat` feature: without it the crate needs no
//! OR-tools at all. `ORTOOLS_PREFIX` names the installation (the directory holding `lib/`); unset,
//! it is Homebrew's, `/opt/homebrew/opt/or-tools`.

use std::path::PathBuf;

const HOMEBREW: &str = "/opt/homebrew/opt/or-tools";

fn main() {
    println!("cargo:rerun-if-env-changed=ORTOOLS_PREFIX");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_FEATURE_CPSAT").is_none() {
        return;
    }
    let prefix = std::env::var("ORTOOLS_PREFIX").unwrap_or_else(|_| HOMEBREW.to_string());
    let lib = PathBuf::from(&prefix).join("lib");
    if !lib.is_dir() {
        panic!(
            "the cpsat feature needs OR-tools: no {} (install it, e.g. `brew install or-tools`, or set ORTOOLS_PREFIX to the directory holding its lib/)",
            lib.display()
        );
    }
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=ortools");
    // Found at run time by this crate's own tests wherever the library's install name is not absolute.
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
}
