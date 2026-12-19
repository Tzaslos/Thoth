use std::{env, process::Command, time::SystemTime};

fn main() {
    println!("cargo:rerun-if-env-changed=THOTH_BUILD_COMMIT");
    println!("cargo:rerun-if-env-changed=THOTH_RELEASE_DESIGNATION");
    println!("cargo:rerun-if-changed=../.git/HEAD");

    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("Cargo provides manifest directory");
    let commit = env::var("THOTH_BUILD_COMMIT")
        .ok()
        .filter(|value| valid_build_value(value))
        .or_else(|| {
            Command::new("git")
                .args(["-C", &manifest_dir, "rev-parse", "--verify", "HEAD"])
                .output()
                .ok()
                .filter(|output| output.status.success())
                .and_then(|output| String::from_utf8(output.stdout).ok())
                .map(|value| value.trim().to_owned())
                .filter(|value| valid_build_value(value))
        })
        .unwrap_or_else(|| "unknown".to_owned());
    let designation = env::var("THOTH_RELEASE_DESIGNATION")
        .ok()
        .filter(|value| valid_build_value(value))
        .unwrap_or_else(|| "v0.1.1-beta.1".to_owned());
    let built_at = time::OffsetDateTime::from(SystemTime::now())
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_else(|_| "unknown".to_owned());
    let target = env::var("TARGET").unwrap_or_else(|_| "unknown-target".to_owned());

    println!("cargo:rustc-env=THOTH_BUILD_COMMIT={commit}");
    println!("cargo:rustc-env=THOTH_RELEASE_DESIGNATION={designation}");
    println!("cargo:rustc-env=THOTH_BUILD_DATE_UTC={built_at}");
    println!("cargo:rustc-env=THOTH_TARGET_ARCHITECTURE={target}");

    tauri_build::build()
}

fn valid_build_value(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}
