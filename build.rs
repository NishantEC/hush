fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor");
    if !dir.join("libcactus.a").exists() {
        panic!("vendor/libcactus.a missing: run scripts/fetch-engine.sh");
    }
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=cactus");
    println!("cargo:rustc-link-lib=c++");
    println!("cargo:rerun-if-changed=vendor/libcactus.a");
}
