//! Embeds the native Vellum Windows `.ico` icon & Version Info metadata
//! into `vellum.exe` on Windows MSVC builds with zero external crates.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/vellum.ico");
    println!("cargo:rerun-if-changed=../../assets/vellum-256.png");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico_path = out_dir.join("vellum.ico");
    let rc_path = out_dir.join("vellum.rc");
    let res_path = out_dir.join("vellum.res");

    // Prefer our multi-resolution assets/vellum.ico directly; fall back to wrapping vellum-256.png.
    let prebuilt_ico = manifest_dir.join("../../assets/vellum.ico");
    if let Ok(ico_bytes) = fs::read(&prebuilt_ico) {
        if fs::write(&ico_path, &ico_bytes).is_err() {
            return;
        }
    } else {
        let png_path = manifest_dir.join("../../assets/vellum-256.png");
        let Ok(png_bytes) = fs::read(&png_path) else {
            return;
        };
        let mut ico = Vec::with_capacity(22 + png_bytes.len());
        ico.extend_from_slice(&0u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.push(0);
        ico.push(0);
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(png_bytes.len() as u32).to_le_bytes());
        ico.extend_from_slice(&22u32.to_le_bytes());
        ico.extend_from_slice(&png_bytes);
        if fs::write(&ico_path, &ico).is_err() {
            return;
        }
    }

    let ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "2.0.0".into());
    let mut parts = ver.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(2);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");

    let rc = format!(
        r#"1 ICON "{ico_escaped}"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Vellum\0"
      VALUE "FileDescription", "Vellum — Enterprise Cinema Subtitle & AI Localization Suite\0"
      VALUE "FileVersion", "{ver}.0\0"
      VALUE "InternalName", "vellum\0"
      VALUE "OriginalFilename", "vellum.exe\0"
      VALUE "ProductName", "Vellum\0"
      VALUE "ProductVersion", "{ver}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );

    if fs::write(&rc_path, rc).is_err() {
        return;
    }

    if let Ok(status) = Command::new("rc.exe")
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status()
    {
        if status.success() && res_path.is_file() {
            println!("cargo:rustc-link-arg-bin=vellum={}", res_path.display());
        }
    }
}
