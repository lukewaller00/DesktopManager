use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn parse_version(v: &str) -> (u32, u32, u32) {
    let mut parts = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn find_windres() -> Option<PathBuf> {
    if let Ok(output) = Command::new("windres").arg("--version").output() {
        if output.status.success() {
            return Some(PathBuf::from("windres"));
        }
    }
    let fallback = Path::new(r"C:\ProgramData\mingw64\mingw64\bin\windres.exe");
    if fallback.exists() {
        return Some(fallback.to_path_buf());
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/desktop-manager.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico_path = manifest_dir.join("assets").join("desktop-manager.ico");
    if !ico_path.exists() {
        println!("cargo:warning=assets/desktop-manager.ico not found; skipping Windows icon/VERSIONINFO resource");
        return;
    }

    let pkg_version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let (maj, min, pat) = parse_version(&pkg_version);
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");

    let rc_content = format!(
        r#"1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION {maj},{min},{pat},0
PRODUCTVERSION {maj},{min},{pat},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "Desktop Manager\0"
            VALUE "FileDescription", "Desktop Manager - Multi-Monitor & Blue Light Control\0"
            VALUE "FileVersion", "{ver}.0\0"
            VALUE "InternalName", "desktop-manager\0"
            VALUE "OriginalFilename", "desktop-manager.exe\0"
            VALUE "ProductName", "Desktop Manager\0"
            VALUE "ProductVersion", "{ver}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#,
        ico = ico_escaped,
        maj = maj,
        min = min,
        pat = pat,
        ver = pkg_version,
    );

    let rc_path = out_dir.join("app.rc");
    if let Err(e) = fs::write(&rc_path, rc_content) {
        println!("cargo:warning=Failed writing app.rc: {}", e);
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        if let Some(windres) = find_windres() {
            let obj_path = out_dir.join("app.o");
            match Command::new(windres)
                .args([
                    "-O",
                    "coff",
                    rc_path.to_str().unwrap(),
                    "-o",
                    obj_path.to_str().unwrap(),
                ])
                .status()
            {
                Ok(status) if status.success() => {
                    println!("cargo:rustc-link-arg-bins={}", obj_path.display());
                }
                _ => {
                    println!("cargo:warning=windres failed compiling app.rc; continuing without embedded icon/VERSIONINFO");
                }
            }
        } else {
            println!("cargo:warning=windres not found; continuing without embedded icon/VERSIONINFO");
        }
    } else if target_env == "msvc" {
        let res_path = out_dir.join("app.res");
        match Command::new("rc")
            .args([
                "/nologo",
                &format!("/fo{}", res_path.display()),
                rc_path.to_str().unwrap(),
            ])
            .status()
        {
            Ok(status) if status.success() => {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
            _ => {
                println!("cargo:warning=rc.exe not found or failed; continuing without embedded icon/VERSIONINFO");
            }
        }
    }
}
