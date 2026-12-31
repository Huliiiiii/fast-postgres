fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(async_runtime)");
    if cfg!(any(feature = "smol", feature = "tokio")) {
        println!("cargo::rustc-cfg=async_runtime");
    }
}
