use embed_manifest::{embed_manifest, manifest::DpiAwareness, new_manifest};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let manifest = new_manifest("JustNotes").dpi_awareness(DpiAwareness::PerMonitorV2);
        embed_manifest(manifest).expect("failed to embed the Windows application manifest");
    }
}
