use std::{env, path::PathBuf, process::Command};

fn main() {
    let target = env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());

    // SDL2 statique (paquet officiel SDL2-devel-*-mingw)
    let sdl = root.join("third_party/SDL2-2.32.10/x86_64-w64-mingw32/lib");
    println!("cargo:rustc-link-search=native={}", sdl.display());
    println!("cargo:rustc-link-lib=static=SDL2");
    for lib in [
        "setupapi", "winmm", "imm32", "version", "ole32", "oleaut32", "gdi32", "user32",
        "shell32", "advapi32", "cfgmgr32", "uuid", "hid",
    ] {
        println!("cargo:rustc-link-lib=dylib={lib}");
    }
    // libgcc/libssp statiques -> aucune DLL MinGW à livrer
    println!("cargo:rustc-link-arg=-static-libgcc");
    println!("cargo:rustc-link-arg=-static");

    // Ressources : icône, manifeste, infos de version
    let windres = env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let res_o = out.join("app_res.o");
    let st = Command::new(windres)
        .current_dir(root.join("res"))
        .args(["-O", "coff", "-i", "app.rc", "-o"])
        .arg(&res_o)
        .status()
        .expect("windres introuvable");
    assert!(st.success(), "windres a échoué");
    println!("cargo:rustc-link-arg={}", res_o.display());
    println!("cargo:rerun-if-changed=res");
}
