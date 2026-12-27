---
name: copy-eligibility
description: >-
  Eldönti, hogy egy felhasználónak látható szövegnek egyáltalán léteznie kell-e (NO_COPY,
  REUSE, REVISE, ADD), mielőtt megfogalmazásra kerülne. Használd minden látható működést
  érintő feladatnál, akkor is, ha csak viselkedést kér: felirat, súgó, tooltip, üzenet,
  aria-label, README írása előtt és a diff átnézésekor.
---

# Szövegjogosultság

A látható szöveg terméktervezés, nem az implementáció mellékterméke. A kérésben szereplő
követelmény nem kérés arra, hogy meg is jelenjen: egy teljes funkció nulla új szöveggel is
elkészülhet.

## 1. Vizsgálat a szöveg megírása előtt

1. **Címzett és pillanat.** Ki találkozik vele, hol, melyik művelet előtt vagy után?
2. **Konkrét szükséglet.** Mi válna nélküle azonosíthatatlanná (művelet), megalapozatlanná
   (döntés), helyrehozhatatlanná (hiba) vagy homályossá (állapot, következmény)? Az, hogy
   „elmagyarázza a funkciót”, nem szükséglet.
3. **Meglévő jelzések.** Megkapja-e ugyanezt abban a pillanatban feliratból, állapotból
   vagy eredményből?
4. **Független indok.** Kellene-e ez a szöveg a fejlesztési beszélgetés nélkül is?

## 2. Döntés

| Döntés | Következmény |
| --- | --- |
| `NO_COPY` | A viselkedés új szöveg nélkül készül el. |
| `REUSE` | Alkalmas meglévő visszajelzés használata, kettőzés nélkül. |
| `REVISE` | Pontatlanná vált vagy félrevezető szöveg javítása helyben. |
| `ADD` | Minimális új szöveg igazolt, kielégítetlen szükségletre. |

Konkrét hiány nélkül a döntés `NO_COPY`. Az elvetett szöveg ne kerüljön át másik felületre.

- Rövid, szokványos műveletfelirat kell. Tooltip ne ismételje a feliratot, alcím ne
  ismételje a képernyőt.
- Sikerüzenet az egyébként nem egyértelmű eredménynél jár. Megerősítés a
  visszafordíthatatlan, költséges vagy meglepő műveletnél.
- Ne hagyd el a műveletnevet, az akadálymentes megfelelőt, a cselekvésre alkalmas
  hibaokot, a bizonytalan eredmény jelzését vagy a következményt közlő figyelmeztetést.
- Letiltott művelet a kudarc pillanatában kaphat rövid okot; állandó szabályösszefoglaló
  nem kell.
- A dokumentáció olvasója más: a szükséges beállítás, előfeltétel és korlát oda való.

## 3. Példák

| Eset | Döntés | Elkapandó hiba |
| --- | --- | --- |
| A lista alapból név szerint rendez, a fejlécen ott a rendezés jele. | `NO_COPY` | „Torrentek – alapból név szerint” cím. |
| A célmappa mező ki van töltve az alapértelmezett mappával. | `NO_COPY` | „Alapból mindig az alapértelmezett mappa szerepel itt.” |
| Az eltávolítás az adatokat is a Lomtárba teszi. | `ADD` a művelet előtt | Figyelmeztetés csak utána, vagy semmi. |
| A fájllista lekérése percekig tarthat. | `ADD` folyamatjelzés és mégse | Néma várakozás, vagy minden belső lépés elbeszélése. |
| Importnál hiányzik egy torrent adatfájlja. | `ADD` a konkrét ok a sorban | „Ismeretlen hiba”. |
| A mentés privát azonosítót tartalmaz. | `ADD` egy figyelmeztetés exportnál | Elhagyás a minimalizmus nevében. |

## 4. A diff átnézése

Minden új szövegnél: a törlése rontaná-e a műveletet, a döntést, a helyreállítást vagy az
akadálymentességet? Ha nem, töröld; ne írd át és ne helyezd át. A hiányzó szükséges
visszajelzést pótold.
