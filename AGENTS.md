# Projektszabályok

## Commit

- Formátum: `type: short description`. Egyetlen sor, törzs és aláírás (`Co-Authored-By`) nélkül.
- A leírás angol, felszólító módú, kisbetűs, pont nélkül, legfeljebb 72 karakter. Azt írja le, mi változott.
- Egy commit egy összetartozó változás. Commit előtt fusson le a `cargo clippy --workspace --all-targets -- -D warnings` és a `cargo test --workspace`.
- Távoli tárolóba csak külön kérésre kerülhet a repó.

| Típus | Mikor |
|---|---|
| `feat` | új funkció vagy beállítás |
| `fix` | hibajavítás |
| `refactor` | átszervezés, a működés nem változik |
| `style` | csak kinézet vagy formázás |
| `docs` | leírás |
| `test` | teszt, próbaadat |
| `chore` | minden más: beállítás, karbantartás |

## Kód

- Sehol ne legyen komment: se `//`, `/* */`, `#`, `<!-- -->`, se docstring vagy kikapcsolt kódrészlet. A C++ hídra, a Rustra és a beállítófájlokra is érvényes. Kivétel: a generált zárolófájl.
- Ami magyarázatra szorul, azt beszédes név fejezze ki. A használat leírása a `README.md`-be kerül, a döntések és az okok a `KNOWLEDGE.md`-be.
- A felület a motort csak a `src/program.rs`-en keresztül éri el. Lassú művelet a felület szálán nem futhat, az `App::run` viszi háttérbe.

## Felület

- A felület követelményei a [`docs/design_requirements.md`](docs/design_requirements.md)-ben vannak; ha egy működés változik, az is változik.
- A közös elemek a `src/components`-ben, a képernyők a `src/features`-ben vannak. Szín csak a `crates/ui` `theme` moduljának `Tint` értékeiből jöhet, így minden téma és színtéma egyszerre változik.
- A `crates/logic` nem tartalmazhat színt, ikont vagy elrendezést. A `crates/ui` nem ismeri a torrenteket.

## Újrahasznosítás

Új működés, funkcionális hibajavítás vagy refaktor előtt a [`reusable-content`](.claude/skills/reusable-content/SKILL.md) skill szerint kell dönteni.

- Előbb meg kell keresni a képesség meglévő gazdáját. Ha van, azt kell használni vagy ott bővíteni.
- Az első felhasználásnál a kód a kérő funkció saját mappájában marad. Közös helyre a második, már létező hívónál kerül: nézettől független működés a `crates/logic`-ba, kirajzolt elem a `src/components`-be.
- „Később más is használhatja” nem indok. Nincs előre épített bővítési pont és általános `utils` gyűjtő.
- Ha egy megoldás kivált egy másikat, a régi ugyanabban a változásban törlődik.

## Felületi szöveg

Context bleeding: a beszélgetésből, a kérésből vagy a megvalósításból olyan szöveg kerül a felületre, amely a fejlesztőnek szól, nem a felhasználónak. Azért csúszik be, mert íráskor a kérés és a megoldás indoklása van szem előtt. A kérést ezért működéssel kell teljesíteni, nem a felületre írt mondattal.

- Minden új vagy átírt szöveg előtt a [`copy-eligibility`](.claude/skills/copy-eligibility/SKILL.md) skill szerint kell eldönteni, kell-e egyáltalán.
- Próba: ha valaki most nyitja meg először az appot, és nem ismeri sem a beszélgetést, sem a kódot, kell-e neki ez a mondat ahhoz, hogy megértsen egy számot, döntsön vagy lépjen? Ha nem, törlendő.
- Ne kerüljön a felületre:
  - a kérés vagy egy döntés visszamondása, indoklása („alapból mindig az alapértelmezett mappa”, „a seedelés nem áll le magától, mert…”),
  - a kinézet magyarázata („a zöld sáv a kész részt jelöli”). A jel mellé rövid felirat való, vagy érthetőbb megoldás kell,
  - a belső működés („a libtorrent munkamenete elindult”, „az állapotot 5 percenként mentjük”). Az csak akkor maradhat, ha a felhasználónak teendője van vele, vagy más számot lát miatta,
  - másik nézet vagy funkció ajánlása,
  - nyitott kérdés vagy kutatási jegyzet,
  - a fejlesztő vagy az AI első személyben („beállítottam”, „nem mentettem”).
- A mezők súgójára, a hibaüzenetekre, a felugró üzenetekre, a képernyőolvasónak szánt nevekre és leírásokra is érvényes.
- Felületi munka végén a diff minden új szövegét külön, csak ezzel a próbával is át kell olvasni.

## Fájlnevek

- A fájlok és mappák neve angol, kisbetűs; több szónál aláhúzás. Kivétel: `README.md`, `AGENTS.md`, `CLAUDE.md`, `KNOWLEDGE.md`, és amit az eszközök kötnek meg: `.claude/skills`, a Cargo, a GitHub Actions és a vcpkg fájljai.
- A felület és a leírások magyarok, a kód azonosítói angolok.

## Személyes adat

- Ne kerüljön a repóba, tesztbe, példába, képernyőképbe, naplóba vagy commitüzenetbe: passkey, privát tracker címe, valódi `resume.dat` vagy `.torrent`, a felhasználó torrentjeinek neve, felhasználói mappa útvonala. A teszt mesterséges adatot használ.
- A uTorrent mappája (`%APPDATA%\uTorrent`) csak olvasható.

## Torrentszabályok

- Privát torrentnél a DHT, a PEX és az LSD mindig ki van kapcsolva.
- A kliens a saját nevén mutatkozik be, és valós statisztikát jelent.
- Fejlesztés és teszt nem indít privát torrentet, és nem lép kapcsolatba privát trackerrel. Hálózati próba: helyi munkamenetek között, vagy hivatalos Linux ISO-val.
- Importált torrent mindig szüneteltetve érkezik.
- Letöltött adat törlése csak Lomtárba, külön megerősítéssel.
- Fejlesztéskor a program a `dev-data/` mappát használja (`--data-dir`), nem a `%APPDATA%\SeedCat` mappát.
- A hálózatot nyitó próba mindig a `target/debug/seedcat.exe` vagy a `target/release/seedcat.exe` helyéről fusson. A Windows tűzfala elérési út szerint engedélyez, ezért más mappába másolt vagy fordított példány új kérdést és új szabályt hoz létre. Teszt csak a `127.0.0.1` címen indíthat motort.
