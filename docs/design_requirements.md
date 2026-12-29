# A felület feladatai

Ez a leírás azt sorolja fel, mit tud a felület, és mit kell megtartania, ha a kinézete változik. A kinézetről, az elrendezésről, a színekről, az ikonokról és a betűkről nem dönt. Ahol felirat szerepel, az a kódban lévő szöveget idézi, a megfogalmazás változhat.

A nézettől független működés a `crates/logic`-ban van, a kirajzolás a `src/components` és a `src/features` mappában, az elrendezést és a bevitelt a `crates/ui` adja. A felület a motort csak a `src/program.rs`-en keresztül éri el. A program állapota a `src/app.rs`-ben van.

## 1. A program állapotai

| Állapot | Mit kell tudni |
|---|---|
| Betöltés | a beállítások megérkezéséig nincs mit mutatni |
| A beállítások nem tölthetők be | hibaüzenet és újrapróbálás |
| Első indítás | a varázsló nyílik meg, és nem lehet kilépni belőle |
| Főnézet | torrentlista és minden, ami hozzá tartozik |

- Egyszerre egy párbeszéd látszik. Ha több torrent megnyitása érkezik egymás után, sorban következnek.
- Megnyitási kérés jöhet fájlból, magnet linkből, az ablakba ejtett fájlból és a program második indításából. Mind a hozzáadást nyitja meg.
- A háttérben futó műveletek hibája rövid értesítésben jelenik meg.

## 2. Főnézet

### Torrentlista

- Több száz torrentet is akadás nélkül kezel, másodpercenkénti frissítéssel.
- Oszlopok (`TORRENT_COLUMNS`): név, állapot, méret, letöltés, feltöltés, hátralévő idő, arány, sorhely, seedek, peerek, címkék, prioritás, hozzáadva. Alapból rejtve: elkészült, feltöltve, seedidő, célmappa.
- A lista két csoportból áll: felül az éppen letöltés alatt lévők (Letöltés, Adatra vár, Fájllista lekérése), alattuk minden más. Az oszlop szerinti rendezés mindkét csoporton belül érvényes, a csoportok sorrendjén nem változtat.
- A hátralévő idő az elmúlt nagyjából fél perc átlagsebességéből készül, és minél hosszabb, annál nagyobb lépésekre kerekít felfelé. Adatra váró letöltésnél üres. A letöltés oszlopa a pillanatnyi sebességet mutatja.
- Bármelyik oszlop szerint rendezhető, mindkét irányban. Alapból név szerint.
- Az oszlopok szélessége a fejléc szélének húzásával állítható: a húzott szél követi az egeret, a többi oszlop szélessége nem változik. Dupla kattintásra visszaáll az eredeti. A név kitölti a maradék helyet, amíg nincs átméretezve semmi. A név kivételével mindegyik oszlop elrejthető. A szélesség, a láthatóság és a rendezés megmarad.
- Látszik, hogy a torrent privát-e: a lakat a név oszlopának jobb szélén, minden sorban ugyanott van, és az oszlop átméretezésekor vele mozog. A hosszú név a lakat előtt rövidül.
- Kijelölés: egy, több, tartomány, mind, semmi, egérrel és billentyűzettel (`row_selection`).
- Dupla kattintás megnyitja a torrent mappáját.

### Állapot

Minden állapot megkülönböztethető, és nem csak szín jelöli (`status`):

| Állapot | Mikor |
|---|---|
| Letöltés | érkezik adat |
| Adatra vár | letöltene, de 10 másodperce nem jön adat |
| Fájllista lekérése | magnet link után |
| Ellenőrzés, Áthelyezés | a lemezen dolgozik |
| Letöltéshez sorban áll, Seedhez sorban áll | a kettő külön állapot |
| Seedelés | kész és fut |
| Kész | kész és áll |
| Leállítva | félkész és áll |
| Hiba | a hiba szövege jelenik meg az állapot neve helyett |

- Félkész torrentnél látszik a százalék. Hiányzó fájloknál nincs százalék, és az állapot egyértelműen hibát jelez.
- A kényszerített indítás látszik, amíg a torrent fut.

### Szűrés és keresés

- Állapot szerint: összes, letöltés, seedelés, leállítva, hiba. Mindegyiknél látszik a darabszám.
- Címke szerint: minden címke, egy adott címke, címke nélküli, darabszámmal. Ha a kiválasztott címke megszűnik, a szűrő visszaáll.
- Név szerinti keresés, több szóval is. Törölhető.
- A kijelölésből csak a látható torrentekre hat a művelet.

### Üres lista

- Nincs torrent: innen indítható a hozzáadás és az importálás.
- Nincs találat: a szűrők egy lépésben törölhetők.
- A lista nem tölthető be: hibaüzenet.

### Figyelmeztetések

- Nem betölthető torrentek száma. Tudatni kell, hogy a letöltött fájlok megmaradtak, és a torrentet újra hozzá kell adni. Bezárható.
- Hiányzó fájlú torrentek száma. Innen nyílik a hiányzó fájlok ablaka.
- Új verzió: a verziószám, a telepítés, és közben a letöltés állása. Bezárható, az adott verziónál nem jön vissza a következő indításig.

### Összesített adatok

- A torrentek száma és összmérete, kijelölésnél a kijelölteké.
- Teljes letöltési és feltöltési sebesség, korlát esetén a korláttal.
- DHT-csomópontok száma.
- A ténylegesen használt port, vagy az, hogy a beállított port nem nyílt meg.
- Az összes forgalom alakulása az utolsó 5 percben (`rate_history`).

## 3. Műveletek a torrentekkel

A `crates/logic` `commands` modulja adja meg, mi mikor érhető el. Ami nem érhető el, azt a felület jelzi. Mindegyik több kijelölt torrentre is működik, ahol a táblázat mást nem mond.

| Művelet | Megjegyzés |
|---|---|
| Indítás | hiányzó fájlnál a hiányzó fájlok ablaka nyílik meg |
| Kényszerített indítás | a sort megkerüli |
| Leállítás | egy művelet van, külön szünet nincs |
| Prioritás | magas, normál, alacsony; eltérő kijelölésnél nincs kiválasztott érték |
| Mozgatás a sorban | legelőre, előrébb, hátrébb, leghátra |
| Címke | meglévő be- és kikapcsolása, új létrehozása; jelzi, ha csak a kijelöltek egy részén van rajta |
| Sebességkorlát | letöltés és feltöltés külön; az üres mező jelentése: nincs korlát |
| Tracker frissítése | |
| Újraellenőrzés | |
| Áthelyezés | új mappa, az áthelyezendő adat mérete és a szabad hely |
| Hiányzó fájlok | csak akkor, ha van ilyen |
| Mappa megnyitása | egyetlen torrentnél |
| Exportálás | |
| Eltávolítás a listából | a fájlok maradnak |
| Eltávolítás adatokkal | a fájlok a Lomtárba kerülnek |

### Megerősítések

- **Eltávolítás:** megnevezi az érintett torrenteket, és egyértelművé teszi, hogy a fájlok maradnak vagy a Lomtárba kerülnek. Adattörlésnél látszik a méret, és a művelet jól elkülönül a sima eltávolítástól.
- **Hiányzó fájlok:** felsorolja a torrenteket és a mappájukat. Két kimenete van: újratöltés, amely csak a hiányzó részeket hozza le, vagy eltávolítás a listából. Magától egyik sem történik meg.

## 4. Részletek

Egyetlen kijelölt torrentről szól. Több kijelöltnél a darabszám látszik, kijelölés nélkül az, hogy nincs mit mutatni. Elrejthető, a mérete, az állapota és a kiválasztott rész megmarad. Betöltés és hiba is megjeleníthető.

| Rész | Tartalma |
|---|---|
| Fájlok | mappafa mérettel és készültséggel; fájlonként és mappánként kihagyható, és prioritás adható (`file_nodes`) |
| Info | állapot, készültség, letöltve, feltöltve, arány, eldobott adat, seedidő, korlátok, célmappa, teljes méret, darabok, privát-e, dátumok, készítő, megjegyzés, azonosító |
| Peerek | rendezhető lista (`PEER_COLUMNS`), a titkosított kapcsolat jelölésével |
| Trackerek | rendezhető lista (`TRACKER_COLUMNS`), a hibaüzenettel; a cím mindig maszkolt |
| Grafikon | letöltés és feltöltés az utolsó 5 percben, bármely időpont értéke leolvasható; kijelölés nélkül az összes forgalom |

A fájllista a hozzáadásnál és itt ugyanaz az elem (`file_tree`), itt a készültség és a prioritás oszlopa is látszik. A torrent mappájának tartalmával kezdődik, minden mappa csukva indul, a kinyitott nyitva marad, amíg a torrent ki van jelölve. A mappák és a fájlok a Windows saját ikonját kapják kiterjesztés szerint (`FileTree`, `SystemIcon`). Több ezer fájllal is használható, és a részben kiválasztott mappa megkülönböztethető.

## 5. Hozzáadás

1. **Forrás:** magnet link vagy `.torrent` útvonala, tallózással is. Hibás szövegnél üzenet (`parse_source`).
2. **Beolvasás:** magnetnél a fájllista lekérése tovább tarthat, közben megszakítható.
3. **Beállítás**:
   - név, megjegyzés, privát-e,
   - fájlok kiválasztása, mind és egyik sem, a kiválasztottak száma és mérete; fájlonkénti prioritás itt nincs, az a részleteknél állítható,
   - célmappa, alapból az alapértelmezett; látszik a szabad hely, és ha kevés, akkor az is, mennyi hiányzik,
   - prioritás, címkék (meglévőből vagy új), azonnali indítás.
4. Ha a torrent már a listában van, ez látszik, és nem adható hozzá újra.

Hibánál a kitöltött adatok megmaradnak.

## 6. Importálás

A beállításokból, az üres listából és a varázslóból is elérhető.

1. **Forrás:** uTorrent (az adatmappa elhagyható, ekkor a szokásos helyen keres) vagy saját biztonsági mentés.
2. **Előnézet:**
   - lista (`IMPORT_COLUMNS`), soronként kiválasztható; mind és egyik sem,
   - a problémás elemek oka és száma; a mappáján kívülre író torrent külön jelölve, alapból nincs kiválasztva,
   - figyelmeztetés, ha a uTorrent még fut, és újraolvasás,
   - mappacsere régi és új útvonallal, többször is; utána a lista magától újraszámolódik,
   - a listában lévők felülírása, és ha a mentés tartalmaz ilyet, a beállítások átvétele.
3. **Eredmény:** hibátlan importnál nincs külön lépés, elég egy rövid értesítés a darabszámmal. Ha valami kimaradt vagy nem sikerült, látszik, melyik torrent és miért.

Az importált torrentek állnak, amíg a felhasználó el nem indítja őket.

## 7. Exportálás

- Az összes vagy a kijelölt torrentek.
- Formátum: biztonsági mentés, választhatóan a beállításokkal, vagy `.torrent` fájlok egy mappába.
- Az export előtt látszik, hogy a fájl a privát trackerek személyes azonosítóját is tartalmazza, ezért nem adható tovább.
- Siker után értesítés a hellyel. Ha torrentek kimaradtak, a nevük felsorolva látszik.

## 8. Beállítások

A szakaszok és mezőik a `settings_fields`-ben vannak, a varázsló ugyanezeket használja.

| Szakasz | Mezők |
|---|---|
| Megjelenés és indulás | téma (rendszer, világos, sötét), színtéma, indulás a Windowszal, bezáráskor a tálcán marad |
| Mappák | letöltések mappája, külön mappa a félkész letöltéseknek, szabad hely |
| Sebesség és időzítés | letöltési és feltöltési korlát; más korlát megadott időben, napokra |
| Hálózat | port, véletlen port, port megnyitása a routeren (a bejegyzések neve ott „SeedCat (TCP)” és „SeedCat (UDP)”, verziószám nélkül), titkosítás; DHT, PEX, LSD a nyilvános torrentekhez |
| Sor és seedcél | egyszerre futó letöltések és seedek száma; leállás aránynál vagy idő után |
| Társítás | `.torrent` fájlok és magnet linkek megnyitása ezzel a programmal |

- A téma és a színtéma mentés előtt is azonnal látszik, elvetéskor visszaáll (`preview`).
- A választható színtémákat a felület határozza meg, a `palette` mező csak az azonosítójukat tárolja. Ismeretlen azonosítónál az alapértelmezett érvényes.
- A hibás mező a helyén jelez, és megakadályozza a mentést. Ha másik szakaszban van, a felület odavisz (`number_input`, `settings_fields`).
- Az üres korlát jelentése: nincs korlát. A sebességkorlát egész KB/s-ban adható meg. Több torrent eltérő korlátja csak akkor változik, ha a mezőt átírták.
- Látszik a program verziója, és kézzel is kereshető frissítés. A keresés és a telepítés hibája itt jelenik meg.
- Mentési hibánál az üzenet látszik, a beírt értékek megmaradnak.
- Innen indítható az importálás, az összes torrent exportálása és a beállítási varázsló. Mentetlen módosításnál egyik sem nyílik meg, és a módosítás megmarad.

## 9. Beállítási varázsló

- Lépései: a beállítások hat szakasza, importálás, összegzés.
- Előre, vissza és a már elért lépésekre közvetlenül is lehet lépni.
- Minden lépés kihagyható, ekkor az eredeti érték marad.
- Hibátlan import után magától az összegzésre lép.
- Az összegzés minden beállítást felsorol (`summary_rows`), és mindegyik szakaszhoz vissza lehet menni. A színtéma nevét a felület teszi hozzá.
- Később a beállításokból is megnyitható, ekkor megszakítható.

## 10. További belépési pontok a főnézetből

Hozzáadás, téma váltása, beállítások.

## 11. Billentyűk

| Billentyű | Művelet |
|---|---|
| Ctrl+O | hozzáadás |
| Ctrl+V | magnet link hozzáadása, ha nem szövegmezőben történik |
| Ctrl+F | keresés |
| nyilak, PageUp, PageDown, Home, End | mozgás; Shifttel tartomány, Ctrllal kijelölés nélkül |
| Szóköz | az aktuális sor kijelölésének váltása |
| Ctrl+A, Esc | mindent kijelöl, kijelölés törlése |
| Ctrl+Fel, Ctrl+Le | mozgatás a sorban |
| Enter | mappa megnyitása |
| Shift+F10, Menü | a kijelölt torrentek műveletei, bárhol van a fókusz; kijelölés nélkül értesítés kéri a kijelölést |
| Del, Shift+Del | eltávolítás a listából, adatokkal együtt |

Nyitott párbeszéd alatt a fenti gyorsbillentyűk nem hatnak a főnézetre.

## 12. Általános elvárások

- Billentyűzetnél a gombok és mezők fókusza keretet kap, a táblázatok nem. A torrentlistában az aktuális sor jelölése látszik.
- Minden művelet egér nélkül is elérhető. Párbeszéd bezárása után a fókusz visszakerül oda, ahonnan nyílt, vagy a listára.
- Képernyőolvasóval is érthető: a vezérlőknek van nevük, a változó állapot bejelentődik.
- Világos és sötét témában is olvasható, a hiba és a kijelölés mindkettőben felismerhető.
- A hosszú nevek és útvonalak teljes szövege is elérhető.
- Kis ablakban is használható.
- Folyamatban lévő műveletnél látszik, hogy dolgozik, és nem indítható el kétszer.
- A számok, dátumok és mértékegységek magyar formában jelennek meg (`format`).

## 13. Tálca és ablak

- Tálcamenü: megnyitás, összes leállítása, összes indítása, kilépés.
- Bezáráskor a beállítástól függően a tálcára kerül vagy kilép. A Windowszal induló program ablak nélkül indul.
- Az ikon az `assets/seedcat.ico`.
