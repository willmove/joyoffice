//! Validate the inputs supported by the registered font asset catalog.

fn main() {
    println!("cargo::rerun-if-env-changed=CRAFT_FONTS_DIR");
    println!("cargo::rerun-if-env-changed=CRAFT_FONTS_REQUIRED");
    if std::env::var_os("CRAFT_FONTS_DIR").is_some() {
        println!(
            "cargo::error=JoyDeck uses registered fallback assets and system discovery; unset CRAFT_FONTS_DIR"
        );
    } else if std::env::var_os("CRAFT_FONTS_REQUIRED").is_some() {
        println!("cargo::error=CRAFT_FONTS_REQUIRED is set but CRAFT_FONTS_DIR is missing");
    }
}
