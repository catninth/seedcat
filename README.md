# SeedCat

Asztali torrentkliens Windowsra. A felület React, a háttér Rust (Tauri 2), a motor libtorrent.

## Telepítés

A telepítő az aktuális felhasználónak telepít, rendszergazdai jog nem kell hozzá. Eltávolításkor a letöltések és a `%APPDATA%\SeedCat` mappa megmarad.

Ha a `.torrent` fájlokat vagy a magnet-hivatkozásokat már más program nyitja meg, a társítás bekapcsolásakor a Windows alapértelmezett alkalmazásainál kell a SeedCatt kiválasztani.

## Frissítés

A telepített program indulás után, majd hatóránként megnézi, van-e új kiadás. Ha van, a főablak felajánlja; a telepítés leállítja a torrenteket, majd újraindítja a programot. Kézzel a Beállítások első oldalán lehet keresni.

## Fejlesztés

Kell hozzá: Node 24, Rust 1.94 vagy újabb, Visual Studio az „Asztali fejlesztés C++ nyelven” csomaggal és a vcpkg összetevővel.

| Parancs | Mit csinál |
|---|---|
| `npm install` | függőségek telepítése |
| `npm run dev` | a felület böngészőben, próbaadattal |
| `npm run tauri dev` | teljes program |
| `npm run check` | minden ellenőrzés |
| `npm run tauri build` | telepítő, a `src-tauri/target/release/bundle/nsis` mappába |

A böngészős próba a cím paramétereivel állítható, például `?ready&torrents=500&missing=3&update=0.2.0`. Lehetőségek: `ready` (varázsló nélkül), `torrents`, `files`, `open`, `unreadable`, `missing` (darabszám), `failsave`, `update` (felajánlott verzió).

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

### Kiadás

1. A `package.json` és a `src-tauri/Cargo.toml` verzióját együtt kell emelni.
2. A GitHubon a `release` munkafolyamatot kell elindítani, bekapcsolt `publish` mellett. Ez lefuttatja a teszteket, elkészíti és aláírja a telepítőt, majd a `latest.json` fájllal együtt közzéteszi.

A frissítések aláírásához kulcspár kell. A nyilvános része a `src-tauri/tauri.conf.json` `plugins.updater.pubkey` mezőjébe, a titkos része a tároló `TAURI_SIGNING_PRIVATE_KEY` és `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` titkába kerül. Üres `pubkey` mellett a program nem keres frissítést, és a kiadás leáll.
