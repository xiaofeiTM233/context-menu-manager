// build.rs

use std::path::PathBuf;
use std::process::Command;

// 把 assets/icon.ico 编进可执行文件资源，资源管理器与任务栏才有图标。
// rc.exe 对含中文的路径不可靠，统一先复制到临时目录再用纯 ASCII 路径编译。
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
        println!("cargo:warning=缺少 assets/icon.ico，跳过图标嵌入");
        return;
    }

    let work = std::env::temp_dir().join("cmm-icon-build");
    let _ = std::fs::create_dir_all(&work);
    let icon_copy = work.join("app.ico");
    let rc_file = work.join("app.rc");
    let res = work.join("app.res");

    if std::fs::copy(&icon, &icon_copy).is_err() {
        println!("cargo:warning=复制图标到临时目录失败，跳过嵌入");
        return;
    }

    let icon_literal = icon_copy.display().to_string().replace('\\', "\\\\");
    let rc_body = format!("1 ICON \"{icon_literal}\"\n");
    if std::fs::write(&rc_file, rc_body).is_err() {
        println!("cargo:warning=写入 rc 脚本失败，跳过嵌入");
        return;
    }

    let output = Command::new(&rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(&rc_file)
        .output();

    match output {
        Ok(out) if out.status.success() && res.exists() => {
            // 清单交给链接器合并，直接塞进 res 会和 rustc 自带的清单重复。
            let Ok(out_dir) = std::env::var("OUT_DIR") else {
                println!("cargo:warning=缺少 OUT_DIR，跳过图标嵌入");
                return;
            };
            // 系统临时目录会被清理，链接输入放到 cargo 的输出目录，与构建缓存同生命周期
            let linked = PathBuf::from(out_dir).join("icon.res");
            if let Err(err) = std::fs::copy(&res, &linked) {
                println!("cargo:warning=复制图标资源失败，跳过嵌入：{err}");
                return;
            }
            println!("cargo:rustc-link-arg-bins={}", linked.display());
        }
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            println!("cargo:warning=rc.exe 失败，跳过图标嵌入：{stderr}");
        }
        Err(err) => println!("cargo:warning=无法执行 rc.exe：{err}"),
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
        "C:\\Program Files\\Windows Kits\\10",
    ] {
        let bin = std::path::Path::new(kits).join("bin");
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
