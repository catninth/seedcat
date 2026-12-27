# SeedCat

Asztali torrentkliens Windowsra. A felület React, a háttér Rust (Tauri 2), a motor libtorrent.

## Telepítés

A telepítő az aktuális felhasználónak telepít, rendszergazdai jog nem kell hozzá. Eltávolításkor a letöltések és a `%APPDATA%\SeedCat` mappa megmarad.

Ha a `.torrent` fájlokat vagy a magnet-hivatkozásokat már más program nyitja meg, a társítás bekapcsolásakor a Windows alapértelmezett alkalmazásainál kell a SeedCatt kiválasztani.

## Állapot

A motor, az import és export, a Windows-integráció és a felület logikája kész. Kirajzolt felület még nincs, ezért a program ablaka üres. A felület feladatait a [docs/design_requirements.md](docs/design_requirements.md) írja le, a helye a `src/app.tsx`. Az ikon semleges helykitöltő.

## Fejlesztés

Kell hozzá: Node 24, Rust 1.94 vagy újabb, Visual Studio az „Asztali fejlesztés C++ nyelven” csomaggal és a vcpkg összetevővel.

| Parancs | Mit csinál |
|---|---|
| `npm install` | függőségek telepítése |
| `npm run dev` | a felület belépési pontja böngészőben, próbaadattal |
| `npm run tauri dev` | teljes program |
| `npm run check` | minden ellenőrzés |
| `npm run tauri build` | telepítő, a `src-tauri/target/release/bundle/nsis` mappába |

### Adatmappa és kapcsolók

A telepített program a `%APPDATA%\SeedCat` mappában tárolja az adatait, a fejlesztői a `dev-data` mappában.

| Kapcsoló | Mit csinál |
|---|---|
| `--data-dir <mappa>` | más adatmappával, külön példányként indul |
| `--tray` | a tálcán indul, ablak nélkül; a Windowszal induló program ezt használja |
| `--unregister` | visszavonja az automatikus indítást és a társításokat, majd kilép |

Fejlesztői vagy `--data-dir` kapcsolóval indított példány nem módosítja az automatikus indítást és a társításokat.

### A motor fordítása

A libtorrentet és függőségeit az első Rust-fordítás tölti le és fordítja le a `vcpkg.json` alapján. Internet kell hozzá, 8–10 percig tart, és kb. 1 GB helyet foglal a `vcpkg_installed` mappában. A későbbi fordítások ezt használják.

A `cargo` parancsokat a tárolón belülről kell indítani, mert a statikus futtatókörnyezetet a `.cargo/config.toml` kapcsolja be.

A motor tesztjei:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml -p engine
```
