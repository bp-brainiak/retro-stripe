//! Embeds the icon and version information, and `app.manifest` (per-monitor DPI awareness, common
//! controls v6) with the MSVC linker.
fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/retro-stripe.ico");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}\\app.manifest");
    winresource::WindowsResource::new()
        .set_icon("assets/retro-stripe.ico")
        .set("ProductName", "Retro-Stripe")
        .set("FileDescription", "Retro-Stripe")
        .set("CompanyName", "Ulises Ruz Puga")
        .set("LegalCopyright", "(c) 2026 Ulises Ruz Puga. GPL-3.0.")
        .set("OriginalFilename", "retro-stripe.exe")
        .compile()
        .expect("the Windows SDK resource compiler (rc.exe) embeds the icon");
}
