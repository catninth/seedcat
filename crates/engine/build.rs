use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const TRIPLET: &str = "x64-windows-static-release";
const SYSTEM_LIBRARIES: [&str; 9] = ["advapi32", "bcrypt", "crypt32", "dbghelp", "gdi32", "iphlpapi", "mswsock", "user32", "ws2_32"];
const LIBRARY_TARGETS: &str = "share/LibtorrentRasterbar/LibtorrentRasterbarTargets.cmake";
const DEFINITIONS: [(&str, Option<&str>); 2] = [("NOMINMAX", None), ("_WIN32_WINNT", Some("0x0A00"))];
const COMPILER_FLAGS: [&str; 5] = ["/EHsc", "/bigobj", "/permissive-", "/utf-8", "/Zc:__cplusplus"];

fn main() {
    let features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();
    assert!(
        features.split(',').any(|feature| feature == "crt-static"),
        "a .cargo/config.toml crt-static beállítása hiányzik; a cargo a repó mappájából indítandó"
    );
    let engine = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = engine.ancestors().nth(2).unwrap().to_path_buf();
    let installed = install_libtorrent(&root);

    let mut build = cxx_build::bridge("src/bridge.rs");
    build.files(["cpp/file_index.cpp", "cpp/partial_seed_plugin.cpp", "cpp/priority_plugin.cpp", "cpp/session.cpp", "cpp/torrent_data.cpp"]).include(&engine).std("c++17").warnings(false);
    build.flag(format!("/external:I{}", installed.join("include").display())).flag("/external:W0");
    for flag in COMPILER_FLAGS {
        build.flag(flag);
    }
    for (name, value) in DEFINITIONS {
        build.define(name, value);
    }
    for (name, value) in library_definitions(&installed) {
        build.define(&name, value.as_deref());
    }
    build.compile("engine-bridge");
    link_libraries(&installed.join("lib"));

    println!("cargo::rerun-if-changed=src/bridge.rs");
    println!("cargo::rerun-if-changed=cpp");
    println!("cargo::rerun-if-changed={}", root.join("vcpkg.json").display());
    println!("cargo::rerun-if-changed={}", root.join("ports").display());
    println!("cargo::rerun-if-changed={}", installed.join("lib").display());
}

fn library_definitions(installed: &Path) -> Vec<(String, Option<String>)> {
    let targets = fs::read_to_string(installed.join(LIBRARY_TARGETS)).expect("a libtorrent beállításai nem olvashatók");
    let (_, definitions) = targets.split_once("INTERFACE_COMPILE_DEFINITIONS \"").expect("a libtorrent fordítási beállításai hiányoznak");
    let definitions: Vec<_> = definitions
        .split('"')
        .next()
        .unwrap_or_default()
        .split(';')
        .filter(|definition| !definition.contains('$'))
        .map(|definition| match definition.split_once('=') {
            Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
            None => (definition.to_owned(), None),
        })
        .collect();
    assert!(definitions.iter().any(|(name, _)| name == "TORRENT_ABI_VERSION"), "a libtorrent felületének verziója ismeretlen");
    definitions
}

fn library_recipe(root: &Path, port: &Path) -> Vec<u8> {
    let mut files: Vec<_> = port.read_dir().expect("a libtorrent receptje nem olvasható").map(|entry| entry.unwrap().path()).collect();
    files.sort();
    files.insert(0, root.join("vcpkg.json"));
    files.iter().flat_map(|file| fs::read(file).expect("a libtorrent receptje nem olvasható")).collect()
}

fn install_libtorrent(root: &Path) -> PathBuf {
    let install_root = root.join("vcpkg_installed");
    let installed = install_root.join(TRIPLET);
    let stamp = installed.join("seedcat_recipe.txt");
    let ports = root.join("ports");
    let recipe = library_recipe(root, &ports.join("libtorrent"));
    if fs::read(&stamp).is_ok_and(|built| built == recipe) {
        return installed;
    }
    let status = Command::new(find_vcpkg())
        .args(["install", "--no-print-usage", "--clean-after-build", "--triplet", TRIPLET, "--host-triplet", TRIPLET])
        .arg(format!("--x-manifest-root={}", root.display()))
        .arg(format!("--x-install-root={}", install_root.display()))
        .arg(format!("--overlay-ports={}", ports.display()))
        .current_dir(root)
        .status()
        .expect("a vcpkg nem indult el");
    assert!(status.success(), "a libtorrent fordítása nem sikerült");
    fs::write(stamp, recipe).expect("a libtorrent mappája nem írható");
    installed
}

fn find_vcpkg() -> PathBuf {
    println!("cargo::rerun-if-env-changed=VCPKG_INSTALLATION_ROOT");
    if let Some(folder) = env::var_os("VCPKG_INSTALLATION_ROOT") {
        return PathBuf::from(folder).join("vcpkg.exe");
    }
    let program_files = env::var("ProgramFiles(x86)").expect("hiányzik a ProgramFiles(x86) változó");
    let output = Command::new(Path::new(&program_files).join("Microsoft Visual Studio/Installer/vswhere.exe"))
        .args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.Vcpkg", "-property", "installationPath", "-utf8"])
        .output()
        .expect("a Visual Studio telepítője nem található");
    let installation = String::from_utf8(output.stdout).expect("a vswhere válasza nem UTF-8");
    let vcpkg = Path::new(installation.trim()).join("VC/vcpkg/vcpkg.exe");
    assert!(vcpkg.is_file(), "a Visual Studio vcpkg összetevője nincs telepítve");
    vcpkg
}

fn link_libraries(folder: &Path) {
    println!("cargo::rustc-link-search=native={}", folder.display());
    for entry in folder.read_dir().expect("a lefordított könyvtárak mappája nem olvasható") {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "lib") {
            println!("cargo::rustc-link-lib=static={}", path.file_stem().unwrap().to_str().unwrap());
        }
    }
    for library in SYSTEM_LIBRARIES {
        println!("cargo::rustc-link-lib={library}");
    }
}
