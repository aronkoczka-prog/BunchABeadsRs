# Wire Lab – 2. terv: a négynézetes szerkesztő Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Wire Lab fülön a terv **szerkeszthető**: négy nézet (felül, elöl, oldalt, forgatható 3D), a pontok húzhatók bármelyik nézetben és számmezőkkel is állíthatók, alkatrészek adhatók hozzá és törölhetők, minden módosítás visszavonható, a terv mentődik és megnyitható.

**Architecture:** A szerkesztés **logikája a `beads-core/src/lab/`-ban** van (nézetek vetítése, elhelyezés oda-vissza, szerkesztő műveletek, találat-keresés, visszavonás, a terv 3D képe), tesztelhetően, felület nélkül. A felület (`beads-app/src/app/lab_tab.rs`, + új `lab_editor.rs`) csak rajzol és továbbítja az egérműveleteket ezekhez a függvényekhez.

**Tech Stack:** Rust, egui/eframe (a meglévő), a meglévő szoftveres 3D (`Scene3d`, `View3d`, `paint_scene`), szöveges mentés.

**Spec:** `docs/superpowers/specs/2026-12-19-wire-lab-design.md` (6. rész: szerkesztő; 3. rész: visszavonás). Előző terv: `docs/superpowers/plans/2026-12-19-wire-lab-core.md` (kész, a `main`-en).

> **A sorozat része (2/4).** Utána: 3. terv a lépések, a „meddig van kész" állapot, a robbantott rajz és a geometriai ellenőrzések; 4. terv a kapcsolódási pontok, lánc/pánt/rétegek az új szemmel, nyomtatás, animáció. A szerszám- és anyagkönyvtár **szerkesztő felülete** egy későbbi tervre marad (itt az alapkönyvtárat használjuk).
>
> **Indulás előtt:** hozz létre egy `wire-lab-editor` ágat a `main`-ből.

## Global Constraints

- A **core** (`beads-core`) **függőség nélküli**; fordul asztalra, wasm-ra és Androidra (nincs fájl- vagy szálkezelés a core-ban).
- A 3D **szoftveres** (`Tube`, `Scene3d`, `View3d`, `render3d`, `paint_scene`); új 3D motor nem kerül be.
- **Mértékegység milliméter**; x jobbra, y lefelé, z a néző felé. A drót vastagsága **mm-ben**.
- Mentés **egyszerű szövegfájlban**, érték-tartományra szorítva beolvasáskor (a meglévő `Design::write`/`read`).
- A program **nem generál leírást**; a felhasználó szövege (`note`) szabad szöveg, a program nem értelmezi, de a szerkesztő **írhatóvá teszi**.
- **Minden szerkesztés visszavonható** (spec 4. rész: megszorítások).
- Minden új logikára **teszt a core-ban**; a felület vékony, a logika a core-ban él; a felülethez headless egui füstteszt.
- Teszt, bukás, megvalósítás, zöld, commit sorrend; formázás a `rustfmt.toml` szerint (120 karakter). Egy fájlt csak a saját feladata formázzon át (a meglévő, nem formázott fájlokhoz ne nyúlj).

## Review Focus

A spec hallgat ezekről, és a program nem törhet el rajtuk (mindegyikhez a megjelölt feladat tesztet kap):

1. **Egy pont húzása NaN-ra, végtelenre vagy óriási értékre** (egér vagy számmező): a pont a megengedett tartományba kerül, nem pánik. (3. feladat)
2. **Egy drót utolsó két pontjának törlése:** a drót legalább 2 pont marad, a törlés visszautasított, nem üres drót. (3. feladat)
3. **Kattintás üres tervre, üres drótra vagy rossz indexre:** nincs találat, nincs pánik. (4. feladat)
4. **Elforgatott alkatrész húzása:** a pont oda kerül, ahová az egér mutat (az elhelyezés oda-vissza pontos). (1. és 4. feladat)
5. **Visszavonás üres előzménynél, fájl megnyitása után, vagy a határ (100) felett:** nincs pánik, a legrégebbi lép ki, a megnyitás törli az előzményt. (5. és 9. feladat)
6. **A felhasználó szövegének szerkesztése visszavonással** (sortörés, `=`, `[`): a szöveg épen visszatér. (5. feladat)

---

### Task 1: Nézetek vetítése és az elhelyezés oda-vissza

**Files:**
- Create: `beads-core/src/lab/view.rs`; Modify: `lab/mod.rs` (`pub mod view;`), `lab/design.rs`, `lab/card.rs`

**Interfaces:**
- Produces:
  - `pub enum View { Front, Top, Side }` (`Clone, Copy, Debug, PartialEq, Eq`)
  - `View::project(self, p: V3) -> (f64, f64)`: **Front** `(x, y)`, **Top** `(x, z)`, **Side** `(z, y)`; az első szám a vízszintes, a második a függőleges tengely a képen.
  - `View::unproject(self, p: V3, uv: (f64, f64)) -> V3`: a nézet két koordinátáját `uv`-re állítja, a harmadikat `p`-ből megtartja.
  - `View::label(self) -> (&'static str, &'static str)` (`("x","y")`, `("x","z")`, `("z","y")`) és `View::title(self) -> &'static str` (`"Elölnézet"`, `"Felülnézet"`, `"Oldalnézet"`).
  - `Placement::apply(&self, p: V3) -> V3` (az x, majd y, majd z körüli forgatás, aztán eltolás; ez a mostani `card::place`) és `Placement::inverse(&self, p: V3) -> V3` (a pontos fordítottja).
- A `card.rs` privát `place` függvénye megszűnik; a `card` az `Placement::apply`-t használja.

- [ ] **Step 1: Failing tests** `view.rs`-ben és `design.rs` tesztmoduljában: `project_axes` (`Front.project([1,2,3]) == (1,2)`, `Top → (1,3)`, `Side → (3,2)`); `unproject_keeps_the_hidden_coordinate` (`Front.unproject([1,2,3],(5,6)) == [5,6,3]`, `Top → [5,2,6]`, `Side → [1,6,5]`); `unproject_round_trips_every_view` (mindhárom nézeten `unproject(p, project(p)) == p`); `labels_and_titles` (a három címke és cím egyedi); `placement_inverse_round_trips` (`rot [30,-45,70]`, `origin [1,2,3]`, öt tetszőleges pont: `inverse(apply(p)) ≈ p` ±1e-9); `placement_apply_matches_the_old_place` (`rot [0,0,90]`, `origin [1,2,3]`: `apply([10,0,0]) ≈ [1,12,3]`).
- [ ] **Step 2:** `cargo test -p beads-core lab::view` → hibázik (modul/metódus hiányzik).
- [ ] **Step 3:** Valósítsd meg; a `card.rs` tesztjei (különösen `placement_moves_and_turns_the_finished_part`) változatlanul zöldek maradnak.
- [ ] **Step 4:** `cargo test --workspace` zöld.
- [ ] **Step 5:** Commit: `lab: orthographic views and placement both ways`

### Task 2: A terv 3D képe (minden alkatrész, kijelöléssel)

**Files:**
- Create: `beads-core/src/lab/scene.rs`; Modify: `lab/mod.rs`, `beads-app/src/app/lab_tab.rs` (a `card_scene` helyett a közös függvény)

**Interfaces:**
- Consumes: `Design`, `Library`, `Placement::apply`.
- Produces:
  - `pub fn scene_from(tubes: Vec<Tube>, beads: Vec<([f64; 3], f64, [u8; 3])>) -> Scene3d`: a határoló doboz közepe a `centre`, a `fit_radius` a legtávolabbi pont + 3 mm, legalább 5 mm, `depth_only: true` (ez a mostani `lab_tab::card_scene` logikája).
  - `pub fn design_scene(design: &Design, lib: &Library, selected: Option<usize>) -> Scene3d`: minden drót, tekercs és gyűrű egy-egy `Tube` az elhelyezésével és az anyag színével, a gyöngyök `beads`-ként; a **nem kijelölt** alkatrészek színe 55%-ban világosszürkére (`[200,200,205]`) van keverve, hogy a kijelölt kiemelkedjen (kijelölés nélkül egyik sem halványul).

- [ ] **Step 1: Failing tests:** `scene_from_centres_the_parts` (egy `Tube` `[0,0,0]`–`[10,0,0]` → `centre ≈ [5,0,0]`, `fit_radius ≈ 8`); `empty_design_gives_a_usable_scene` (üres terv: `fit_radius >= 5`, nincs pánik); `selected_part_keeps_its_colour` (a minta két alkatrésze: a kijelölté az anyag színe, a másiké halványabb, mindhárom csatorna közelebb a 200-hoz); `no_selection_dims_nothing`; `bead_becomes_a_bead` (gyöngy → `beads.len() == 1`, nincs cső).
- [ ] **Step 2–4:** hibázik; megvalósítás; zöld. A `lab_tab.rs` a közös `scene_from`-ot hívja; a meglévő füstteszt zöld marad.
- [ ] **Step 5:** Commit: `lab: whole-design 3D picture with a highlighted part`

### Task 3: Szerkesztő műveletek

**Files:**
- Create: `beads-core/src/lab/edit.rs`; Modify: `lab/mod.rs`, `lab/design.rs` (`Part::clamp`)

**Interfaces:**
- Consumes: `Design`, `Part`, `PartKind`, `WirePart`, `CoilPart`, `RingPart`, `BeadPart`, `Library`.
- Produces:
  - `pub enum NewPart { Wire, Coil, Ring, Bead }`
  - `pub fn add_part(design: &mut Design, lib: &Library, kind: NewPart) -> usize`: a lista végére teszi, az indexet adja. Alapértékek: drót 2 pont `[0,0,0]`–`[20,0,0]`, a könyvtár első anyagának első átmérője; tekercs 3 menet az első anyag vastagságán; gyűrű belső Ø 6; gyöngy Ø 4. A név `"Drót n"`, `"Tekercs n"`, `"Gyűrű n"`, `"Gyöngy n"`, ahol `n` a legkisebb szám, amivel a név egyedi.
  - `pub fn remove_part(design: &mut Design, index: usize) -> bool`; `pub fn move_part(design: &mut Design, from: usize, to: usize) -> bool` (az alkatrész az új helyre kerül, a többi eltolódik).
  - `pub fn insert_node(w: &mut WirePart, index: usize, p: V3)` (a `p` pont az `index`. helyre kerül, sugara 0; az index a hosszra szorítva); `pub fn delete_node(w: &mut WirePart, index: usize) -> bool` (hamis, ha így 2 pontnál kevesebb maradna vagy az index rossz); `pub fn move_node(w: &mut WirePart, index: usize, p: V3)` (a pont minden koordinátája véges, és `±10 000` közé szorítva; a rossz index nem csinál semmit).
  - `Part::clamp(&mut self, lib: &Library)`: minden mezőt **ugyanabba a tartományba** szorít, mint a beolvasás (az anyagindex a könyvtár hosszába is).

- [ ] **Step 1: Failing tests:** `add_part_makes_each_kind_with_unique_names` (két drót → `"Drót 1"`, `"Drót 2"`; egy törlés után a következő a hiányzó számot kapja); `new_wire_uses_the_first_material` (`d == lib.materials[0].diameters_mm[0]`, 2 pont); `remove_and_move_part` (rossz index → `false`, a sorrend helyes); `insert_node_in_the_middle_and_at_the_end` (hossz nő, a sugár 0, a túl nagy index a végére tesz); `delete_node_keeps_two` (**Review Focus 2**: 2 pontos drótnál `false`, a drót változatlan); `move_node_tames_wild_values` (**Review Focus 1**: `NaN`, `f64::INFINITY`, `1e12` → minden koordináta véges és `|v| <= 10_000`; rossz index nem pánik); `clamp_uses_the_reading_ranges` (egy tekercs `turns = 1e9`, gyűrű `inner_d = -3`, drót `material = 99` → `turns <= 100`, `inner_d > 0`, `material < lib.materials.len()`); `clamp_agrees_with_read` (egy vad értékű alkatrész `clamp`-je és a `write`+`read` eredménye egyenlő).
- [ ] **Step 2–4:** hibázik; megvalósítás (a `Part::clamp` a beolvasás tartományait használja újra, ne másold őket: emeld ki közös függvénybe a `design.rs`-ben); zöld.
- [ ] **Step 5:** Commit: `lab: edit operations on a design`

### Task 4: Találat-keresés a nézetekben

**Files:**
- Create: `beads-core/src/lab/pick.rs`; Modify: `lab/mod.rs`

**Interfaces:**
- Consumes: `View`, `Placement::apply`, `Part`.
- Produces (mind a **terv-térben**, az elhelyezéssel, a `tol_mm` a nézet mm-ben mért tűrése):
  - `pub fn pick_node(part: &Part, view: View, uv: (f64, f64), tol_mm: f64) -> Option<usize>`: csak `Wire` alkatrésznél; a `uv`-hez legközelebbi pont indexe a tűrésen belül (egyenlő távolságnál az első).
  - `pub fn pick_segment(part: &Part, view: View, uv: (f64, f64), tol_mm: f64) -> Option<usize>`: annak a szakasznak a **végpont-indexe** (1-től), amelyikhez `uv` a tűrésen belül van; csak `Wire`.
  - `pub fn pick_part(design: &Design, view: View, uv: (f64, f64), tol_mm: f64) -> Option<usize>`: a legközelebbi alkatrész (a középvonalához mért távolság) a tűrésen belül; a gyöngyöt a közepétől és a sugarától.
  - `pub fn drag_node(part: &mut Part, index: usize, view: View, uv: (f64, f64))`: a pontot a nézet két koordinátájában `uv`-re teszi (a harmadik a terv-térben marad), az elhelyezés inverzével vissza a saját keretbe, a `move_node` szorításával.

- [ ] **Step 1: Failing tests:** `picks_the_nearest_node_inside_the_tolerance` (három pontos drót Front nézetben; `uv` a 2. pont mellett 0,4 mm-re, `tol 1.0` → `Some(1)`; 5 mm-re → `None`); `picks_through_a_placement` (**Review Focus 4**: elforgatott és eltolt drótnál a találat a terv-tér pontjánál van, nem a saját keretbelinél); `pick_segment_finds_the_segment_end` (a 0–1 szakasz közepe → `Some(1)`, a másiké → `Some(2)`; coil → `None`); `pick_part_prefers_the_nearest` (két drót; az egyik fölött kattintva az, a másik fölött az); `empty_and_wrong_inputs_give_none` (**Review Focus 3**: üres terv, 1 pontos drót, gyöngy `pick_node`-ra, `NaN` `uv` → `None`, nincs pánik); `drag_changes_two_coordinates_only` (Top nézetben húzva az `y` változatlan; a drót `x`, `z` az új `uv`); `drag_a_rotated_part_lands_under_the_pointer` (**Review Focus 4**: `rot [0,0,90]` mellett a húzás után `Front.project(placement.apply(local)) ≈ uv` ±1e-6); `drag_tames_wild_values` (`uv = (NaN, 1e12)` → véges, szorított).
- [ ] **Step 2–4:** hibázik; megvalósítás; zöld.
- [ ] **Step 5:** Commit: `lab: picking and dragging in the views`

### Task 5: Visszavonás

**Files:**
- Create: `beads-core/src/lab/history.rs`; Modify: `lab/mod.rs`

**Interfaces:**
- Produces: `pub struct History` (`Default`, `Clone`); `record(&mut self, before: &Design)` (a módosítás **előtti** állapotot menti, törli a „vissza-vonás előtti" ágat, legfeljebb 100 elem: a legrégebbi kiesik); `undo(&mut self, current: &Design) -> Option<Design>` (a mostanit a redo-ba teszi, az előzőt adja); `redo(&mut self, current: &Design) -> Option<Design>`; `can_undo(&self) -> bool`, `can_redo(&self) -> bool`; `clear(&mut self)`.

- [ ] **Step 1: Failing tests:** `undo_and_redo_walk_the_changes` (három állapot: A→B→C; kétszer undo → A; redo → B); `recording_clears_the_redo_branch`; `undo_on_empty_is_none_and_harmless` (**Review Focus 5**: `undo`/`redo` üres előzménnyel `None`, nem pánik); `history_is_limited_to_100` (101 rögzítés → 100 undo sikerül, a 101. `None`; a legrégebbi esett ki); `clear_forgets_everything`; `undo_restores_the_designers_text` (**Review Focus 6**: egy alkatrész `note`-ja `"1. sor\n2 = [x]"`; módosítás után undo → pontosan a régi szöveg).
- [ ] **Step 2–4:** hibázik; megvalósítás (teljes `Design` másolat az állapot, nem parancsok); zöld.
- [ ] **Step 5:** Commit: `lab: undo and redo history`

### Task 6: Egyszeri layout, kért/tényleges sugár, BOM és apróságok

**Files:**
- Modify: `beads-core/src/lab/wire.rs`, `lab/coil.rs`, `lab/design.rs`, `lab/card.rs`

**Interfaces:**
- Produces:
  - `Bend` új mezője: `pub requested: f64` (a felhasználó által kért sugár; a `radius` a tényleges, szorított).
  - `Part::marks_with_points(&self) -> Vec<(Mark, V3)>`: a jelölések és a hozzájuk tartozó pont (a jelölés közepén, a saját keretben) **egyetlen** layout-számításból; a `card()` ezt használja a jelölésenkénti `point_at` helyett.
  - `Design::read` figyelmen kívül hagyja a fájl elején álló UTF-8 BOM-ot (`U+FEFF`).

- [ ] **Step 1: Failing tests:** `requested_radius_is_reported` (`wire.rs`: egy 3 mm-es szakasz két, 5 mm-es sugarú hajlítással → `requested == 5`, `radius < 5`); `marks_with_points_agrees_with_point_at` (a minta mindhárom alkatrészére `marks_with_points` minden eleme azonos `marks()`-szal, a pontja a `point_at((s+s_end)/2)`-vel ±1e-9); `exact_reversal_is_finite` (**a halasztott hairpin teszt**: `[0,0,0] [10,0,0] [0,0,0]` 1 mm sugárral → minden érték véges, egy hajlítás 180°, sugár 0); `read_ignores_a_byte_order_mark` (a `write()` elé `"\u{feff}"` → a terv neve és a `hold_mm` megmarad).
- [ ] **Step 2–4:** hibázik; megvalósítás; zöld. A `card.rs` tesztek (különösen `marker_points_lie_on_the_finished_part`, `end_flip_mirrors_and_renumbers`) változatlanul zöldek. Javítsd az `EndFeature` leírását (a kezdő végzés az **első**, a záró az **utolsó** hajlítás síkjából indul), és a `point_at`-ot úgy, hogy csupa nem véges pontból álló drótnál `[0,0,0]`-t adjon (nem a nyers NaN-t).
- [ ] **Step 5:** Commit: `lab: one layout per card, requested radius, BOM, small fixes`

### Task 7: Terv megnyitása, mentése, automatikus mentés a fülön

**Files:**
- Modify: `beads-app/src/platform.rs` (`Pick::LabDesign`), `beads-app/src/app.rs` (állapot, betöltés indításkor, `take_picked`), `beads-app/src/app/lab_tab.rs`

**Interfaces:**
- Produces (állapot a `BeadApp`-ban): `lab_design: Design` (mostantól szerkeszthető), `lab_history: History`, `lab_rev: u64` (minden módosításnál nő), `lab_path: PathBuf` (`LabDesign.txt` a beállítások mellett), `lab_saved: String`; `BeadApp::lab_text(&self) -> String`, `open_lab(&mut self, path: &Path)`, `save_lab_autosave(&mut self, ctx)` (nem ment, amíg az egér le van nyomva; csak változásnál ír), `lab_save_as(&mut self)`.

- [ ] **Step 1:** `lab_text`/`Design::read` visszatérése tesztelt a core-ban (7. feladat előtt kész); itt a füstteszt: **Failing test** `lab_tab::tests::opening_a_file_replaces_the_design_and_clears_history` (egy `BeadApp` nélküli segédfüggvényen: `fn apply_lab_text(design: &mut Design, history: &mut History, text: &str, lib: &Library)` → a terv lecserélődik, `history.can_undo() == false`; rossz szöveg → **üres terv helyett a minta marad**, nem pánik; **Review Focus 5**).
- [ ] **Step 2:** hibázik. **Step 3:** megvalósítás: indításkor `LabDesign.txt`-ből tölt, ha nincs vagy üres, a `barbed_link_steel()` mintát; az **Open…** és **Save As…** gomb a meglévő `platform::pick_file`/`save_file` útján (`Pick::LabDesign`); az automatikus mentés mintája a `links_tab.rs` `save_links_autosave`-ja.
- [ ] **Step 4:** `cargo test --workspace` zöld; `cargo build -p beads-app` figyelmeztetés nélkül.
- [ ] **Step 5:** Commit: `Wire Lab: open, save and autosave the design`

### Task 8: A négy nézet rajza

**Files:**
- Create: `beads-app/src/app/lab_editor.rs`; Modify: `app/lab_tab.rs` (a fül **Szerkesztő / Szétbontás** váltót kap; a Szétbontás a mostani nézet), `app.rs` (`mod lab_editor;`, állapot)

**Interfaces:**
- Consumes: `View`, `design_scene`, `Placement::apply`, `Part::marks_with_points`.
- Produces: `BeadApp::lab_editor(&mut self, ui: &mut egui::Ui)`; állapot: `lab_views: [LabViewState; 3]` (`LabViewState { zoom: f32, pan: Vec2 }`, a három nézet külön nagyítással és eltolással), `lab_part: usize` és `lab_node: Option<usize>` (a kijelölés), `lab_tool: LabTool` (`Select`, `AddPoint`), a 3D nézet a meglévő `lab_view: View3d` és `lab_zoom: Zoom3d`.
- Megjelenés: 2×2 rács: **Felülnézet, Elölnézet, Oldalnézet, 3D előnézet** (forgatható, mint a többi 3D kép). Minden síknézetben: 10 mm-es rács 1 mm-es finom felosztással a nagyításhoz igazítva, tengelycímkék (`View::label`) és a **mm-skála**, az alkatrészek vastagságukkal arányos vonallal (a nem kijelölt halvány), a kijelölt drót pontjai **fogantyúként** (kör), a kijelölt pont kiemelve, a gyöngyök körrel, a kijelölt alkatrész neve a sarokban. A nagyítás görgővel az egér alatt, az eltolás jobb/középső gombbal vagy Shift+húzással (mint a `Zoom3d::handle`).

- [ ] **Step 1: Failing test (füstteszt)** `lab_editor::tests::every_view_draws_for_every_selection` (headless egui, a minta terv: minden nézet × `lab_part` minden értéke + „nincs kijelölt pont" + egy üres terv; közben nincs pánik, és a számítások végesek); `view_scale_is_finite_for_tiny_and_huge_panes` (0 és 1e6 px széles terület és szélsőséges nagyítás → véges skála).
- [ ] **Step 2–3:** hibázik; megvalósítás. A síknézet pixel↔mm átszámítása **egy** kis függvény, amit a 9. feladat is használ (mm = (pixel − középpont − eltolás) / skála, a nagyítással).
- [ ] **Step 4:** zöld, figyelmeztetés nélkül.
- [ ] **Step 5:** Commit: `Wire Lab: four-view editor drawing`

### Task 9: Húzás, pont-felvétel, törlés és visszavonás az egérrel

**Files:**
- Modify: `beads-app/src/app/lab_editor.rs`, `app/lab_tab.rs`

**Interfaces:**
- Consumes: `pick_node`, `pick_segment`, `pick_part`, `drag_node`, `insert_node`, `delete_node`, `History`.
- Viselkedés (a pick/drag/insert/delete a core függvényeken át, a felület csak az egérhez köti):
  - **Kattintás** egy alkatrészen kijelöli (`pick_part`); egy drót pontján a pontot is (`pick_node`).
  - **Húzás** a kijelölt drót egy pontján: `drag_node`; a húzás **elején** egyszer `history.record(előtte)` (egy húzás = egy visszavonás); `lab_rev` nő.
  - **`AddPoint` eszköz:** kattintás a kijelölt drótra egy szakasz közelében `insert_node`-ot tesz oda (a nézet két koordinátája az egér, a harmadik a szakaszról interpolált); kattintás máshol a drót **végére** fűz új pontot (a harmadik koordináta az utolsó pontéval azonos).
  - **Delete / Backspace** a kijelölt pontot törli (`delete_node`, ha lehet); a visszautasítás állapotsorba kerül.
  - **Ctrl+Z / Ctrl+Y** (és Ctrl+Shift+Z) és **Vissza / Újra** gomb: `undo`/`redo`; a kijelölés a rossz indexet a `lab_part`/`lab_node` szorításával kezeli.
  - Minden módosítás után `Part::clamp`.

- [ ] **Step 1: Failing tests (a core-függvényeket összefűző segédeken, felület nélkül):** `lab_editor::tests::drag_records_one_undo_step` (`fn apply_drag(design, history, part, node, view, uv_list)`: három egymás utáni húzás-lépés → pontosan egy `record`; undo → az eredeti pont); `add_point_appends_or_inserts` (a szakasz közelében beszúr, máshol a végére fűz, a harmadik koordináta az említett szabály szerint); `delete_refused_at_two_points_sets_a_message`; `undo_after_a_part_removed_keeps_the_selection_valid` (**Review Focus 5**: a kijelölt alkatrész törlése, undo, redo → `lab_part` és `lab_node` érvényes index).
- [ ] **Step 2–3:** hibázik; megvalósítás (a segédek a felület alatt közös kódot adnak, a felület ezeket hívja).
- [ ] **Step 4:** `cargo test --workspace` zöld, `cargo build -p beads-app` figyelmeztetés nélkül.
- [ ] **Step 5:** Commit: `Wire Lab: drag, add and delete points, undo and redo`

### Task 10: Tulajdonságok: alkatrészek, számmezők, a felhasználó szövege

**Files:**
- Modify: `beads-app/src/app/lab_editor.rs` (jobb oldali panel), `app/lab_tab.rs`

- Viselkedés (a jobb oldali panel a kijelölt alkatrészhez):
  - **Alkatrész-lista:** kijelölés, `+ Drót / Tekercs / Gyűrű / Gyöngy` (`add_part`), törlés (`remove_part`), fel/le (`move_part`).
  - **Közös:** név (szöveg), **anyag** (a könyvtárból, legördülő) és **átmérő** (a kiválasztott anyag átmérői közül, vagy szabad szám `DragValue`-val), elhelyezés (eltolás x/y/z, elforgatás x/y/z fokban).
  - **Drót:** a pontok táblázata (x, y, z, **sugár** `DragValue`-kkal; ha a tényleges sugár kisebb a kértnél, mellette „(tényleges X)" a `Bend.requested`/`radius` alapján), pont törlése; **kezdő** és **záró végzés** (Sima / Hurok / Spirál, külső Ø, menetszám, sík szöge).
  - **Tekercs:** menetszám, belső Ø, menetköz, két tüske hossza, dőlés, kezdőszög, a két végzés. **Gyűrű:** belső Ø. **Gyöngy:** átmérő, furat, szín.
  - **A te leírásod:** többsoros szövegmező (`TextEdit::multiline`) az alkatrész `note`-jához; a program nem ír bele.
  - Minden módosítás: `history.record(előtte)` **egyszer** a módosítás kezdetén (a `DragValue` húzása és a szöveg-szerkesztés egy lépés), utána `Part::clamp` és `lab_rev` növelése.

- [ ] **Step 1: Failing tests:** `lab_editor::tests::a_text_edit_is_one_undo_step_and_restores_the_text` (**Review Focus 6**: a `note` módosítása sortöréssel és `=`/`[` jellel → egy `record`, undo után az eredeti szöveg); `changing_the_material_keeps_a_valid_diameter` (az új anyag átmérői között nincs a régi → az új anyag első átmérőjére áll; a `Part::clamp` után érvényes anyagindex); `removing_the_selected_part_selects_a_neighbour` (a kijelölés érvényes marad, üres tervnél `None`); `property_panel_draws_for_every_kind` (headless egui füstteszt: minden alkatrésztípus + üres terv + rossz kijelölés, nincs pánik).
- [ ] **Step 2–3:** hibázik; megvalósítás (a módosítás-felismerés egy kis segéd: `fn edited(before: &Design, after: &Design) -> bool`, ami a `record` döntését adja, hogy a változatlan képkockák ne töltsék az előzményt).
- [ ] **Step 4:** zöld; `cargo build -p beads-app` figyelmeztetés nélkül.
- [ ] **Step 5:** Commit: `Wire Lab: property panel and the designer's own text`

### Task 11: Szétbontás a szerkesztett tervből, dokumentáció

**Files:**
- Modify: `beads-app/src/app/lab_tab.rs`, `README.md`, a spec állapota (`docs/superpowers/specs/2026-12-19-wire-lab-design.md` „Állapot" sora)

- A **Szétbontás** mód ugyanazt a tervet, kijelölést és drótvéget használja, mint a szerkesztő, és a `lab_rev` változásáig **gyorsítótárból** számolja a kártyát: `lab_card: Option<((u64, usize, WireEnd), Card)>` (kulcs: `lab_rev`, kijelölt alkatrész, drótvég); a rajzolás nem számol újra, ha a kulcs nem változott.
- [ ] **Step 1: Failing test** `lab_tab::tests::the_card_is_recomputed_only_when_the_design_changes` (`fn cached_card(cache: &mut Option<(Key, Card)>, key: Key, make: impl FnOnce() -> Card) -> &Card`: azonos kulccsal a `make` nem hívódik meg; más kulccsal igen).
- [ ] **Step 2–3:** hibázik; megvalósítás; zöld.
- [ ] **Step 4:** `README.md`: a Wire Lab pont és a tab-leírás frissül: már **szerkeszthető** (négy nézet, pontok húzása és számmezői, alkatrészek hozzáadása, visszavonás Ctrl+Z / Ctrl+Y, mentés a `LabDesign.txt`-be, Open/Save As), a leírást a felhasználó írja; a szerszám- és anyagkönyvtár szerkesztő felülete még nincs. A spec „Állapot" sora: az 1. és 2. terv kész.
- [ ] **Step 5: Végső ellenőrzés:** `cargo test --workspace` zöld; `cargo build -p beads-app` figyelmeztetés nélkül.
- [ ] **Step 6:** Commit: `Wire Lab: cached cards from the edited design, README`

---

## Önellenőrzés (a terv szerzőjéé)

- **A spec lefedése (2. terv):** 6. rész szerkesztő (négy nézet, szerkesztő panel, anyag- és szerszám-választó a könyvtárból) – 1., 2., 8., 9., 10. feladat; „minden szerkesztés visszavonható" – 5., 9., 10.; a felhasználó szövege szerkeszthető – 10.; mentés/megnyitás (a tervnek nem veszhet el) – 7.; a halasztott megállapítások közül: egyszeri layout és gyorsítótár (6., 11.), kért/tényleges sugár (6., 10.), BOM és hairpin teszt (6.), doc-javítások (6.). **A következő tervekre marad:** lépések és „meddig van kész", robbantott rajz, ráhúzhatóság és átmetszés ellenőrzés (3.); kapcsolódás, lánc/pánt/rétegek, nyomtatás, animáció (4.); a könyvtár szerkesztő felülete (később). A **szerszám-választó** ebben a tervben csak a hajlítási sugárhoz mutatja a kéznél lévő szerszámokat (`tools_for_radius`) tájékoztatásul, ha az egyszerűen elfér a tulajdonságok panelen; a teljes szerszám-kezelés a 3. tervé.
- **Típus-egyezés:** `View`, `Placement::apply/inverse` (1) a 2., 4. feladatban; `Part::marks_with_points` (6) a `card()` és a 8. feladat jelölőiben; `History`/`record` (5) a 9., 10. feladatban; `Part::clamp` (3) a 9., 10.; `design_scene` (2) a 8.
- **Arányok:** a szabályokat, képleteket, tesztneveket és értékeket adja a terv; a függvénytörzseket és az egér-bekötést nem.
