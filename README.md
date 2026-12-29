# SeedCat

Asztali torrentkliens Windowsra, Rustban. A felületet közvetlenül a Windows rajzolja (Direct2D), a motor libtorrent.

## Telepítés

A telepítő az aktuális felhasználónak telepít, rendszergazdai jog nem kell hozzá. Eltávolításkor a letöltések és a `%APPDATA%\SeedCat` mappa megmarad.

Ha a `.torrent` fájlokat vagy a magnet-hivatkozásokat már más program nyitja meg, a társítás bekapcsolásakor a Windows alapértelmezett alkalmazásainál kell a SeedCatt kiválasztani.

## Frissítés

A telepített program indulás után, majd hatóránként megnézi, van-e új kiadás. Ha van, a főablak felajánlja; a telepítés leállítja a torrenteket, majd újraindítja a programot. Kézzel a Beállítások első oldalán lehet keresni.

## Fejlesztés

Kell hozzá: Rust 1.95 vagy újabb, Visual Studio az „Asztali fejlesztés C++ nyelven” csomaggal és a vcpkg összetevővel. A telepítőhöz [Inno Setup 6](https://jrsoftware.org/isdl.php).

| Parancs | Mit csinál |
|---|---|
| `cargo run` | a program, a `dev-data` mappával |
| `cargo clippy --workspace --all-targets -- -D warnings` | kódellenőrzés |
| `cargo test --workspace` | minden teszt |
| `cargo build --release` | kiadási program: `target/release/seedcat.exe` |
| `ISCC.exe installer\seedcat.iss` | telepítő a kiadási programból, a `target/installer` mappába |

A képernyők képként is menthetők, próbaadattal:

```powershell
$env:SEEDCAT_SCREENS = "target\screens"; cargo test --bin seedcat screens
```

### Adatmappa és kapcsolók

A telepített program a `%APPDATA%\SeedCat` mappában tárolja az adatait, a fejlesztői a `dev-data` mappában.

| Kapcsoló | Mit csinál |
|---|---|
| `--data-dir <mappa>` | más adatmappával, külön példányként indul |
| `--tray` | a tálcán indul, ablak nélkül; a Windowszal induló program ezt használja |
| `--unregister` | visszavonja az automatikus indítást és a társításokat, majd kilép |

Fejlesztői vagy `--data-dir` kapcsolóval indított példány nem módosítja az automatikus indítást és a társításokat.

### A motor fordítása

A libtorrentet és függőségeit az első Rust-fordítás tölti le és fordítja le a `vcpkg.json` és a `ports/` mappa alapján. Internet kell hozzá, 8–10 percig tart, és kb. 1 GB helyet foglal a `vcpkg_installed` mappában. A későbbi fordítások ezt használják.

A `cargo` parancsokat a tárolón belülről kell indítani, mert a statikus futtatókörnyezetet a `.cargo/config.toml` kapcsolja be.

A motor tesztjei:

```powershell
cargo test -p engine
```

### Kiadás

1. A `Cargo.toml` `version` mezőjét kell emelni.
2. A GitHubon a `release` munkafolyamatot kell elindítani, bekapcsolt `publish` mellett. Ez lefuttatja a teszteket, elkészíti, kipróbálja és aláírja a telepítőt, majd a `latest.json` fájllal együtt közzéteszi. Kikapcsolt `publish` mellett a telepítő csak a futás mellékleteként érhető el.

Feltöltéskor a `build` munkafolyamat csak a kódellenőrzést és a teszteket futtatja.

A frissítések aláírásához kulcspár kell. A nyilvános része a `src/updating.rs` `PUBLIC_KEY` értéke, a titkos része a tároló `TAURI_SIGNING_PRIVATE_KEY` és `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` titkában van.
