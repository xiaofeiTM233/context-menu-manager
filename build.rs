// build.rs

use std::path::{Path, PathBuf};
use std::process::Command;

// 把 assets/icon.ico 编进可执行文件资源，资源管理器与任务栏才有图标。
// 只有 Windows 且能定位到 rc.exe 时才执行，缺少工具链时静默跳过而不是让构建失败。
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if !cfg!(windows) {
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=未找到 rc.exe，跳过可执行文件图标嵌入");
        return;
    };

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("assets").join("icon.ico");
    if !icon.exists() {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res = out_dir.join("app_icon.res");
    let rc_file = out_dir.join("app_icon.rc");
    let icon_literal = icon.display().to_string().replace('\\', "\\\\");
    std::fs::write(&rc_file, format!("1 ICON \"{icon_literal}\"\n")).ok();

    let status = Command::new(&rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(&rc_file)
        .status();

    match status {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
        _ => println!("cargo:warning=rc.exe 编译图标资源失败，跳过嵌入"),
    }
}

fn find_rc() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("RC_EXE") {
        let candidate = PathBuf::from(path);
        if candidate.exists() {
            return Some(candidate);
        }
    }

    for kits in [
        "C:\\Program Files (x86)\\Windows Kits\\10",
        "D:\\Windows Kits\\10",
    ] {
        let bin = Path::new(kits).join("bin");
        let Ok(entries) = std::fs::read_dir(&bin) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path().join("x64").join("rc.exe"))
            .filter(|path| path.exists())
            .collect();
        versions.sort();
        if let Some(last) = versions.pop() {
            return Some(last);
        }
    }
    None
}
