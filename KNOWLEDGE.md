# Tudástár

## Döntések

- **libtorrent 2.1.3**, vcpkg-ból, statikusan linkelve. A Rust-könyvtárakból (librqbit) hiányzik a fájlprioritás, a sor és a titkosítás.
- **Natív felület Tauri és webnézet nélkül.** A kész ablakrendszerek helyett saját, kis `crates/ui` rajzol Direct2D-vel, mert így kevés a függőség, rövid a fordítás, és nincs külön böngészőfolyamat. Mérve ugyanazon a gépen, tiszta kiadási fordítással: 183 helyett 50 másodperc, 401 helyett 239 csomag, 204 helyett 71 MB memória.
- **A felület leíró:** minden változás után a `view` az állapotból újraépíti a nézetet. Az azonosítóval rendelkező elemek fókusza, görgetése és szövegkurzora megmarad.
- **Egy Rust-szál** birtokolja a munkamenetet. A felület üzenetet küld neki, és másodpercenként csak a megváltozott torrenteket kapja meg.
- **`TorrentRecord`** a motor és az import/export közös adatcsomagja. Passkeyt tartalmazhat, ezért nincs `Debug` és `Serialize` megvalósítása.
- **Importált torrent szüneteltetve érkezik**, hogy két kliens ne jelentse egyszerre ugyanazt a torrentet, és privát trackerrel csak a felhasználó döntése után legyen kapcsolat.
- **uTorrent darabtérképe (`have`) nem dokumentált**, ezért nem használjuk. Kész torrentnél fájlméret és mintadarabok, részlegesnél teljes ellenőrzés dönt.
- **uTorrent részfájlja:** a kihagyott fájllal közös darab kihagyott részét a uTorrent a torrent mappájában, a `~uTorrentPartFile_…` nevű fájlban tartja. Enélkül a határdarabok importkor hiányoznának, és a torrent 97–99,9%-on állna. Ellenőrzés vagy indítás után, ha kért határdarab hiányzik, a motor ebből és a lemezen lévő fájlokból összerakja a darabot, és csak egyező SHA-1 esetén adja át a libtorrentnek (`add_piece`). A kihagyott rész a libtorrent saját `.parts` fájljába kerül, ezért a uTorrent részfájlja utána törölhető. A korábban importált torrentek a következő indításkor pótlódnak. A részfájl csak olvasásra nyílik meg. Sikertelen pótlás legközelebb a következő indításkor vagy ellenőrzéskor fut újra.
- **Részfájlból átvett darab felülírással kerül be.** A mentett állapotban késznek jelölt blokkokat a libtorrent alapból kihagyja, és ha azok a lemezen hibásak, a jó adattal kiegészített darab ellenőrzése is elbukik. Bukás után azonnal, egyébként 5, 30 és 120 másodperc múlva próbálja újra a motor, összesen legfeljebb négyszer. Minden indulás és újraellenőrzés új sorozatot kezd. Kivétel: ha egy darab minden blokkja késznek van jelölve, de a `.parts` fájl hiányzik, a libtorrent már betöltéskor hibával megáll, ilyenkor újraellenőrzés kell.
- **A részfájl felépítése:** a fejléc `n` darab little-endian u32, `n = ceil(teljes méret / 65536)`, bejegyzésenként a torrent egy 64 KiB-os blokkja. A 0 hiányzó blokk, `v > 0` esetén a blokk helye `n*4 + (v-1)*65536`. Az utolsó tárolt blokk rövidebb lehet. A név utótagjának jelentése nem ismert, ezért a motor az előtag alapján keres. Egyfájlos torrentnél nincs határdarab, ott nem keres.
- **Írásvédett fájl:** a uTorrent a kész fájlokat írásvédetté teheti, így a közös darabok átvétele és a hibás darab újratöltése sem tudna beléjük írni. A motor a védelmet csak azon a kért fájlon oldja fel, amelynek hiányzik darabja, és csak részfájlból átvett darabnál vagy indított letöltésnél. Ép fájl írásvédett marad. Áthelyezéshez (másik meghajtóra is) és Lomtárba tételhez a Windows nem igényli a feloldást.
- **Sikertelen lemezírás:** a libtorrent a darabot már a sikeres ellenőrzőösszegnél meglévőnek veszi, és késznek jelöli a torrentet. Ha a lemezre írás ezután nem sikerül (például más program zárolja a fájlt), a darab elvész, de a kész állapot hiba nélkül megmarad: ez volt a „Seedelés 99,9%”. Írási hiba után ezért a motor újra letölthetővé teszi az elveszett darabot, minden fájlt kérő torrentnél teljes ellenőrzéssel. A következő írási kísérlet 10 perc múlva vagy a felhasználó indítására jön.
- **Kihagyott fájlú, kész torrent bejelentése:** a libtorrent ilyenkor `event=paused`-ot küld (BEP 21), de előtte nem küld `started`-ot, és `started` nélkül a leállításkor `stopped`-ot sem, így a tracker a leállítás után is aktívnak láthatja. A `PartialSeedPlugin` ezért induláskor `started`-ot kér, és addig ismétli, amíg egy tracker el nem fogadja. A `left` és a statisztika változatlanul a valós érték. A megoldás a libtorrent belső fejléceire épül, verzióváltáskor a részleges seed tesztjeit kell nézni. Ha a `dont_count_slow_torrents` bekapcsol, az inaktív torrent nem kap `tick`-et, ezért az ismétlést akkor újra kell gondolni.
- **Hátralévő idő:** a pillanatnyi sebességgel osztva másodpercenként ugrált. A `Listing` ezért 30 másodperces időállandójú, exponenciálisan súlyozott átlaggal számol. Szimulált, ingadozó sebességnél (±25% szórás, visszaesésekkel) ez a másodpercenkénti változás mediánját 20%-ról 1%-ra vitte, és a feleződő sebességet 48 másodperc alatt követi 20%-os hibán belül. A 60 másodperces átlag alig simább, de kétszer ilyen lassú. Ha 10 másodpercig nem jön adat, az átlag elölről indul.
- **Sorhely** csak várakozó vagy futó letöltésnek van. A szünetelő és a hibás torrentnek a felületen nincs, de az eredeti helyét a libtorrent sora és az adatbázis megőrzi, újraellenőrzéskor is. Az aktív letöltések számába egyik sem számít bele.
- **Sorlimitek:** a libtorrent `active_seeds`, `active_limit` és `active_tracker_limit` értéke együtt állítandó, különben sok seed mellett egy részük csendben nem fut.

- **A libtorrent csak egyszer fordul:** a `vcpkg_installed` mappában a `seedcat_recipe.txt` jelzi, melyik `vcpkg.json` és `ports/` tartalom alapján készült. Amíg egyezik, a build nem indít vcpkg-t. A GitHub ugyanezt a mappát őrzi meg a futások között.
- **vcpkg `builtin-baseline` rögzítve**, mert a Visual Studio beépített alapja csak a libtorrent 2.0.11-et ismeri.
- **Saját libtorrent-recept (`ports/libtorrent`):** a rögzített vcpkg-recept másolata egyetlen eltéréssel, a `short-mapping-name.patch` fájllal. A libtorrent a routeren a teljes `user_agent` értéket írja a portnyitás nevének, külön beállítása nincs. A javítás csak a perjel előtti részt küldi, a protokollal kiegészítve, így a routeren „SeedCat (TCP)” és „SeedCat (UDP)” látszik, a trackerek pedig továbbra is a verziót tartalmazó nevet kapják. A `builtin-baseline` emelésekor a receptet is frissíteni kell.
- **A híd a libtorrent saját fordítási beállításaival készül**, a vcpkg által telepített CMake-fájlból kiolvasva. Eltérő `TORRENT_ABI_VERSION` mellett a közös típusok memóriakiosztása más, és a híd hibajelzés nélkül rossz értékeket olvas (például a trackerek állapotánál).
- **Statikus futtatókörnyezet (`crt-static`)**, így nem kell külön VC++ csomag.
- **Hiányzó vagy megváltozott adatnál** a torrent hibába kerül, nem tölt újra, és a jó resume-fájlt nem írja felül.
- **Hiányzó fájlok figyelése:** a letöltés alatti torrentet másodpercenként, a többit 5 másodpercenként nézi a motor. Hiány csak akkor számít, ha a libtorrent kiírta a memóriában lévő adatot, és a fájl utána sincs meg. Áthelyezés és ellenőrzés közben nincs vizsgálat, a kihagyott fájl nem számít.
- **Megváltozott fájl:** ha a fájlok megvannak, de a méretük vagy ellenőrzéskor a tartalmuk eltér a mentettől, külön hibaszöveg jelzi. Rövid fájl csak akkor hibás, ha már a kiírás kérése előtt is rövid volt: ami közben jött létre, azt a libtorrent még írhatja. A `missing_files` ilyenkor is igaz, így ugyanaz az újratöltés vezet ki belőle, és csak a hibás darabokat tölti le. A kész fájl hosszát a motor maga nézi, mert a libtorrent a megcsonkított fájlt is elfogadta a resume-adattal. Azonos hosszú, de más tartalmat csak ellenőrzés talál meg.
- **Letöltés közben törölt fájlt** a libtorrent a következő íráskor azonnal újra létrehozza, ezért a létezés nem elég: a fájl NTFS-azonosítójának változása is hiányt jelent.
- **Hiány után** az indítás és az újraellenőrzés csak ellenőriz. Akkor folytatódik a torrent, ha minden korábban meglévő darab visszakerült. A hiány ténye (`files_went_missing`) az adatbázisban, a korábbi darabtérkép a resume-fájlban marad, így újraindítás után sem indul újra a letöltés. Új letöltés csak a `download_missing_files` hívására indul, és elérhetetlen meghajtónál hibát ad.
- **Ismert seedek újrafelvétele:** a libtorrent a kész torrentnél kizárja a seedeket a kapcsolatjelöltek közül, és ezt csak kapcsolódáskor számolja újra. Ha a torrent később megint letölt, és csak seedeket ismer, soha nem kapcsolódik. Frissen bontott kapcsolatnál 60 másodpercet vár. Ezért letöltésre váltáskor, ha nincs használható kapcsolat, a motor törli és újra felveszi az ismert peereket. A libtorrent mentett állapotából hiányoznak azok, amelyekkel a legutóbbi kapcsolat hibával bomlott, ezért a motor maga is megjegyzi, kihez tudott kapcsolódni (torrentenként legfeljebb 50 címet, csak a memóriában).
- **`torrent_connect_boost` kikapcsolva:** a libtorrent minden induló torrentnek 30 azonnali kapcsolódást ad, és ezt levonja a közös, másodpercenkénti 30-as keretből. Sok seedelő torrent indulásakor a letöltés így torrentenként nagyjából egy másodpercig nem próbálkozott újabb peerrel. A közös keretből a letöltő torrent 10:1 arányban kap elsőbbséget.
- **Torrentprioritás** sávszélesség-arány is (1:16:128), csak szűk keresztmetszetnél látszik. Kész torrentnek nincs sorhelye.
- **Figyelő port:** a Windows UDP-portokat tarthat fenn. Ilyenkor a motor másik szabad portra vált, a beállítás marad. A `SessionStats.listen_port` a ténylegesen használt port.
- **`TorrentRecord` mezői:** az `id` v1-es infohash kisbetűs hexában, hibridnél is. A `save_path` a gyökérmappa vagy az egyetlen fájl szülőmappája. A `renamed_files` ehhez relatív vagy abszolút. A resume-adattal szemben a rekord mezői az irányadók.
- **`iso_weekdays`:** 1 = hétfő, 7 = vasárnap. Az éjfélen átnyúló sáv a kezdőnaphoz tartozik.
- **`AddRequest.file_priorities`** az előnézet fájljainak sorrendjét követi.
- **`Finished`** azt jelenti, hogy a seedcél teljesült.
- **Csak v2-es torrent** nem kerülhet a saját mentésbe. Az export ezek nevét az `ExportResult.skipped` listában adja vissza.
- **`Settings` mezőinek változásakor** a mentés verzióját is emelni kell, különben a régi mentés hibásnak számít.
- **Megnyitási kérés:** a második indítás az első ablakának adja át a kapcsolóit és a fájljait. Ami a betöltés vége előtt érkezik, sorban vár.
- **Lomtár:** a `trash` 5.4 csak áthelyezni tud, véglegesen törölni nem. Ha az adat nem fér a Lomtárba, vagy a meghajtón nincs Lomtár, hibát ad, és az adat a helyén marad.
- **Társítás és automatikus indítás** a `HKCU` alá kerül. A felülírt értékek a `Software\SeedCat\Replaced` kulcsban várják a visszaállítást. Amit közben más program írt át, ahhoz a visszavonás nem nyúl.
- **Mentésből átvett beállításnál** az indítás, a társítás és a kezdőbeállítás állapota a gépé marad. A mappák csak akkor változnak, ha a gépen léteznek.
- **Leállás:** kilépéskor legfeljebb 20, a Windows leállításakor 4 másodperc. A telepítő nem zárja be a futó programot, hanem megvárja vagy kéri a bezárását.
- **Külön adatmappa külön példány:** az azonosító az adatmappából is készül, így a próbaindítás nem a telepített programnak adja át a kérését.
- **Importnál** a teljes ellenőrzést igénylő torrentek kerülnek a végére, különben merevlemezen a két olvasás egymást lassítja.
- **Frissítő:** a közös `catninth-updater` végzi a keresést, a letöltést és az aláírás ellenőrzését, rögzített commitról. A `latest.json` hiánya (még nincs kiadás) nem hiba. A benne lévő cím a program `REPOSITORY` állandójából készül, mert a frissítő betűre pontos egyezést vár, a GitHub viszont kisbetűsen adja a tároló nevét. Fejlesztői és `--data-dir` példány nem frissít, mert a telepített programot cserélné le.
- **Frissítés telepítése előtt** ugyanaz a leállás fut, mint kilépéskor, és a kilépéssel közös zár (`Closing`) miatt a kettő nem futhat egyszerre. A telepítő már a leállás előtt elindul, de a program kilépéséig vár.
- **A frissítő hibaüzenetei** saját szövegek, a könyvtár angol és címeket tartalmazó hibái nem jutnak a felületre.
- **Kiadási fordítás teljes programra kiterjedő optimalizálás (`lto`) nélkül:** azzal 93 helyett 50 másodperc a tiszta és 51 helyett 6 a módosítás utáni fordítás, a program pedig csak 1 MB-tal nagyobb.
- **Két munkafolyamat:** feltöltéskor csak az ellenőrzés fut, a telepítő a kiadásnál készül. Az ellenőrzés 5 naponta magától is lefut, mert a GitHub a 7 napig nem használt gyorsítótárat törli, és a libtorrent újrafordítása 11 perc.
- **Az aláírást a Tauri parancssori eszköze végzi**, mert a közös frissítő az ő kulcs- és aláírásformátumát olvassa. A programba nem kerül belőle semmi.
- **A telepítő megvárja a kilépést:** frissítéskor legfeljebb 60 másodpercig figyeli a futó program zárját, mert a motor leállása 20 másodperc is lehet.
- **Az ikon** három rajzból áll, mert kis méretben a részletek összefolynak: 16–20, 24–40 és 48 képponttól.
- **A fájllista ikonjai** a kiterjesztésből jönnek (`SHGFI_USEFILEATTRIBUTES`), mert a fájlok a hozzáadásnál még nincsenek a lemezen. Kiterjesztésenként egyszer kérdezzük le a Windowstól. A kis ikon 100%-os nagyításnál éles, fölötte a nagyot kicsinyítjük.

## Kipróbálva

- A libtorrent 2.1.3 a megadott `pieces`, feltöltött mennyiség, seedidő és hozzáadási idő alapján teljes ellenőrzés nélkül seedel (Python-csomaggal, hálózat nélkül).
- **Nagy uTorrent-lista importja** külön profilba, helyi figyelőre cserélt trackerrel: 36 másodperc merevlemezről, minden statisztika, útvonal és kihagyott fájl egyezik, trackerhez egyetlen kapcsolat sem ment. A teljes ellenőrzés után is szünetben marad.
- **Élő letöltés** hivatalos Debian ISO-val: magnetből fájllista, szünet, prioritás, folytatás újraindítás után.

## Nyitott kérdések

- **Adatra váró letöltés a sorban:** az a futó letöltés, amelyik nem kap adatot, elfoglal egy helyet az aktív letöltések közül (`dont_count_slow_torrents = false`), így néhány elakadt torrent megállíthatja a sort. A javaslat a bekapcsolása: a libtorrent a 2 KiB/s alatt letöltő torrentet egy türelmi idő után nem számolja bele. Ára, hogy ilyenkor a beállítottnál több letöltés futhat.
- Engedi-e a kívánt privát tracker ezt a klienst. Átállás előtt a felhasználónak kell megnéznie a tracker szabályzatában.
- **Félig letöltött darab újraindításkor:** a resume-adatban a még ki nem írt blokk nem számít késznek (`unfinished`, 0 kész blokk), ez egészséges letöltésnél is így van. Nagy daraboknál emiatt újraindításkor legfeljebb darabonként a teljes darabméretnyi adat töltődhet le újra.

## Eredet

- A kód a korábbi TorrentKliens `420aaab` commitjából jött át, a kinézet nélkül. A név, az adatmappa, a rendszerleíró kulcsok, a user agent (`SeedCat/…`) és a peer id előtagja (`-SC0100-`) új, ezért a két program egymás mellett is telepíthető. Ugyanazt a privát torrentet egyszerre csak az egyik futtassa.
- **A mentés formátuma és `.tkbackup` végződése változatlan**, így a TorrentKliens mentése a SeedCatbe importálható.
- **A színtéma (`palette`)** a beállításokban szabad szöveg, alapértéke `default`. A motor nem értelmezi; a jelentését a felület adja.
