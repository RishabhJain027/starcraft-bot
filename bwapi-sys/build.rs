use std::env;
use std::path::PathBuf;

fn main() {
    let cur_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let lib_dir = cur_dir.join("lib");

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=dylib=BWAPIC");
    println!("cargo:rerun-if-changed=lib/BWAPIC.lib");
    println!("cargo:rerun-if-changed=lib/BWAPIC.dll");
}

