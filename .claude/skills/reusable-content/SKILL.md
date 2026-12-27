---
name: reusable-content
description: >-
  Megkeresi, melyik meglévő modul a kért működés gazdája, és eldönti, hogy azt használni,
  a gazdánál bővíteni vagy a kérő funkcióban megírni kell-e. Használd új működésnél,
  funkcionális hibajavításnál, refaktornál és duplikáció vizsgálatánál. Nem kell puszta
  szöveg-, érték- vagy dokumentumjavításhoz.
---

# Reusable-content

Egy képességnek egy gazdája legyen. A helyes gazdánál szükséges változtatás a megoldás
része, de ebből nem következik repórefaktor vagy új infrastruktúra.

## 1. Keresd meg a gazdát

- Válaszd el az elvárt viselkedést a felvetett implementációtól.
- A belépési ponttól kövesd a tényleges hívókat és adatgazdákat. A név nem elég, a kódot
  olvasd el. Az érintett láncot vizsgáld, ne a teljes repót.
- A hibát mutató nézet nem feltétlenül a hiányzó képesség gazdája.
- Külső könyvtárnál a döntő szál-, hiba- és életciklus-garanciát a használt verzió elsődleges
  forrásából ellenőrizd.

| Réteg | Tartalma | Függőségi szabály |
| --- | --- | --- |
| `crates/model` | közös adattípusok | semmitől nem függ |
| `crates/engine` | libtorrent-munkamenet, sor, tárolás | csak a `model`-től függ |
| `crates/transfer` | bencode, import, export | csak a `model`-től függ |
| `crates/logic` | nézettől független működés: szűrés, rendezés, formázás, mezők | csak a `model`-től függ, kinézetet nem tartalmaz |
| `crates/ui` | ablak, elrendezés, rajzolás, bevitel, akadálymentesség | a torrentekről nem tud |
| `src/program.rs`, `src/shell.rs`, `src/registration.rs`, `src/updating.rs` | a motor, a Windows és a frissítő elérése | az előzőeket köti össze |
| `src/components`, `src/features` | a kirajzolt nézetek | a működést a `crates/logic`-ból veszi |

## 2. Döntsd el, hol készül a megoldás

| Helyzet | Teendő |
| --- | --- |
| A képesség kész | Használd. Több meglévő elem összeállítása is újrahasznosítás. |
| Részben kész | A hiányt a gazdánál pótold, hogy a többi hívó is elérje. |
| Új képesség kell, egy hívója van | A kérő funkció mappájában vagy crate-jében marad, elkülönítve. |
| Létezik második hívó | Emeld ki. A kiemelés a két hívó közös kódját törli. |
| Csak a kód alakja hasonló | Tartsd külön. Közösítéshez azonos jelentés és garancia kell. |
| A csere kivált egy régi utat | A régi ugyanabban a változásban törlődik. |

- „Később más is használhatja” nem hívó.
- Nincs előre épített esemény, provider, registry vagy egy megvalósítású interfész.

## 3. Őrizd meg a garanciákat

Közösítés vagy refaktor előtt azonosítsd: ki az adat gazdája, melyik szál hívhatja, milyen
sorrend számít, mi történik hibánál és leálláskor. Aszinkron határ után a torrent közben
eltűnhet; az ottani ellenőrzést ne töröld duplikáció címén.

## 4. Ne adj fölösleges munkát

- Ne válts szálat, ha a hívott API maga ütemez.
- Időzítő helyett a gazda értesítését használd, ha van.
- A változatlan bemenetet a drága lépés előtt ismerd fel: változatlan torrent ne induljon
  el a felület felé.

## 5. Lezárás

- A teszt a szerződést és az érintett hívókat fedje. Új teszthez nevezd meg a hibát,
  amelyet elkapna. A tesztek száma nem bizonyíték.
- Tesztbeli várakozás ne fedjen el hibás sorrendet.
- Az átadásban azt nevezd meg, ami nincs igazolva. A lefordult, a tesztelt és a futás
  közben kipróbált állapotot ne mosd össze.
