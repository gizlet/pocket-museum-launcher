fn main() {
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    if std::env::var_os("CARGO_FEATURE_GIZLET_OS").is_some() {
        let dir = std::env::var("GIZLET_RAYLIB_LIB").expect("path to Runtime 1's libraylib.so");
        println!("cargo:rustc-link-search=native={dir}");
    }
}
