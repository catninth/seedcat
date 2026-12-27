# A µTorrent `resume.dat` mezői

Lekérdezve: 2026. december. Hivatalos leírás a fájlról nem került elő, ezért **egyik mező sem dokumentált**. Az alábbiak nyílt forrású importálók kódjának olvasásából származnak, valódi fájlon nem lettek kipróbálva.

Biztosság: **T** = több forrás egyezik, **E** = egy forrás, **F** = feltételezés vagy ismeretlen. Több újabb importáló egymást is másolhatta.

## Források

- **BC, BI:** BiglyBT [ResumeConstants.java](https://github.com/BiglySoftware/BiglyBT-plugin-migratetorrentapp/blob/master/src/com/biglybt/plugins/migratetorrentapp/utorrent/ResumeConstants.java) és [TorrentImportInfo.java](https://github.com/BiglySoftware/BiglyBT-plugin-migratetorrentapp/blob/master/src/com/biglybt/plugins/migratetorrentapp/utorrent/TorrentImportInfo.java)
- **BTM:** [bt-migrate](https://github.com/mikedld/bt-migrate/blob/master/Store/uTorrentStateStore.cpp)
- **B2Q:** [bt2qbt transfer.go](https://github.com/rumanzo/bt2qbt/blob/master/internal/transfer/transfer.go)
- **QUI:** [qui utorrent.go](https://github.com/autobrr/qui/blob/master/internal/clientmigrate/utorrent.go)
- **API:** [apitorrent-import](https://github.com/cinderblock/apitorrent/blob/master/crates/apitorrent-import/src/utorrent/mod.rs)
- **BD:** [bdecode.py](https://github.com/brucewayne/bdecode/blob/master/bdecode.py)
- **WUI:** hivatalos [WebUI konstansok](https://github.com/bittorrent/webui/blob/master/constants.js) (az API-t írják le, nem a fájlt)

## Szerkezet

Bencode szótár. A kulcsok a `.torrent` fájlok neve (néha teljes útvonal vagy magnet link), mellettük a `.fileguard` és a `rec` (API, T). A nem BMP karakterek (például emoji) CESU-8 kódolásúak, a sima UTF-8 dekódolás elhasal rajtuk (QUI, API, T).

**`.fileguard`:** ellenőrző összeg, nem torrent (T). A BD szerint a `.fileguard` nélkül bencode-olt teljes szótár SHA-1 értéke nagybetűs hexában (E, nem próbáltuk). Olvasáskor ki kell hagyni a torrentek közül.

## Mezők

| Mező | Jelentés | Egység | Bizt. | Forrás |
|---|---|---|---|---|
| `path` | A tartalom gyökere: többfájlosnál a mappa, egyfájlosnál maga a fájl. A vége eltérhet a torrent nevétől. Többnyire abszolút. | útvonal | T | BC, QUI, API |
| `targets` | Átnevezett vagy áthelyezett fájlok: `[fájlindex, útvonal]` párok. Az index 0-tól indul, a `.torrent` sorrendjében. Az útvonal abszolút vagy a torrentmappához viszonyított. | lista | T | BC, BI, QUI, BTM, B2Q, API |
| `prio` | Fájlonként egy bájt, lásd lejjebb. | bájtsor | T | BC, BI, BTM, QUI, B2Q |
| `have` | Meglévő darabok bittérképe, `ceil(n/8)` bájt. **Alsó bit az első:** a 0. bájt 0. bitje a 0. darab. | bit | T | BC, BTM, QUI, API |
| `started` | Állapot, lásd lejjebb. | szám | T | BC, BI, BTM, QUI, API |
| `uploaded`, `downloaded` | Összes feltöltött és letöltött mennyiség. | bájt | T | BC, BTM, QUI |
| `seedtime` | Seedeléssel töltött idő. | másodperc | T | BC, BI, QUI |
| `runtime` | Futásidő. A seedidőt is tartalmazza. | másodperc | T (egység), a tartalmazás következtetés | BC, QUI |
| `added_on` | Hozzáadás ideje. | Unix-idő, mp | T | BC, BI, BTM, API |
| `completed_on` | Elkészülés ideje, befejezetlennél 0. | Unix-idő, mp | T | BC, BI, BTM, API |
| `labels` | Az összes címke, a `label` értéke is benne van. A `label` az elsődleges. | szöveglista | T | BC, BI, QUI, API |
| `caption` | A listában látható név. | szöveg | T | BC, BI, B2Q |
| `trackers` | Tracker címek. BC és BI beágyazott listát (szinteket) is elfogad, az API szerint lapos. | lista | T (címlista), szintek bizonytalanok | BC, BI, API |
| `relative` | Egész szám. Egyik átnézett importáló sem olvassa. | ismeretlen | F | BC (leírás nélkül) |

További hasznos kulcsok: `info` (20 bájtos v1 infohash, T), `order` (sorszám, kész torrentnél -1, T), `upspeed` és `downspeed` (B/s, ≤0 = nincs, T), `override_seedsettings` és `wanted_ratio` (ezrelék, 1500 = 1,5, T), `wanted_seedtime` (mp, E), `blocksize`, `waste`, `hashfails` (jelentésük bizonytalan). `wanted` nevű kulcs nem került elő.

## `prio`

| Bájt | Jelentés |
|---|---|
| 0 | kihagyva |
| 1–7 | alacsony (a felületi „Alacsony”: 4) |
| 8 | normál |
| 9–15 | magas (a felületi „Magas”: 12) |
| 128 | kihagyva |

A megfigyelt 0, 8, 12, 128 tehát: kihagyva, normál, magas, kihagyva (T). A 0 és a 128 közti különbség ismeretlen. **A 0-t és a 128-at is kihagyottnak kell venni**, van importáló, amely csak az egyiket kezeli. A v2 és hibrid torrentnél fájlonként 2 bájt van, az első számít (B2Q, API).

A WebUI API más skálát használ (0–3, WUI), az nem a fájlé.

## `started`

| Érték | Jelentés | Bizt. |
|---|---|---|
| 0 | leállítva | T |
| 1 | kényszerítve fut | T |
| 2 | elindítva, sorkezelve | T |
| 3 | szüneteltetve | a források eltérnek: a BI futónak veszi |
| egyéb | hiba | E |

## Mit jelent az importra

- A `have` bitsorrendje a libtorrent és a BitTorrent protokoll fordítottja (ott a felső bit az első), átvételnél meg kell fordítani. A forrásegyezés erősebb, mint a „nem dokumentált” állapot sugallja, de a használata előtt valódi fájlon, ellenőrzéssel kell igazolni.
- A seedidőhöz a `seedtime` való. Több egyszerű átalakító a `runtime` értékét írja be helyette, ez hibás.
- A libtorrent `active_time` mezőjébe a `runtime`, a `seeding_time` mezőjébe a `seedtime` illik.
- A `trackers` passkeyt tartalmazhat, a felső szintű kulcsok torrentneveket. Egyik sem kerülhet naplóba.
