use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=assets/lamb.rc");
    println!("cargo:rerun-if-changed=assets/lamb.manifest");
    println!("cargo:rerun-if-changed=assets/icons/lamb.ico");
    println!("cargo:rerun-if-changed=assets/icons/lamb-idle.ico");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR must be set"));
    let out_obj = out_dir.join("lamb_res.o");

    let candidates = [
        "llvm-windres",
        "windres",
        "x86_64-w64-mingw32-windres",
    ];

    let mut compiled = false;
    let mut last_err = String::new();

    for tool in candidates {
        let status = Command::new(tool)
            .args([
                "-I",
                "assets",
                "-i",
                "assets/lamb.rc",
                "-o",
                out_obj.to_str().expect("valid UTF-8 path"),
                "-O",
                "coff",
            ])
            .status();

        match status {
            Ok(s) if s.success() => {
                compiled = true;
                break;
            }
            Ok(s) => {
                last_err = format!("{tool} terminó con estado {s}");
            }
            Err(e) => {
                last_err = format!("{tool} no disponible: {e}");
            }
        }
    }

    if !compiled {
        panic!("no se pudo compilar assets/lamb.rc con windres: {last_err}");
    }

    println!("cargo:rustc-link-arg={}", out_obj.display());
    println!("cargo:rustc-link-lib=dwmapi");
}
