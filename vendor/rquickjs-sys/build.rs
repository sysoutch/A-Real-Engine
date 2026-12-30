#![allow(clippy::uninlined_format_args)]
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self},
};

/// Clang in its form for Windows. It makes QuickJS about a quarter faster than
/// Microsoft's compiler, which has no computed gotos. A `CC` that somebody chose comes
/// first, and `QUICKJS_WITHOUT_CLANG` turns this off.
fn clang_for_windows() -> Option<PathBuf> {
    let target = env::var("TARGET").ok()?;
    let chosen = [
        "CC".to_string(),
        format!("CC_{target}"),
        format!("CC_{}", target.replace('-', "_")),
        "TARGET_CC".to_string(),
        "QUICKJS_WITHOUT_CLANG".to_string(),
    ];
    for name in &chosen {
        println!("cargo:rerun-if-env-changed={name}");
    }
    // Only where it runs itself: for others, `cc` knows better.
    if !target.ends_with("windows-msvc")
        || env::var("HOST").ok()? != target
        || chosen.iter().any(|name| env::var_os(name).is_some())
    {
        return None;
    }
    let on_path = env::var_os("PATH")
        .into_iter()
        .flat_map(|all| env::split_paths(&all).collect::<Vec<_>>());
    let installed =
        env::var_os("ProgramFiles").map(|programs| Path::new(&programs).join("LLVM/bin"));
    let found = on_path
        .chain(installed)
        .map(|folder| folder.join("clang-cl.exe"))
        .find(|file| file.is_file());
    // The one that can be installed along with Visual Studio.
    let found = found.or_else(|| {
        cc::windows_registry::find_tool(&target, "clang-cl.exe")
            .map(|tool| tool.path().to_path_buf())
    })?;
    // One that is broken or cannot run here is as good as none.
    let runs = process::Command::new(&found)
        .arg("--version")
        .output()
        .is_ok_and(|said| said.status.success());
    runs.then_some(found)
}

fn main() {
    #[cfg(feature = "logging")]
    pretty_env_logger::init();

    let features = [
        "bindgen",
        "update-bindings",
        "dump-bytecode",
        "dump-gc",
        "dump-gc-free",
        "dump-free",
        "dump-leaks",
        "dump-mem",
        "dump-objects",
        "dump-atoms",
        "dump-shapes",
        "dump-module-resolve",
        "dump-promise",
        "dump-read-object",
        "disable-assertions",
    ];

    for feature in &features {
        println!("cargo:rerun-if-env-changed={}", feature_to_cargo(feature));
    }
    println!("cargo:rerun-if-env-changed=CARGO_CFG_SANITIZE");
    for part in ["build.rs", "quickjs.bind.h", "quickjs"] {
        println!("cargo:rerun-if-changed={part}");
    }

    let src_dir = Path::new("quickjs");

    let out_dir = env::var("OUT_DIR").expect("No OUT_DIR env var is set by cargo");
    let out_dir = Path::new(&out_dir);

    let header_files = [
        "builtin-array-fromasync.h",
        "builtin-iterator-zip-keyed.h",
        "builtin-iterator-zip.h",
        "cutils.h",
        "dtoa.h",
        "libregexp-opcode.h",
        "libregexp.h",
        "libunicode-table.h",
        "libunicode.h",
        "list.h",
        "quickjs-atom.h",
        "quickjs-opcode.h",
        "quickjs-c-atomics.h",
        "quickjs.h",
    ];

    let source_files = ["libregexp.c", "libunicode.c", "quickjs.c", "dtoa.c"];

    #[allow(unused_mut)]
    let mut defines: Vec<(String, Option<&str>)> = vec![("_GNU_SOURCE".into(), None)];

    #[cfg(feature = "disable-assertions")]
    defines.push(("NDEBUG".into(), None));

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();

    let mut builder = cc::Build::new();
    builder
        .warnings(false)
        .extra_warnings(false)
        .flag_if_supported("-Wno-implicit-const-int-float-conversion")
        //.flag("-Wno-array-bounds")
        //.flag("-Wno-format-truncation")
        ;

    let clang = clang_for_windows();
    if let Some(clang) = &clang {
        builder.compiler(clang);
    }

    match env::var("CARGO_CFG_SANITIZE").as_deref() {
        Ok("address") => {
            builder
                .flag("-fsanitize=address")
                .flag("-fno-sanitize-recover=all")
                .flag("-fno-omit-frame-pointer");
        }
        Ok("memory") => {
            builder
                .flag("-fsanitize=memory")
                .flag("-fno-sanitize-recover=all")
                .flag("-fno-omit-frame-pointer");
        }
        Ok("thread") => {
            builder
                .flag("-fsanitize=thread")
                .flag("-fno-sanitize-recover=all")
                .flag("-fno-omit-frame-pointer");
        }
        Ok(x) => println!("cargo:warning=Unsupported sanitize_option: '{x}'"),
        _ => {}
    }

    let bindgen_cflags = vec![];

    if target_os == "windows" {
        // The flags follow the compiler, not the target: plain clang targeting MSVC (`CC=clang`)
        // takes GNU-style flags, and reads `/std:c11` as a file name.
        builder.define("WIN32_LEAN_AND_MEAN", None);
        if clang.is_some() {
            builder.flag("/std:c11");
        } else if builder.get_compiler().is_like_msvc() {
            builder.flag("/std:c11").flag("/experimental:c11atomics");
        } else {
            builder.flag("-std=c11");
        }
    }

    println!("cargo:rerun-if-env-changed=QUICKJS_SAMPLER");
    if env::var_os("QUICKJS_SAMPLER").is_some() {
        builder.define("QUICKJS_SAMPLER", None);
    }

    if clang.is_some() {
        with_profile(&mut builder);
    }

    for file in source_files.iter().chain(header_files.iter()) {
        fs::copy(src_dir.join(file), out_dir.join(file))
            .expect("Unable to copy source; try 'git submodule update --init'");
    }
    fs::copy("quickjs.bind.h", out_dir.join("quickjs.bind.h")).expect("Unable to copy source");

    // generating bindings
    bindgen(
        out_dir,
        out_dir.join("quickjs.bind.h"),
        &defines,
        bindgen_cflags,
    );

    for (name, value) in &defines {
        builder.define(name, *value);
    }

    for src in &source_files {
        builder.file(out_dir.join(src));
    }

    builder.compile("libquickjs.a");

    // On targets without 64-bit atomics (e.g. armhf), emit `-latomic`,
    // otherwise __atomic_fetch_sub_8 and friends are undefined.
    let has_atomic64 = env::var("CARGO_CFG_TARGET_HAS_ATOMIC")
        .map(|v| v.split(',').any(|s| s == "64"))
        .unwrap_or(false);
    if !has_atomic64 && target_os == "linux" {
        println!("cargo:rustc-link-lib=atomic");
    }
}

/// How often each part of QuickJS runs in a game, recorded by `quickjs/profile.md`.
/// Clang puts what runs all the time together, and guesses the ways through it better.
fn with_profile(builder: &mut cc::Build) {
    println!("cargo:rerun-if-env-changed=QUICKJS_RECORD");
    println!("cargo:rerun-if-changed=quickjs/games.profdata");
    // Without the folder in the names of functions, as that is another one for everybody.
    let names = ["/clang:-mllvm", "/clang:-static-func-full-module-prefix=false"];
    if let Ok(folder) = env::var("QUICKJS_RECORD") {
        builder.flags(names);
        builder.flag(format!("/clang:-fprofile-generate={folder}"));
        // The part of Clang that writes the file in the end.
        let libraries = env::var("QUICKJS_RECORD_LIBRARIES").expect("the folder of clang_rt.profile-x86_64.lib");
        println!("cargo:rustc-link-search=native={libraries}");
        println!("cargo:rustc-link-lib=static=clang_rt.profile-x86_64");
        return;
    }
    let profile = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("quickjs/games.profdata");
    let flag = format!("/clang:-fprofile-use={}", profile.display());
    // Another version of Clang may not be able to read it.
    if profile.exists() && builder.is_flag_supported(&flag).unwrap_or(false) {
        builder.flags(names).flag(flag);
    }
}

fn feature_to_cargo(name: impl AsRef<str>) -> String {
    format!("CARGO_FEATURE_{}", feature_to_define(name))
}

fn feature_to_define(name: impl AsRef<str>) -> String {
    name.as_ref().to_uppercase().replace('-', "_")
}

#[cfg(not(feature = "bindgen"))]
fn bindgen<'a, D, H, X, K, V>(out_dir: D, _header_file: H, _defines: X, _add_cflags: Vec<String>)
where
    D: AsRef<Path>,
    H: AsRef<Path>,
    X: IntoIterator<Item = &'a (K, Option<V>)>,
    K: AsRef<str> + 'a,
    V: AsRef<str> + 'a,
{
    let target = env::var("TARGET").unwrap();

    if !Path::new("./")
        .join("src")
        .join("bindings")
        .join(format!("{}.rs", target))
        .canonicalize()
        .map(|x| x.exists())
        .unwrap_or(false)
    {
        println!(
            "cargo:warning=rquickjs probably doesn't ship bindings for platform `{}({})`. try the `bindgen` feature instead.",
            target,
            env::var("BUILD_TARGET").unwrap_or("n/a".into())
        );
    }

    let bindings_file = out_dir.as_ref().join("bindings.rs");

    fs::write(
        bindings_file,
        format!(
            r#"macro_rules! bindings_env {{
                ("TARGET") => {{ "{target}" }};
            }}"#
        ),
    )
    .unwrap();
}

#[cfg(feature = "bindgen")]
fn bindgen<'a, D, H, X, K, V>(out_dir: D, header_file: H, defines: X, add_cflags: Vec<String>)
where
    D: AsRef<Path>,
    H: AsRef<Path>,
    X: IntoIterator<Item = &'a (K, Option<V>)>,
    K: AsRef<str> + 'a,
    V: AsRef<str> + 'a,
{
    let out_dir = out_dir.as_ref();
    let header_file = header_file.as_ref();

    let target = env::var("TARGET").unwrap();
    let host = env::var("HOST").unwrap();

    // When cross-compiling with the `macro` feature, sys also gets built for the host.
    // If LIBCLANG_PATH points at the cross toolchain (e.g. Android NDK), that host build
    // generates mismatched bindings, so reuse the bundled binding for the host instead.
    // `update-bindings` still regenerates.
    if target == host && env::var("CARGO_FEATURE_UPDATE_BINDINGS").is_err() {
        let bundled = Path::new("src")
            .join("bindings")
            .join(format!("{}.rs", target));
        if bundled.exists() {
            println!(
                "cargo:warning=using bundled bindings for host target `{}` instead of running bindgen (enable the `update-bindings` feature to regenerate)",
                target
            );
            fs::copy(&bundled, out_dir.join("bindings.rs"))
                .expect("Unable to copy bundled bindings");
            return;
        }
    }

    let mut cflags = add_cflags;

    //format!("-I{}", out_dir.parent().display()),

    for (name, value) in defines {
        cflags.push(if let Some(value) = value {
            format!("-D{}={}", name.as_ref(), value.as_ref())
        } else {
            format!("-D{}", name.as_ref())
        });
    }

    let builder = bindgen_rs::Builder::default()
        .use_core()
        .detect_include_paths(true)
        .clang_arg("-xc")
        .clang_arg("-v")
        .clang_args(cflags)
        .size_t_is_usize(false)
        .header(header_file.display().to_string())
        .allowlist_type("JS.*")
        .allowlist_function("js.*")
        .allowlist_function("JS.*")
        .allowlist_function("__JS.*")
        .allowlist_var("JS.*")
        .opaque_type("FILE")
        .blocklist_type("FILE")
        .blocklist_function("JS_DumpMemoryUsage");

    let bindings = builder.generate().expect("Unable to generate bindings");

    let bindings_file = out_dir.join("bindings.rs");

    bindings
        .write_to_file(&bindings_file)
        .expect("Couldn't write bindings");

    // Special case to support bundled bindings
    if env::var("CARGO_FEATURE_UPDATE_BINDINGS").is_ok() {
        let dest_dir = Path::new("src").join("bindings");
        fs::create_dir_all(&dest_dir).unwrap();

        let dest_file = format!("{}.rs", env::var("TARGET").unwrap());
        fs::copy(&bindings_file, dest_dir.join(dest_file)).unwrap();
    }
}
