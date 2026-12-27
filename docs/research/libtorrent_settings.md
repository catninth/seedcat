# libtorrent 2.1.3 beállítások

Cél: asztali Windows-kliens 100–500 seedelő torrenttel. Az alapértékek a [settings_pack.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/settings_pack.cpp) `v2.1.3` címkéjéből valók, a jelentések a [settings_pack.hpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/include/libtorrent/settings_pack.hpp) leírásaiból. A javaslatok mérnöki becslések, nem mérés eredményei.

## Sor

| Beállítás | Alap | Javaslat | Ok |
|---|---|---|---|
| `active_seeds` | 5 | -1 | A sorban álló torrent szünetel, nem seedel és nem jelentkezik be. |
| `active_downloads` | 3 | 3–5, állítható | Letöltésnél a sor hasznos. |
| `active_limit` | 500 | -1 | Kemény felső korlát, a lassú torrentek is beleszámítanak ([session_impl.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/session_impl.cpp#L4171-L4222)). |
| `active_tracker_limit` | 1600 | -1 | Ennyi torrent jelentkezhet be a trackernél. |
| `active_dht_limit` | 88 | -1 | A privát torrent is fogyaszt a keretből, pedig nem használ DHT-t, így a nyilvánosak kiszorulhatnak. |
| `active_lsd_limit` | 60 | -1 | Ugyanaz az ok. |
| `dont_count_slow_torrents` | igaz | igaz | A forgalom nélküli torrent nem foglal `active_seeds` / `active_downloads` helyet. Emiatt 3-nál több elakadt letöltés is futhat. |
| `auto_manage_prefer_seeds` | hamis | hamis | A letöltés kapja előbb a helyet. |

A `-1` korlátlant jelent: a sorkezelő a negatív értéket a legnagyobb egészre cseréli ([session_impl.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/session_impl.cpp#L4225-L4230)).

Ha a felület seedkorlátot kínál, az `active_seeds`, `active_limit` és `active_tracker_limit` együtt állítandó.

Lassúnak az számít, aminek a sebessége `auto_manage_startup` (60) másodpercig `inactive_up_rate`, illetve `inactive_down_rate` (2048 B/s) alatt van.

## Kapcsolat, lemez, feltöltés

| Beállítás | Alap | Javaslat | Ok |
|---|---|---|---|
| `connections_limit` | 200 | 500 | Torrentenként legalább 2 kapcsolat a kemény minimum, 500 torrentnél a 200 nem tartható. |
| `connection_speed` | 30 /s | 30 | Otthoni routernek elég kíméletes. |
| `file_pool_size` | 40 | 200 | A víruskereső minden fájlbezáráskor vizsgálhat. A `high_performance_seed()` előbeállítás 500-at használ ([session.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/session.cpp)). |
| `disk_io_write_mode` | Windowson `write_through` | marad | A fájlok gyorsítótár nélkül nyílnak, a kész darab kiíródik, a rendszer gyorsítótára nem hízik ([pread_storage.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/pread_storage.cpp#L863-L867)). |
| `disk_write_mode` | `always_mmap_write` | nem kell állítani | Csak az mmap lemezkezelőre hat. Windowson a 2.1 a `pread` kezelőt használja ([session.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/session.cpp#L492-L505)). |
| `aio_threads` / `hashing_threads` | 10 / 1 | marad | Merevlemeznél egy hash-szál a jó. |
| `unchoke_slots_limit` | 8 | 20, feltöltési korlát szerint állítható | 8 hely az egész munkamenetre sok seed mellett kevés. |
| `choking_algorithm` | `fixed_slots_choker` | marad | Kiszámítható. |
| `seed_choking_algorithm` | `round_robin` | marad | Egyenletesen oszt. |
| `num_optimistic_unchoke_slots` | 0 (automatikus) | marad | A helyek 20%-a. |

## Tracker, titkosítás, azonosítás

| Beállítás | Alap | Javaslat | Ok |
|---|---|---|---|
| `stop_tracker_timeout` | 5 s | 5 s | Leállításkor ennyit vár a `stopped` üzenetre. 0 esetén nem küldi el ([torrent.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/torrent.cpp#L3290-L3300)), a tracker pedig tovább hiszi futónak a torrentet, ezért 0 nem használható. |
| `announce_to_all_trackers` | hamis | hamis | A többtrackeres szabvány ([BEP 12](https://www.bittorrent.org/beps/bep_0012.html)) szerinti működés. |
| `announce_to_all_tiers` | hamis | hamis | Az igaz érték a µTorrent viselkedése, a leírás szerint a szabványhoz hamis kell. |
| `out_enc_policy`, `in_enc_policy` | `pe_enabled` | marad | Titkosított és sima kapcsolat is lehet. A `pe_forced` társakat veszítene. |
| `allowed_enc_level` | `pe_both` | marad | |
| `prefer_rc4` | hamis | hamis | A titkosítás processzort és késleltetést visz. |
| `validate_https_trackers` | igaz | igaz | |
| `anonymous_mode` | hamis | hamis | A kliens a saját nevén mutatkozik be. |
| `user_agent` | `libtorrent/<verzió>` | `SeedCat/<verzió> libtorrent/2.1.3` | A program a saját nevén mutatkozik be. |
| `peer_fingerprint` | `-LT2130-` | saját előtag | Ugyanott. |

## Privát torrent: DHT, PEX, LSD

A libtorrent a `.torrent` `private` jelzőjét magától betartja, a munkamenet bekapcsolt `enable_dht` és `enable_lsd` értéke mellett is:

- DHT: privát torrentre nincs bejelentés ([torrent.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/torrent.cpp#L761-L785)).
- LSD: privát torrentre nincs bejelentés ([torrent.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/torrent.cpp#L2982-L2983)).
- PEX: a bővítmény privát torrenthez létre sem jön ([ut_pex.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/ut_pex.cpp#L604-L610)).

A projektszabály kettős biztosítékaként a `disable_dht`, `disable_pex`, `disable_lsd` torrentjelző is beállítható. Magnet linknél a `private` jelző csak a metaadat megérkezése után ismert.

Privát torrentnél a libtorrent a helyi IP-címeket is elküldi a trackernek, ha `anonymous_mode` hamis ([torrent.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/torrent.cpp#L3535-L3545)).

## Torrentszintű prioritás

Nyilvános API-val gyakorlatilag csak a sorrend oldható meg, az is csak letöltésnél.

- A `torrent_handle::set_priority` elavult, és csak `TORRENT_ABI_VERSION == 1` mellett létezik ([torrent_handle.hpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/include/libtorrent/torrent_handle.hpp#L455-L473)). A vcpkg port `deprfun` nélkül 100-as ABI-t fordít ([portfile](https://github.com/microsoft/vcpkg/blob/master/ports/libtorrent/portfile.cmake)), a repó `vcpkg.json` fájlja pedig nem kéri ezt a funkciót.
- A `queue_position` csak a be nem fejezett torrenteknek van. Kész torrentnél nem állítható ([torrent.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/torrent.cpp#L9884-L9890)).
- A seedelők sorrendjét a `seed_rank` adja (nincs-e más seed, hány letöltő van, frissen indult-e), nem a felhasználó ([torrent.cpp](https://github.com/arvidn/libtorrent/blob/v2.1.3/src/torrent.cpp#L10156)).
- Torrentenként nyilvánosan állítható: `set_upload_limit`, `set_max_uploads`, `set_max_connections`, valamint az automatikus sorkezelés ki- és bekapcsolása. Ezekkel a prioritás csak utánozható.
- Fájl- és darabprioritás van (`file_priority`, `piece_priority`), ez a torrenten belül hat.

## Amit még mérni kell

- Memória és processzorhasználat 500 torrenttel.
- `file_pool_size` és `write_through` hatása a feltöltési sebességre, merevlemezen is.
- Hány `stopped` üzenet ér célba 5 másodperc alatt 500 torrent leállításakor.
