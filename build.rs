use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/nimbus.rc");
    println!("cargo:rerun-if-changed=assets/icons/nimbus.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-env-changed=RC");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_file = manifest.join("assets").join("nimbus.rc");
    let res_file = out_dir.join("nimbus-ssh.res");
    let _ = std::fs::remove_file(&res_file);

    let target = env::var("TARGET").unwrap_or_default();
    let mut errors: Vec<String> = Vec::new();

    let try_windres = |prog: &str, errors: &mut Vec<String>| -> bool {
        let out = Command::new(prog)
            .arg("--input")
            .arg(&rc_file)
            .arg("--output")
            .arg(&res_file)
            .arg("--output-format=coff")
            .output();
        match out {
            Ok(o) if o.status.success() && res_file.is_file() => true,
            Ok(o) => {
                errors.push(format!(
                    "{}: {}",
                    prog,
                    String::from_utf8_lossy(&o.stderr).trim()
                ));
                false
            }
            Err(e) => {
                errors.push(format!("{}: {}", prog, e));
                false
            }
        }
    };

    let try_rc = |prog: &str, errors: &mut Vec<String>| -> bool {
        let out = Command::new(prog)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res_file)
            .arg(&rc_file)
            .output();
        match out {
            Ok(o) if o.status.success() && res_file.is_file() => true,
            Ok(o) => {
                errors.push(format!(
                    "{}: {}",
                    prog,
                    String::from_utf8_lossy(&o.stderr).trim()
                ));
                false
            }
            Err(e) => {
                errors.push(format!("{}: {}", prog, e));
                false
            }
        }
    };

    let mut done = false;
    if target.contains("windows-gnu") {
        if let Ok(v) = env::var("WINDRES") {
            if !v.trim().is_empty() {
                done = try_windres(&v, &mut errors);
            }
        }
        if !done {
            let mut candidates: Vec<String> = Vec::new();
            if target.starts_with("x86_64") {
                candidates.push("x86_64-w64-mingw32-windres".into());
            } else if target.starts_with("i686") {
                candidates.push("i686-w64-mingw32-windres".into());
            } else if target.starts_with("aarch64") {
                candidates.push("aarch64-w64-mingw32-windres".into());
            }
            candidates.push("windres".into());
            for c in candidates {
                if try_windres(&c, &mut errors) {
                    done = true;
                    break;
                }
            }
        }
    } else {
        if let Ok(v) = env::var("RC") {
            if !v.trim().is_empty() {
                done = try_rc(&v, &mut errors) || try_windres(&v, &mut errors);
            }
        }
        for c in ["rc.exe", "rc", "llvm-rc"] {
            if done {
                break;
            }
            done = try_rc(c, &mut errors);
        }
    }

    if !done {
        panic!(
            "无法为 Windows 目标编译图标资源 assets/nimbus.rc。\n\
             请确认已安装 MinGW windres（GNU 工具链）或 Windows SDK rc.exe（MSVC 工具链），\n\
             也可以设置环境变量 WINDRES / RC 指向对应工具。\n{}",
            errors.join("\n")
        );
    }

    println!("cargo:rustc-link-arg={}", res_file.display());
}
