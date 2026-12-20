use embed_manifest::{embed_manifest, manifest::DpiAwareness, new_manifest};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=justnotes.rc");
    println!("cargo:rerun-if-changed=assets/notepad.ico");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let manifest = new_manifest("JustNotes").dpi_awareness(DpiAwareness::PerMonitorV2);
        embed_manifest(manifest).expect("failed to embed the Windows application manifest");

        // The ICO becomes a native PE icon resource, so Explorer can display it for the EXE.
        embed_resource::compile("justnotes.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to embed the JustNotes application icon");
    }
}
