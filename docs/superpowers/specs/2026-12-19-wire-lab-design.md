# Wire Lab – szabad drótszerkesztő (terv)

Dátum: 2026-12-19. Állapot: jóváhagyva; az 1., 2. és 3. terv (mag és szétbontás, szerkesztő, összeszerelés) kész; a 4. (kapcsolódás, lánc, pánt, rétegek, nyomtatás, animáció) hátra van. A robbantott rajzra még nem kerülnek számok.

## 1. Mi ez és miért

A Bunch-a-Beads programba egy **drótékszer-sandbox** kerül, ahol a felhasználó **bármilyen drótalkatrészt és láncszemet megtervezhet 3D-ben**, anyag és idő pazarlása nélkül.

**Miért:** a felhasználó többnyire **acéldrótból** (1 vagy 1,5 mm) dolgozik, mert ez az a stílus, ami neki fekszik. Az acél nagyon kemény, egyetlen lánc elkészítése napokra tönkreteszi a kezeit, ezért **nem tud próbadarabokat hajlítani**, és nem tud más ötletét sem kipróbálni. A cél, hogy a terv a képernyőn készüljön el, és az első éles darab már jó legyen. A program profi eszköz legyen: a felhasználó később más szerszámokat és anyagokat is vesz, ezért a szerszámok és az anyagok nem rögzítettek.

A mostani **Chain Links** fül (tüskés rúdszem, lánc, pánt, rétegek) ennek egy példája volt. Azt a felhasználó „egy példa szemnek” szánta, de a szemeket neki kell megterveznie.

## 2. Amit a felhasználó mondott (saját szavai szerint)

- „Szabadságot szeretnék anyag és időpazarlás nélkül.” Bármit meg tudjon tervezni, és ne kelljen rendes anyagon tesztelnie.
- Minden láncszem **minden alkatrészét külön** akarja látni, és egy **összeszerelési sorrendet**, amit **ő maga állít össze** tervezés közben.
- Minden alkatrészhez **leírás és vizuális példa**, **méret és hajlítás szövegesen és vizuálisan**. A szöveget **ő írja**, a program **nem ír leírást** („túl sok szabály lenne”, és ő máshogy csinálná).
- Szabad rajz **teljes 3D-ben**, **négy nézettel** (felül, elöl, oldalt, forgatható 3D).
- Kiindulás: **szabad drótdarab** vagy **hurkos rúd**. Alkatrészek: tekercs tüskével, spirál/hullám végű tüske, gyöngy a száron, fűzött gyűrű, kis hurok, és bármi, ami drótból megvalósítható.
- A **kapcsolódási pontokat a felhasználó jelöli ki**.
- **Szétbontás:** a kiegyenesített drót és a kész alkatrész **egymás mellett, egyforma méretben** (C elrendezés), a pontok számai mindkettőn ugyanazok, a hajlítási pontok **mm-ben** a drótvégtől mérve.
- A **tekercs paraméterekkel** készül (menetszám, átmérő…).
- Szerszámai: csípőfogó (vágás), kúpos fogó (pofa kb. 1–10 mm, hajlítás), kombinált fogó.

## 2/b. Fogalmak

- **Alkatrész (part):** egy fizikai darab: **egy összefüggő drót** (pontsor vagy paraméteres alakzat), vagy egy **gyöngy** (nincs vágáshossza, csak mérete). A tekercs és a rúd két külön alkatrész.
- **Szem (link):** alkatrészek egy csoportja, mindegyik **elhelyezéssel** (hely és irány a térben), plusz a kapcsolódási pontok.
- **Lépés (step):** a felhasználó által írt sorrendi egység: minden alkatrészhez megadja, **meddig van kész** (hány hajlítás van meghajlítva; a többi még egyenes), és hol áll. A felhasználó szövege is a lépéshez tartozik.

**Miért kell a „meddig van kész”:** a felhasználó saját sorrendje szerint a rúd egyik hurka előbb készül el, a tekercset ráhúzza, és csak utána hajlítja a másik hurkot. A rúd tehát a lépések között **más alakú**. A félig kész alak a pontsorból számolható: a megadott hajlítás utáni részt kiegyenesítve (egyenesen folytatva) kell mutatni. Ugyanez adja a ráhúzhatóság-ellenőrzés alapját (7. rész).

## 3. Célok, nem célok, anti-célok

**Célok**
- Szabad 3D drótrajz négy nézettel és számmezővel a pontos értékekhez.
- Paraméteres alakzatok: tekercs (tüskével), spirál, hurok, gyűrű, gyöngy. Minden más szabad pontsor.
- Automatikus **vizuális szétbontás** alkatrészenként: kiegyenesített drót mm-skálával és a pontok mm-ben + a kész alkatrész, egymás mellett.
- Felhasználó által szerkesztett **összeszerelési sorrend** és **robbantott rajz** nyilakkal.
- Felhasználó által írt **szöveg** minden alkatrészhez és lépéshez, a tervvel együtt mentve és nyomtatva.
- **Szerkeszthető szerszám- és anyagkönyvtár** (alapértelmezésként a felhasználó szerszámai és az acél).
- Az elkészült szem **láncba, pántba és rétegekbe** rendezhető (lásd 8. rész).

**Nem célok (első kör)**
- A program **nem generál leírást**, sem hajlítási utasítás-szöveget. Mérhető adatot (hossz, szög, sugár) kiírhat, szöveget nem.
- Nincs fizikai szimuláció (rugalmas visszarugózás, feszültség). Legfeljebb jelzés.
- Nem csatlakozó pontként kezelt nyitott horog, S-horog (csak zárt hurok és gyűrű, lásd 8. rész).
- Nem helyettesíti a mostani Chain Links fület, amíg az új nem tudja ugyanazt.

**Anti-célok (kudarc, ha technikailag működik is)**
- Ha a terv a képernyőn jó, a drótból mégis rossz, mert a méret vagy a sorrend hibás. A számoknak pontosnak kell lenniük.
- Ha a felhasználónak a program szabályait kell követnie ahelyett, hogy ő döntene (pl. előírt sorrend, előírt szöveg).
- Ha a kezelés nehézkesebb, mint a drót kézi hajlítása a tervezéshez.

## 4. Megszorítások

- A **core** (`beads-core`) **függőség nélküli** és fordul asztali gépre, wasm-ra és Androidra. A GUI az `egui`, a 3D **szoftveres** (festő-algoritmus, `Tube`, `Scene3d`, `View3d`, `render3d`). Új külső 3D motor nem kerül be.
- A drót vastagságát **mm-ben** kell megadni (a mostani program AWG-ben számol). 1,0 és 1,5 mm acél az elsődleges használat.
- Mentés **egyszerű szövegfájlban**, a meglévő mintára: érték-tartományra szorítva beolvasáskor, serde nélkül.
- Mértékegység: **milliméter**, x jobbra, y lefelé, z a néző felé (mint a ringeknél).
- Meglévő minták újrahasznosítása: `Tube`/`Scene3d`, `ring.rs` segédek (`smooth3`, `prefix3`), az `Anim` animáció és a GIF/PDF/PNG mentés, a `wire_parts.rs` „egy középvonal-út leírása egyszer” elve, a `Metal` és `Inventory`.
- A tesztek a core-ban, az összes új logikára.
- Minden szerkesztés **visszavonható** (a program meglévő visszavonás-mintájára).

## 5. Megközelítések

**A szerkesztés módja (a felhasználó döntött: 2.)**
1. *Egy 3D nézet, húzás a nézet síkjában.* Ismerős, de a mélység egérrel pontatlan, és a saját rajzolóval bonyolult.
2. **Négy nézet egyszerre (felül, elöl, oldalt, 3D előnézet), minden pont húzható bármelyik nézetben, két koordinátát módosítva, plusz számmező.** *Választott.* Pontos, egyértelmű, a meglévő rajzolóval megépíthető.
3. *Külső 3D program (pl. Blender) és import.* Nem a programban tervez, ezért elvetve.

**A modell alapja (az én döntésem, javítható)**
A drót egy **pontsor** (pontok + hajlítási sugár pontonként), mellette **paraméteres alakzatok** (tekercs, spirál, hurok, gyűrű, gyöngy), amelyek maguk állítják elő a pontjaikat. A szöveges hajlítási terv **nincs** a modellben: csak a mért adatok (ívhossz a drótvégtől, hajlítási szög, forgás).

**A mostani kód sorsa (az én döntésem)**
Új modul(ok) a core-ban; a mostani `linkchain`/`strap`/`layers`/`linkanim` **marad**, amíg az új tud mindent. A tüskés rúd **előre elkészített mintaként** bekerül az új szerkesztőbe, így a felhasználó látja, hogyan épül fel.

## 6. A tervezés menete és a kimenet

1. **Szerkesztő:** négy nézet, alkatrész-paletta, szerkesztő panel (pontok koordinátái, paraméterek), szerszám- és anyag-választó.
2. **Szétbontás:** minden alkatrész külön kártya: bal oldalon a **kiegyenesített drót** mm-skálával (a drótvégtől mérve, a végpont választható), a hajlítási pontok mm-ben, számozva; jobb oldalon a **kész alkatrész** ugyanazokkal a számokkal. Mellette a felhasználó **szövege**.
3. **Összeszerelési sorrend:** a felhasználó állítja össze lépésekből (húzható sorrend); minden lépésben: mely alkatrészek vannak jelen, mindegyik **meddig van kész** (félig kész alak is látszik), a felhasználó szövege, és a **robbantott rajz** nyilakkal és számokkal.
4. **Nyomtatható lap** (HTML/PDF): alkatrész-kártyák, robbantott rajz, sorrend, anyag- és vágólista.

## 7. Ellenőrzések (csak geometria, szöveg nélkül)

Jelzés, nem tiltás; a felhasználó dönt.

- A drót **áthalad saját magán** vagy másik alkatrészen (minimális távolság a drótvastagság alá esik).
- A hajlítás sugara **kisebb**, mint a kiválasztott szerszám legkisebb pofa-átmérője engedné (a kúpos fogónál a pofa-átmérő az, ami a sugarat adja; a kombinált fogó éles hajlításhoz).
- **Ráhúzhatóság a lépés sorrendjében:** egy gyűrű vagy tekercs akkor húzható rá a rúdra, ha a rúdnak abban a lépésben van szabad vége, és a rajta át kell húzni a rúdnak az addig meghajlított részét: annak legnagyobb szélessége (pl. kész hurok) kisebb a tekercs belső átmérőjénél. Ez a tüskés szemnél a sorrend fizikai kényszere (a tekercs a második hurok meghajlítása *előtt* húzható rá). Hogy melyik alkatrész van melyiken, a program **geometriából ismeri fel** (a tekercs tengelye a rúd útjára esik, és a belső átmérő nagyobb a rúdénál): a felhasználónak ezt nem kell külön megadnia.
- A kiegyenesített drót **hossza** (vágáshossz) mindig kiírva.

## 8. Kapcsolódás, lánc, pánt, rétegek

- A felhasználó **kapcsolódási pontot jelöl** az alkatrészen: egy **zárt hurok vagy gyűrű**, tengellyel. (Az első körben csak ez.)
- A lánc úgy épül, hogy a következő szem **belépő** pontja a **kilépő** pontra fűződik: a két hurok merőleges egymásra, a középpontok egy sugárnyira vannak. Ez ugyanaz a szabály, amit a mostani `linkchain` használ, csak az alkatrész tetszőleges.
- A mostani pánt (párhuzamos láncok, jump ringekkel) és a rétegek (több lánc, közös kapocs, nyak-ív, csukló-ív) **változatlan elvek szerint** épülnek az új szemre; ezek a későbbi fázisban kerülnek át.

## 9. Fázisok (javasolt sorrend)

1. **Alapmodell és kiegyenesítés:** pontsor, hajlítási adatok (ívhossz, szög, forgás), szerszám- és anyagkönyvtár, mentés, tesztek, szerkesztő nélkül.
2. **Paraméteres alakzatok:** tekercs tüskével, spirál, hurok, gyűrű, gyöngy.
3. **Négynézetes szerkesztő** egy alkatrészre: húzás, számmezők, kijelölés, visszavonás.
4. **Szétbontás** (C elrendezés) és a felhasználói szöveg.
5. **Összeszerelés:** több alkatrész elhelyezése, lépések, robbantott rajz, ráhúzhatóság-ellenőrzés.
6. **Kapcsolódási pontok és lánc**, utána pánt és rétegek az új szemmel.
7. **Nyomtatható lap, animáció/GIF, tüskés minta-szem, dokumentáció.**

## 10. A kivitelezőre marad

- A pontos adatmodell és fájlformátum (a megszorítások szerint).
- A húzás és a nézetek kezelése a meglévő rajzolóban (kijelölés, pont-találat, görgő-zoom, nézet-szinkron).
- A tekercs/spirál/hurok/gyűrű/gyöngy pontos geometriája és a paraméterek tartománya.
- A szétbontás és a robbantott rajz elrendezése, a nyomtatható lap kinézete.
- A ráhúzhatóság-ellenőrzés pontos számítása.
- Az új fül neve és helye a programban.

## 11. Az én döntéseim (a felhasználó átnézheti és felülírhatja)

- A mm-ek **mindig a drót egyik végétől** mérődnek; a végpont **választható**, alapértelmezés az első pont.
- Kapcsolódási pontként **első körben csak zárt hurok és gyűrű**; nyitott horog, S-horog később.
- A mostani Chain Links fül **marad**, amíg az új nem tud mindent.
- A „meddig van kész” egy alkatrésznél a **hajlítások száma** (a drót pontsorában a hajlítási pontok sorrendjében), nem idő vagy szög.
- Egy kapcsolódási pont a **hurok vagy gyűrű alkatrész** egy jelölése; tetszőleges pontsorból jelölt zárt hurok későbbi bővítés.
- A gyöngy nem drót: nincs kiegyenesítése és vágáshossza, a kártyáján csak a mérete és a helye.
