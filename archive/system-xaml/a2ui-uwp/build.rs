fn main() {
    // The shared renderer source (`crates/xaml-renderer`) branches on the XAML framework.
    println!("cargo::rustc-check-cfg=cfg(xaml, values(\"winui\", \"uwp\"))");
    println!("cargo::rustc-cfg=xaml=\"uwp\"");
    println!("cargo:rerun-if-changed=build.rs");
}
