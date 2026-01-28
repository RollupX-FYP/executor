// Build script (if needing to compile Guest ELF automatically)

fn main() {
    // Currently empty - will be used for guest program compilation
    println!("cargo:rerun-if-changed=build.rs");
}
