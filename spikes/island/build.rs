fn main() {
    selfcontained::stage();
    println!("cargo:rerun-if-changed=build.rs");
}
