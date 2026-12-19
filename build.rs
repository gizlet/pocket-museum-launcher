fn main() {
    println!("cargo:rerun-if-env-changed=GIZLET_APP_VERSION");
    let version =
        std::env::var("GIZLET_APP_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").into());
    println!("cargo:rustc-env=MUSEUM_VERSION={version}");
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    if std::env::var_os("CARGO_FEATURE_GIZLET_OS").is_some() {
        let dir = std::env::var("GIZLET_RAYLIB_LIB").expect("path to Runtime 1's libraylib.so");
        println!("cargo:rustc-link-search=native={dir}");
    }
}
