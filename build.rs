use embed_manifest::{embed_manifest, manifest::DpiAwareness, new_manifest};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=justnotes.rc");
    println!("cargo:rerun-if-changed=assets/notepad.ico");
    println!("cargo:rerun-if-env-changed=JUSTNOTES_VERSION");

    // Release workflows provide the exact release version. Local development builds fall back
    // to the Cargo package version so the About dialog always has a useful value.
    let version = std::env::var("JUSTNOTES_VERSION").unwrap_or_else(|_| {
        std::env::var("CARGO_PKG_VERSION").expect("Cargo sets package version")
    });
    println!("cargo:rustc-env=JUSTNOTES_VERSION={version}");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let manifest = new_manifest("JustNotes").dpi_awareness(DpiAwareness::PerMonitorV2);
        embed_manifest(manifest).expect("failed to embed the Windows application manifest");

        // The ICO becomes a native PE icon resource, so Explorer can display it for the EXE.
        embed_resource::compile("justnotes.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to embed the JustNotes application icon");
    }
}
