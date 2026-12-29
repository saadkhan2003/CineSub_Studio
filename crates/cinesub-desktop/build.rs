//! Embeds the native CineSub Studio Windows `.ico` icon & Version Info metadata
//! into `cinesub-studio.exe` on Windows MSVC builds with zero external crates.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/cinesub-studio-256.png");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let png_path = manifest_dir.join("../../assets/cinesub-studio-256.png");
    let Ok(png_bytes) = fs::read(&png_path) else {
        return;
    };

    // Build a valid single-entry 256x256 PNG-in-ICO file (supported since Windows Vista).
    let mut ico = Vec::with_capacity(22 + png_bytes.len());
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    ico.extend_from_slice(&1u16.to_le_bytes()); // image count = 1
    ico.push(0); // width 0 => 256px
    ico.push(0); // height 0 => 256px
    ico.push(0); // color palette
    ico.push(0); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&(png_bytes.len() as u32).to_le_bytes()); // size
    ico.extend_from_slice(&22u32.to_le_bytes()); // offset
    ico.extend_from_slice(&png_bytes);

    let ico_path = out_dir.join("cinesub-studio.ico");
    let rc_path = out_dir.join("cinesub-studio.rc");
    let res_path = out_dir.join("cinesub-studio.res");
    if fs::write(&ico_path, &ico).is_err() {
        return;
    }

    let ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.1.0".into());
    let mut parts = ver.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(1);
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
      VALUE "CompanyName", "CineSub Studio\0"
      VALUE "FileDescription", "CineSub Studio — Cinema Subtitle & AI Localization Studio\0"
      VALUE "FileVersion", "{ver}.0\0"
      VALUE "InternalName", "cinesub-studio\0"
      VALUE "OriginalFilename", "cinesub-studio.exe\0"
      VALUE "ProductName", "CineSub Studio\0"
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
            println!("cargo:rustc-link-arg-bin=cinesub-studio={}", res_path.display());
        }
    }
}
