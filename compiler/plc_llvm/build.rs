fn main() {
    let llvm_config = find_llvm_config();

    // Fetch CXXFLAGS from llvm-config
    let cxxflags = String::from_utf8(
        std::process::Command::new(&llvm_config)
            .arg("--cxxflags")
            .output()
            .expect("Failed to run llvm-config")
            .stdout,
    )
    .expect("Invalid UTF-8");

    let mut build = cc::Build::new();
    build.cpp(true).file("src/cpp/llvm_wrapper.cpp");
    build.std("c++17");

    let is_msvc = std::env::var("TARGET").unwrap().ends_with("msvc");

    if is_msvc {
        // MSVC's way to treat included paths as system headers (suppress warnings)
        // If the LLVM includes are coming through -I, we want to convert them
        // to MSVC's equivalent.
        // This is complex, so let's simplify by using the overall warning flags:

        // This flag tells Clang/MSVC not to emit warnings from external headers
        // It should be applied to the compiler invocation overall.
        build.flag("/external:W0");
    } else {
        // Treat LLVM headers as system headers on GCC/Clang to suppress warnings.
        // This keeps third-party diagnostics out of our build output while preserving warnings
        // from our own sources.
    }

    for flag in cxxflags.split_whitespace() {
        if let Some(include_path) = flag.strip_prefix("-I") {
            if is_msvc {
                build.flag(flag);
            } else if include_path.contains("/llvm") {
                build.flag("-isystem");
                build.flag(include_path);
            } else {
                build.flag(flag);
            }
            continue;
        }
        if flag.starts_with("-D") {
            build.flag(flag);
        }
    }

    build.compile("llvm_wrapper");
    println!("cargo:rerun-if-changed=src/cpp/llvm_wrapper.cpp");
    println!("cargo:rerun-if-env-changed=LLVM_CONFIG");
    println!("cargo:rerun-if-env-changed=LLVM_SYS_211_PREFIX");
    println!("cargo:rerun-if-env-changed=LLVM_SYS_231_PREFIX");
    println!("cargo:rerun-if-env-changed=PATH");
}

fn find_llvm_config() -> String {
    if let Ok(path) = std::env::var("LLVM_CONFIG") {
        return path;
    }

    let exe = if is_os("windows") { "llvm-config.exe" } else { "llvm-config" };
    let mut candidates = Vec::new();
    let (prefix_env, version) = if std::env::var_os("CARGO_FEATURE_LLVM23").is_some() {
        ("LLVM_SYS_231_PREFIX", "23")
    } else if std::env::var_os("CARGO_FEATURE_LLVM21").is_some() {
        ("LLVM_SYS_211_PREFIX", "21")
    } else {
        ("", "")
    };

    if !prefix_env.is_empty()
        && let Ok(prefix) = std::env::var(prefix_env)
    {
        candidates.push(std::path::Path::new(&prefix).join("bin").join(exe));
    }
    if !version.is_empty() {
        let suffix = if is_os("windows") { ".exe" } else { "" };
        candidates.push(format!("llvm-config-{version}{suffix}").into());
    }
    candidates.push(exe.into());

    for candidate in candidates {
        if candidate.is_absolute() {
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        } else if let Ok(path) = which::which(&candidate) {
            return path.to_string_lossy().into_owned();
        }
    }

    panic!("llvm-config not found; set LLVM_CONFIG or LLVM_SYS_211_PREFIX/LLVM_SYS_231_PREFIX");
}

fn is_os(os: &str) -> bool {
    match std::env::var_os("CARGO_CFG_TARGET_OS") {
        Some(target_os) => target_os == os,
        None => false,
    }
}
