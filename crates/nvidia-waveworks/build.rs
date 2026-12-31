use {
    nvidia_sdk::{ResolveOptions, Sdk},
    std::{env, error::Error},
};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rustc-check-cfg=cfg(nvidia_waveworks_native)");
    for name in [
        "DOCS_RS",
        "WAVEWORKS_SDK",
        "NVIDIA_SDK_ROOT",
        "NVIDIA_SDK_CACHE",
        "NVIDIA_SDK_OFFLINE",
        "CARGO_NET_OFFLINE",
        "VULKAN_SDK",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=native");

    if env::var_os("CARGO_FEATURE_NATIVE").is_none()
        || env::var_os("DOCS_RS").is_some()
        || !matches!(
            env::var("TARGET")?.as_str(),
            "x86_64-unknown-linux-gnu" | "x86_64-pc-windows-msvc"
        )
    {
        return Ok(());
    }

    let sdk = Sdk::Waveworks.resolve(&ResolveOptions::for_cargo()?)?;
    let root = dunce::canonicalize(sdk.path)?;
    for input in [
        "CMakeLists.txt",
        "ShaderCompilation.cmake",
        "Include",
        "Source",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(input).display());
    }

    let output = cmake::Config::new("native")
        .define("WAVEWORKS_SOURCE_DIR", root)
        .profile("Release")
        .build();
    println!("cargo:rustc-cfg=nvidia_waveworks_native");
    println!(
        "cargo:rustc-link-search=native={}",
        output.join("lib").display()
    );
    println!("cargo:rustc-link-lib=static=nvidia_waveworks");
    println!("cargo:rustc-link-lib=static=WaveWorks");

    if env::var("CARGO_CFG_TARGET_OS")? == "linux" {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
    Ok(())
}
