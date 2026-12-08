fn main() {
    // `generate_context!` exige que frontendDist existe : un build Rust seul (sans Trunk) doit passer.
    if let Err(e) = std::fs::create_dir_all("../crates/ristreo-ui/dist") {
        panic!("création de crates/ristreo-ui/dist impossible : {e}");
    }
    tauri_build::build();
}
