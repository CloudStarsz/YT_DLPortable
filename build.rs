use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app-icon.ico");
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-env-changed=WindowsSdkDir");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let compiler = find_resource_compiler();
    let resource = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.res");
    let status = Command::new(compiler)
        .current_dir("assets")
        .args(["/nologo", "/fo"])
        .arg(&resource)
        .arg("app.rc")
        .status()
        .expect("Não foi possível iniciar o compilador de recursos do Windows SDK (rc.exe)");
    assert!(
        status.success(),
        "Falha ao incorporar o ícone do aplicativo"
    );
    println!("cargo:rustc-link-arg={}", resource.display());
}

fn find_resource_compiler() -> PathBuf {
    if let Some(compiler) = env::var_os("RC") {
        return compiler.into();
    }
    if let Some(paths) = env::var_os("PATH") {
        for path in env::split_paths(&paths) {
            let compiler = path.join("rc.exe");
            if compiler.is_file() {
                return compiler;
            }
        }
    }
    let sdk = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(
                env::var_os("ProgramFiles(x86)").unwrap_or_else(|| "C:/Program Files (x86)".into()),
            )
            .join("Windows Kits/10")
        });
    let architecture = match env::consts::ARCH {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x64",
    };
    let mut versions: Vec<_> = std::fs::read_dir(sdk.join("bin"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    versions.sort();
    versions.reverse();
    for version in versions {
        let compiler = version.join(architecture).join("rc.exe");
        if compiler.is_file() {
            return compiler;
        }
    }
    panic!("Instale o Windows SDK ou configure RC com o caminho de rc.exe");
}
