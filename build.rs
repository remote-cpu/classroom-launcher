use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/tta-classroom.rc");
    println!("cargo:rerun-if-changed=assets/tta-classroom.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let target = env::var("TARGET").expect("Cargo target");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let resource = "assets/tta-classroom.rc";
    let (mut compiler, output) = if target.ends_with("-msvc") {
        let output = out.join("classroom.res");
        println!("cargo:rerun-if-env-changed=RC");
        let mut compiler = Command::new(env::var_os("RC").unwrap_or_else(|| "rc.exe".into()));
        compiler
            .arg("/nologo")
            .arg("/fo")
            .arg(&output)
            .arg(resource);
        (compiler, output)
    } else {
        let output = out.join("classroom-resource.o");
        println!("cargo:rerun-if-env-changed=WINDRES");
        let arch = target.split('-').next().expect("Windows architecture");
        let mut compiler = Command::new(
            env::var("WINDRES").unwrap_or_else(|_| format!("{arch}-w64-mingw32-windres")),
        );
        compiler
            .args(["-i", resource, "-O", "coff", "-o"])
            .arg(&output);
        (compiler, output)
    };
    assert!(
        compiler
            .status()
            .expect("Run Windows resource compiler")
            .success(),
        "Windows resource compiler failed"
    );
    println!(
        "cargo:rustc-link-arg-bin=tta-classroom={}",
        output.display()
    );
}
