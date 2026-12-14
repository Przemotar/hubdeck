fn main() {
    // macOS: the small Objective-C helper for sensors and monitor brightness (src/macos/hw.m)
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/macos/hw.m");
        println!("cargo:rerun-if-changed=src/macos/appvolume.m");
        println!("cargo:rerun-if-changed=src/macos/listen.m");
        // built for macOS 12 like the app: what is newer (process taps, 14.2) is weak-linked and
        // checked with @available at run time
        cc::Build::new().file("src/macos/hw.m").file("src/macos/appvolume.m").file("src/macos/listen.m").flag("-fobjc-arc").flag("-mmacosx-version-min=12.0").compile("hubdeck_mac_hw");
        for framework in ["IOKit", "CoreFoundation", "CoreGraphics", "CoreAudio", "AppKit", "Foundation"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        // @available calls __isPlatformVersionAtLeast from clang's own runtime, which rustc does not
        // link: a release build failed with an undefined symbol (session 9). Link it from the clang
        // that built the helper.
        let compiler = cc::Build::new().get_compiler();
        if let Ok(out) = std::process::Command::new(compiler.path()).arg("--print-runtime-dir").output() {
            let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if std::path::Path::new(&dir).join("libclang_rt.osx.a").exists() {
                println!("cargo:rustc-link-search=native={dir}");
                println!("cargo:rustc-link-lib=static=clang_rt.osx");
            }
        }
    }
    // the icons go into the .exe here: tauri_build does not ask to run again when they change, so an
    // incremental build kept the old icon on the desktop and in Explorer (session 40, after the F3 icon)
    for icon in ["icons/icon.ico", "icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns"] {
        println!("cargo:rerun-if-changed={icon}");
    }
    let git = |args: &[&str]| std::process::Command::new("git").args(args).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    // HEAD belongs to the checkout; the branches and packed-refs are in the common directory, which
    // in a git worktree is another folder. Cargo takes a watched path that does not exist for a
    // changed one and built this crate again every time, so only the paths that exist are named
    // (there is no packed-refs until git packs the refs).
    let head = git(&["rev-parse", "--absolute-git-dir"]).map(|dir| format!("{dir}/HEAD"));
    let common = git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    let refs = common.iter().flat_map(|dir| [format!("{dir}/refs/heads"), format!("{dir}/packed-refs")]);
    for path in head.into_iter().chain(refs).filter(|path| std::path::Path::new(path).exists()) {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rustc-env=HUBDECK_COMMIT={}", git(&["rev-parse", "--short", "HEAD"]).unwrap_or_default());
    tauri_build::build()
}
