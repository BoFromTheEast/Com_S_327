use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/trainer/window.m");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo supplies OUT_DIR"));
    let helper = output.join("coms327-battle-helper");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let arch = if arch == "aarch64" { "arm64" } else { &arch };
    let status = Command::new("clang")
        .args(["-arch", arch, "-fobjc-arc", "-framework", "AppKit"])
        .arg(format!(
            "-fmodules-cache-path={}",
            output.join("clang-cache").display()
        ))
        .args(["src/trainer/window.m", "-o"])
        .arg(&helper)
        .status();
    if !status.is_ok_and(|status| status.success()) {
        println!(
            "cargo:warning=Could not build the macOS battle window. Text battles are available."
        );
        fs::write(&helper, []).expect("could not create empty helper placeholder");
    }
}
