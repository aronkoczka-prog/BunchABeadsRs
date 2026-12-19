# Wire Lab – 1. terv: mag és szétbontás (csak olvasható) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Wire Lab magja a `beads-core`-ban (drótmodell, hajlítási adatok, paraméteres alakzatok, szerszám- és anyagkönyvtár, mentés) és egy **csak olvasható Wire Lab fül**, amely egy beépített mintán (a tüskés szem) megmutatja a **szétbontást: kiegyenesített drót mm-skálával + kész alkatrész, ugyanazokkal a számokkal (C elrendezés)**.

**Architecture:** Új `beads-core/src/lab/` modul (függőség nélkül, a meglévő `Tube`/`Scene3d`/`View3d` típusokra építve). Az alkatrészek: szabad pontsoros drót (hajlítási sugárral pontonként, végén paraméteres hurok/spirállal), tekercs, gyűrű, gyöngy. A szétbontást egy `Card` adja (adat, nem szöveg). A fül `beads-app/src/app/lab_tab.rs`.

**Tech Stack:** Rust, egui/eframe (a meglévő), szoftveres 3D (`stone3d.rs`), szöveges mentés.

**Spec:** `docs/superpowers/specs/2026-12-19-wire-lab-design.md`

> **A sorozat része (1/4).** Utána: 2. terv a négynézetes szerkesztő (húzás, számmezők, visszavonás); 3. terv a lépések, a „meddig van kész” állapot, a robbantott rajz és a geometriai ellenőrzések; 4. terv a kapcsolódási pontok, lánc/pánt/rétegek az új szemmel, nyomtatható lap, animáció.
>
> **Indulás előtt:** a munkafában még **nem commitolt** Chain Links munka van (a tüskés szem átírása, `docs/designs/`, a spec). Ezt a felhasználó döntése szerint commitold külön, majd hozz létre egy `wire-lab` ágat.

## Global Constraints

- A **core** (`beads-core`) **függőség nélküli**; új külső crate nem kerülhet be. Fordul asztalra, wasm-ra és Androidra (nincs fájl- vagy szálkezelés a core-ban).
- A 3D **szoftveres** (`Tube`, `Scene3d`, `View3d`, `render3d`); nincs új 3D motor.
- **Mértékegység milliméter**; x jobbra, y lefelé, z a néző felé. A drót vastagsága **mm-ben** (nem AWG).
- Mentés **egyszerű szövegfájlban**, érték-tartományra szorítva beolvasáskor, serde nélkül (mint a `ring.rs`/`linkchain.rs` `write`/`read`).
- A program **nem generál leírást**: csak mért adatot (ívhossz mm, szög fok, sugár mm). A felhasználó szövege (`note`) szabad szöveg, a program nem értelmezi.
- Minden új logikára **teszt a core-ban**; a sorrend: teszt, bukás, megvalósítás, zöld, commit.
- A formázás a `rustfmt.toml` szerint (120 karakter).

## Review Focus

A spec hallgat ezekről, és a program nem törhet el rajtuk (mindegyikhez a megjelölt feladat tesztet kap):

1. **Egy- vagy nulla pontos drót, vagy két egymást követő azonos pont** (nulla hosszú szakasz): nincs pánik, a hossz 0, nincs hajlítás. (3. feladat)
2. **Olyan nagy hajlítási sugár, hogy két hajlítás ívei átfednék egymást:** a sugarat a program a szakaszhoz szorítja, a számok végesek és rendezettek maradnak. (3. feladat)
3. **Egyenes „hajlítás” (180°-ban egy vonalban) és teljes visszafordítás (hajtű):** az első nem hajlítás, a második véges, nem végtelen érték. (3. feladat)
4. **Betöltött fájlban hibás érték:** nem létező anyag- vagy szerszámindex, NaN, negatív vastagság, óriási koordináta; a beolvasás szorít, nem pánikol. (2. és 7. feladat)
5. **A felhasználó szövege speciális karakterekkel** (sortörés, `=`, `#`, `[`): épen visszaolvasható. (7. feladat)

---

### Task 1: Modulváz és vektor-segédek

**Files:**
- Create: `beads-core/src/lab/mod.rs`, `beads-core/src/lab/vec3.rs`
- Modify: `beads-core/src/lib.rs` (`pub mod lab;` az `inventory`/`layers` közé)

**Interfaces:**
- Produces (`lab::vec3`): `pub type V3 = [f64; 3];` és `add, sub, scale, dot, cross, len, unit` (nullvektor marad nulla), `rotate_about(v: V3, axis: V3, angle: f64) -> V3` (Rodrigues, a tengely nem kell egység), `signed_angle(a: V3, b: V3, axis: V3) -> f64` (radián, `(-π, π]`, pozitív, ha `a`-ból `b`-be a tengely szerint jobbkéz-szabállyal fordul), `any_perpendicular(a: V3) -> V3` (egység, determinisztikus).

- [ ] **Step 1: Failing tests** a `vec3.rs` `#[cfg(test)]` moduljában: `cross_of_axes` (`cross([1,0,0],[0,1,0]) == [0,0,1]`), `rotate_quarter_turn_about_z` (`rotate_about([1,0,0],[0,0,1],FRAC_PI_2) ≈ [0,1,0]`), `signed_angle_sign` (`signed_angle([1,0,0],[0,1,0],[0,0,1]) ≈ +π/2` és fordítva `-π/2`), `perpendicular_is_unit_and_orthogonal` (ellenőrizd az `[1,0,0]`, `[0,0,1]`, `[1,1,1]` esetén), `unit_of_zero_stays_zero`.
- [ ] **Step 2:** Futtasd: `cargo test -p beads-core lab::vec3` → fordítási hiba (modul nincs).
- [ ] **Step 3:** Hozd létre a fájlokat a fenti szignatúrákkal; `lab/mod.rs`: `pub mod vec3;`, `pub use vec3::V3;`.
- [ ] **Step 4:** `cargo test -p beads-core lab::vec3` → mind zöld.
- [ ] **Step 5:** Commit: `git add beads-core/src/lab beads-core/src/lib.rs && git commit -m "lab: module skeleton and vector helpers"`

### Task 2: Szerszám- és anyagkönyvtár

**Files:**
- Create: `beads-core/src/lab/library.rs`; Modify: `lab/mod.rs` (`pub mod library;`)

**Interfaces:**
- Produces:
  - `pub struct Material { pub name: String, pub rgb: [u8; 3], pub diameters_mm: Vec<f64> }`
  - `pub enum ToolKind { Cutter, RoundNose, TaperedRoundNose, Combination, Flat }`
  - `pub struct Tool { pub name: String, pub kind: ToolKind, pub jaw_min_mm: f64, pub jaw_max_mm: f64 }` (vágónál/kombináltnál a pofa-tartomány 0)
  - `pub struct Library { pub materials: Vec<Material>, pub tools: Vec<Tool> }`
  - `impl Library { pub fn default_set() -> Library; pub fn tools_for_radius(&self, radius_mm: f64) -> Vec<usize>; pub fn write(&self) -> String; pub fn read(text: &str) -> Library; pub fn material(&self, i: usize) -> &Material }` (`material(i)` az indexet a tartományra szorítja: sosem pánikol, a lista nem lehet üres).
- Az alapkészlet (a spec 2. része): anyagok „Acél” (rgb `[150,155,165]`, átmérők 1,0 és 1,5), „Réz”, „Sárgaréz”, „Ezüst”; szerszámok „Csípőfogó” (Cutter), „Kúpos fogó” (TaperedRoundNose, pofa 1,0–10,0 mm), „Kombinált fogó” (Combination).

- [ ] **Step 1: Failing tests:** `default_set_has_steel_with_1_and_1_5` (az első anyag „Acél”, `diameters_mm == [1.0, 1.5]`); `tools_for_radius_picks_tapered_in_range` (sugár 2,0 → pofa-átmérő 4,0 → csak a kúpos fogó indexe; sugár 8,0 → pofa 16 mm → üres); `tools_for_zero_radius_is_combination` (sugár 0 → a Combination indexe); `library_round_trips` (`read(&write()) == default_set()`; deriválj `PartialEq`/`Clone`/`Debug`); `read_tames_wild_values` (negatív átmérő, `NaN`, `jaw_min > jaw_max`, üres lista → a visszaolvasott könyvtár nem üres, minden átmérő > 0, `jaw_min <= jaw_max`); `material_index_is_clamped` (`material(999)` nem pánikol).
- [ ] **Step 2:** `cargo test -p beads-core lab::library` → hibázik.
- [ ] **Step 3:** Valósítsd meg. Szöveges formátum: `[Material]`/`[Tool]` szakaszok `kulcs = érték` sorokkal (a `linkchain.rs` `write`/`read` mintájára); nem véges vagy nem pozitív átmérő → eldobás, üres anyaglista → az alapkészlet anyagai.
- [ ] **Step 4:** Zöld.
- [ ] **Step 5:** Commit: `lab: tool and material library`

### Task 3: Szabad pontsoros drót: hossz, hajlítások

**Files:**
- Create: `beads-core/src/lab/wire.rs`; Modify: `lab/mod.rs`

**Interfaces:**
- Consumes: `vec3`.
- Produces:
  - `pub struct Node { pub p: V3, pub radius: f64 }` (középvonal-sugár mm; 0 = éles)
  - `pub enum EndFeature { Plain }` (a 4. feladat bővíti)
  - `pub struct WirePart { pub d: f64, pub material: usize, pub nodes: Vec<Node>, pub start: EndFeature, pub end: EndFeature }`
  - `pub struct Bend { pub node: usize, pub s_start: f64, pub s_end: f64, pub angle_deg: f64, pub roll_deg: f64, pub radius: f64 }`
  - `WirePart::new(d: f64, material: usize, points: &[V3]) -> WirePart` (minden sugár 0, végek `Plain`), `bends(&self) -> Vec<Bend>`, `length(&self) -> f64`, `centre_line(&self) -> Vec<V3>`, `point_at(&self, s: f64) -> V3` (a hosszra szorítva).
- Szabály: egy belső csúcsnál a bejövő és kimenő irány közti fordulat `θ`; érintőhossz `t = r·tan(θ/2)`; ív hossza `r·θ`. Ha `t` nagyobb, mint a szomszédos szakaszok fele, a program **a sugarat szorítja** (nem a pontot). A `θ < 1e-6` (egy vonalban) nem hajlítás, a szakasz nulla hosszú → a csúcs kihagyva. Hajtű (`θ` közel π) esetén `tan` helyett szorított érintőhossz. `s_*` a drót elejétől mért ívhossz mm. `roll_deg`: az előző és a mostani hajlítás síkjának normálisa közti előjeles szög a közöttük lévő egyenes tengelye körül; az első hajlításé 0. Az ívek mintavétele legfeljebb 5°-onként.

- [ ] **Step 1: Failing tests** (`wire.rs` tesztmodul):
  - `straight_wire_length_and_no_bends`: pontok `[0,0,0],[30,0,0]` → `length() ≈ 30`, `bends().is_empty()`.
  - `sharp_right_angle`: `[0,0,0],[10,0,0],[10,20,0]` → hossz 30; egy hajlítás `angle_deg ≈ 90`, `s_start ≈ 10`, `s_end ≈ 10`, `roll_deg == 0`.
  - `rounded_right_angle_length`: ugyanez 2 mm sugárral a középső csúcson → hossz `≈ 10 + 20 − 2·2 + π·2/2` (±0,01); `s_start ≈ 8`, `s_end ≈ 8 + π`.
  - `roll_between_bends`: síkbeli cikkcakk (balra, majd jobbra) → a második `roll_deg ≈ ±180`; azonos irányú két hajlítás (derékszögű „csiga”, ugyanazon síkban) → `≈ 0`; térbeli csavar ([0,0,0],[10,0,0],[10,10,0],[10,10,10]) → a második `|roll| ≈ 90`.
  - `collinear_node_is_no_bend`: `[0,0,0],[5,0,0],[10,0,0]` → nincs hajlítás, hossz 10.
  - `hairpin_is_finite`: `[0,0,0],[10,0,0],[0,0.1,0]` sugár 1-gyel → minden szám véges.
  - `overlapping_arcs_clamp_the_radius`: két derékszög 3 mm-es szakasszal, 5 mm sugár → minden `s_start ≤ s_end`, a sorrend növekvő, a hossz véges.
  - `degenerate_inputs_do_not_panic` (**Review Focus 1**): 0 pont, 1 pont, két azonos pont → `length() == 0`, `bends()` üres, `centre_line()` nem pánikol, `point_at(5.0)` nem pánikol.
  - `point_at_walks_the_wire`: az `sharp_right_angle` drótnál `point_at(10) ≈ [10,0,0]`, `point_at(20) ≈ [10,10,0]`.
- [ ] **Step 2:** `cargo test -p beads-core lab::wire` → hibázik.
- [ ] **Step 3:** Valósítsd meg a szabály szerint. Algoritmus (amit a szignatúra nem ad meg): építs egy belső „elemek” listát (egyenes, ív) a szorított sugarakkal; ebből jön a `length`, `bends`, `centre_line` és `point_at` ugyanabból a számításból, hogy sose térjenek el.
- [ ] **Step 4:** Zöld.
- [ ] **Step 5:** Commit: `lab: free wire path with bend data`

### Task 4: Végzések (hurok, spirál) és jelölések (marks)

**Files:**
- Modify: `beads-core/src/lab/wire.rs`

**Interfaces:**
- Consumes: Task 3 (`WirePart`, `Bend`).
- Produces:
  - `EndFeature` bővítve: `Plain`, `Loop { outer_d: f64, plane_deg: f64 }`, `Spiral { outer_d: f64, turns: f64, plane_deg: f64 }`
  - `pub enum MarkKind { Bend { angle_deg: f64, roll_deg: f64, radius: f64 }, Eye { outer_d: f64 }, Spiral { outer_d: f64, turns: f64 }, Coil { turns: f64 }, Tail }`
  - `pub struct Mark { pub n: usize, pub s: f64, pub s_end: f64, pub kind: MarkKind }` (a `Coil`/`Tail` a 5. feladathoz kell)
  - `pub(crate) fn feature_points(tip: V3, u: V3, ref_n: V3, d: f64, f: &EndFeature) -> Vec<V3>` (a tüske-végző csúcsból kimenő `u` irány mentén; a pontsor a csúcstól indul)
  - `WirePart::marks(&self) -> Vec<Mark>` (hajlítások és végzések `s` szerint rendezve, `n` 1-től)
- Szabály (a végző geometriája): a drót az `E` végpontban `u` irányban ér véget; a hurok középvonal-sugara `rc = max(outer_d/2 − d/2, d)`; a kör középpontja `C = E + u·rc`; pontok `C + rc·(−u·cos t + w·sin t)`, `t ∈ [0, 2π]`, ahol `w` az `u`-ra merőleges irány, `ref_n`-ből `plane_deg`-gel elforgatva az `u` körül; a körbeérés végén `n = u × w` irányban `d·0,9`-cel kitérít (a drót a saját szárát ne metssze). A hossz ≈ `2π·rc`. A spirál ugyanígy, de a sugár `rc`-ről lineárisan `d`-ig csökken `turns` fordulat alatt. A `WirePart` végén `u` az utolsó szakasz iránya, az elején a visszafelé irány; `ref_n` az utolsó hajlítás síkjának normálisa, hajlítás nélkül `any_perpendicular(u)`.

- [ ] **Step 1: Failing tests:**
  - `eye_wire_length_matches_the_formula`: `d = 1`, `outer_d = 4,5` mindkét végén, szár 14 mm → `length() ≈ 14 + 2·2π·1,75` (±0,05) = 36,0.
  - `eye_closes_back_beside_the_shaft`: a hurok utolsó pontja `E`-től `≤ d` távolságra van, és nem azonos vele.
  - `eye_marks_span_the_loop`: a rúd `marks()` pontosan két `Eye` jelölést ad: az elsőé `s = 0`, `s_end ≈ 11,0`, a másodiké `s ≈ 25,0`, `s_end ≈ 36,0`; `n` 1 és 2.
  - `spiral_is_longer_with_more_turns_and_finite`: 1,5 és 3 fordulat → a hossz nő; `outer_d` kicsi (2,0) mellett minden érték véges.
  - `marks_are_numbered_in_wire_order`: 2 hajlítás + 1 hurok → növekvő `s`, `n == 1,2,3`.
  - `loop_plane_follows_plane_deg`: a hurok pontjai `plane_deg = 0` mellett az `z = 0` síkban, `plane_deg = 90` mellett az `y = 0` síkban vannak (egyenes drót az x tengelyen, ±0,2 a kitérésen belül).
- [ ] **Step 2:** `cargo test -p beads-core lab::wire` → az új tesztek hibáznak.
- [ ] **Step 3:** Valósítsd meg. A `length`, `centre_line`, `bends` s-értékei a hurok/spirál hosszát az elején eltolásként, a végén utótagként tartalmazzák. A `Coil`/`Tail` jelölés itt csak típus, használata a 5. feladatban.
- [ ] **Step 4:** Zöld (a 3. feladat tesztjei is).
- [ ] **Step 5:** Commit: `lab: eye and spiral end features, marks`

### Task 5: Tekercs alkatrész (paraméteres, tüskékkel)

**Files:**
- Create: `beads-core/src/lab/coil.rs`; Modify: `lab/mod.rs`

**Interfaces:**
- Consumes: `vec3`, `wire::{EndFeature, Mark, MarkKind, feature_points}`.
- Produces: `pub struct CoilPart { pub d: f64, pub material: usize, pub turns: f64, pub mandrel_d: f64, pub pitch: f64, pub tail_a: f64, pub tail_b: f64, pub lean_deg: f64, pub phase_deg: f64, pub end_a: EndFeature, pub end_b: EndFeature }`; `CoilPart::new(d: f64, material: usize, turns: f64, mandrel_d: f64) -> CoilPart` (alapértékek: `pitch = d`, tüskék 4,0 mm, `lean_deg = 28.6`, `phase_deg = 0`, végek `Plain`); `length(&self) -> f64`, `centre_line(&self) -> Vec<V3>`, `marks(&self) -> Vec<Mark>`, `point_at(&self, s: f64) -> V3`.
- Geometria: a tengely +x, a tekercs közepe az origóban; a menet középvonal-sugara `rs = mandrel_d/2 + d/2`; a spirál pontjai `(x, rs·cos φ, rs·sin φ)`, `φ = phase + t`, `t ∈ [0, 2π·turns]`, `x` lineárisan `−turns·pitch/2`-től `+turns·pitch/2`-ig. Az A tüske a spirál elejéből, a B a végéből indul radiálisan kifelé és a tekercstől `lean_deg`-gel eltávolodva a tengely mentén; a hosszuk `tail_a` / `tail_b`; a végükön az `end_*` végző (`feature_points`). A hossz: `turns·√((2π·rs)² + pitch²)` + a két tüske (a végzőkkel). A jelölések: `Tail` (az A tüske, `s`..), `Coil { turns }` (a spirál `s`..`s_end`), `Tail` (a B tüske).

- [ ] **Step 1: Failing tests:**
  - `coil_length_matches_the_formula`: `d = 1`, `turns = 3,5`, `mandrel_d = 1` → `rs = 1,0`; `length() ≈ 3,5·√((2π)² + 1) + 4 + 4 = 30,27` (±0,05).
  - `coil_hugs_the_mandrel`: a spirál közepe a tengelytől `rs` távolságra van (±0,01), az A tüske csúcsa `> rs + 3` távolságra.
  - `half_turn_puts_the_tails_on_opposite_sides`: `turns = 3,5` → a két tüske tengelyre merőleges iránya ellentétes (skaláris szorzat `< 0`); `turns = 3,0` → azonos oldalon (`> 0`).
  - `coil_marks_cover_tail_coil_tail`: három jelölés `Tail, Coil, Tail`, `s`-ek növekvők, a `Coil` `s_end − s ≈ 22,27`; `n == 1,2,3`.
  - `curl_on_a_tail_adds_length`: `end_a = Spiral{outer_d: 3.0, turns: 1.5, plane_deg: 0}` → a hossz nagyobb, mint `Plain` mellett, és véges.
  - `coil_point_at_hits_the_ends`: `point_at(0)` az A tüske csúcsa, `point_at(length())` a B tüske csúcsa.
- [ ] **Step 2:** hibázik. **Step 3:** megvalósítás (a végzők a `feature_points`-szal; `ref_n` a tekercs érintője a tüske-végen). **Step 4:** zöld. **Step 5:** Commit: `lab: parametric coil part`

### Task 6: Gyűrű és gyöngy alkatrész

**Files:**
- Create: `beads-core/src/lab/ring.rs` (`RingPart`) és `beads-core/src/lab/bead.rs` (`BeadPart`); Modify: `lab/mod.rs`

**Interfaces:**
- Produces: `pub struct RingPart { pub d: f64, pub material: usize, pub inner_d: f64 }` + `length(&self) -> f64` (`π·(inner_d + d)`), `centre_line(&self) -> Vec<V3>` (az xy síkban, az origó körül, 49 pont, az első és az utolsó azonos), `marks(&self) -> Vec<Mark>` (üres). `pub struct BeadPart { pub diameter: f64, pub hole_d: f64, pub rgb: [u8; 3] }` (nincs vágáshossz).

- [ ] **Step 1: Failing tests:** `ring_length_is_the_centre_line_circumference` (`d = 1`, `inner_d = 6` → `7π ≈ 21,99`); `ring_centre_line_is_closed_and_round` (első == utolsó, minden pont az origótól `(inner_d + d)/2` távolságra, ±0,01); `bead_has_no_wire_length` (típusszinten: a 7. feladatban `Part::length()` → `None`; itt csak: a mezők tartománya, `hole_d < diameter` szorítás egy `clamp()` metódusban: `hole_d` legfeljebb `0,9·diameter`).
- [ ] **Step 2–4:** hibázik; megvalósítás; zöld. **Step 5:** Commit: `lab: ring and bead parts`

### Task 7: Alkatrész-egyesítés, terv (Design) és mentés

**Files:**
- Create: `beads-core/src/lab/design.rs`; Modify: `lab/mod.rs`

**Interfaces:**
- Consumes: az összes korábbi alkatrésztípus, `Library`.
- Produces:
  - `pub enum PartKind { Wire(WirePart), Coil(CoilPart), Ring(RingPart), Bead(BeadPart) }`
  - `pub struct Placement { pub origin: V3, pub rot_deg: V3 }` (x, y, z Euler-fok, ebben a sorrendben alkalmazva)
  - `pub struct Part { pub name: String, pub kind: PartKind, pub note: String, pub place: Placement }`
  - `pub struct Design { pub name: String, pub hold_mm: f64, pub parts: Vec<Part> }` (`hold_mm` alapérték 3,0: a drót mindkét végén hagyott fogási ráhagyás)
  - `Part::length(&self) -> Option<f64>` (gyöngy: `None`), `Part::wire_d(&self) -> Option<f64>`, `Part::marks(&self) -> Vec<Mark>`, `Part::centre_line(&self) -> Vec<V3>` (a saját keretében), `Part::point_at(&self, s: f64) -> V3`, `Part::cut_length(&self, hold_mm: f64) -> Option<f64>` (`length + 2·hold`)
  - `Design::write(&self) -> String`, `Design::read(text: &str, lib: &Library) -> Design` (a `lib` az anyagindex szorításához).
- Szöveges formátum: `[Lab]` (név, `hold_mm`), majd részenként `[Part]` (`kind = wire|coil|ring|bead`, a mezők, a drótnál `node = x y z r` sorok, `start`/`end` végző sorok), a `note` **fenntartott karakterek nélkül** kódolva: `\` → `\\`, sortörés → `\n`, `=`/`#`/`[` a sor elején a kulcs-érték szerkezet miatt a kulcs mögött érték, ezért csak az érték kódolandó (`\n`, `\\`).

- [ ] **Step 1: Failing tests:**
  - `design_round_trips`: minta `Design` (egy `Wire` hurokkal, egy `Coil`, egy `Ring`, egy `Bead`) → `read(&write(), &lib) == design`.
  - `note_with_special_characters_round_trips` (**Review Focus 5**): `note = "1. sor\n2. sor = [x] # kommentnek tűnik \\ vissza"`.
  - `wild_values_are_tamed` (**Review Focus 4**): `d = -3`, `NaN` koordináta, `1e12` koordináta, `material = 999`, `hold_mm = -5`, `turns = 1e9` → a beolvasás nem pánikol; `d > 0`, minden érték véges, `material < lib.materials.len()`, `hold_mm >= 0`.
  - `part_length_and_cut_length`: egy 30 mm-es egyenes drót `cut_length(3.0) == Some(36.0)`; gyöngynél `None`.
  - `unknown_lines_are_ignored`: ismeretlen kulcsok és üres sorok nem rontják el a beolvasást.
- [ ] **Step 2–4:** hibázik; megvalósítás (a mezőket szorító `clamp` minden típuson); zöld. **Step 5:** Commit: `lab: part enum, design and text save`

### Task 8: Szétbontás-adat (Card)

**Files:**
- Create: `beads-core/src/lab/card.rs`; Modify: `lab/mod.rs`

**Interfaces:**
- Consumes: `Design`, `Part`, `Library`, `Mark`, `Tube`, `Scene3d`.
- Produces:
  - `pub enum WireEnd { Start, End }`
  - `pub struct Card { pub name: String, pub note: String, pub material_name: String, pub wire_d: Option<f64>, pub length_mm: Option<f64>, pub cut_mm: Option<f64>, pub hold_mm: f64, pub marks: Vec<Mark>, pub tubes: Vec<Tube>, pub beads: Vec<([f64; 3], f64, [u8; 3])>, pub marker_points: Vec<(usize, V3)> }`
  - `pub fn card(design: &Design, lib: &Library, index: usize, end: WireEnd) -> Card` (rossz `index` → üres kártya, nem pánik)
  - `pub struct Tick { pub mm: f64, pub major: bool }`; `pub fn ruler_ticks(length_mm: f64) -> Vec<Tick>` (minden 1 mm, 5-ösönként `major`, a `0`-tól a hosszig).
- Szabály: a `marks` mm-értékei a **drót fizikai végétől** mérődnek, ezért `+ hold_mm`; `End` esetén `s' = cut_mm − (s + hold)`, a `s`/`s_end` felcserélve, és a jelölések **újraszámozva**, hogy az 1. a választott véghez legközelebbi legyen. A `marker_points` az `n` jelölés `s`-hez tartozó pontja a **kész alkatrészen** (`Part::point_at`), a `Placement` alkalmazva. A `tubes` a kész alkatrész középvonala a `Placement`-tel és az anyag színével, `d` vastagsággal.

- [ ] **Step 1: Failing tests:** `marks_include_the_hold_offset` (30 mm-es egyenes drót, 1 hajlítás 10 mm-nél, `hold_mm = 3` → a jelölés `s == 13`); `end_flip_mirrors_and_renumbers` (`End`: `s' == cut − 13`, a két hajlítás sorrendje megfordul, `n` 1,2); `bead_card_has_no_wire_numbers` (`length_mm == None`, `marks` üres, `beads.len() == 1`); `invalid_index_gives_an_empty_card`; `ruler_ticks_every_mm_major_every_5` (`ruler_ticks(12.0)`: 13 jelölés, `major` a 0, 5, 10-nél); `zero_length_wire_card_works` (**Review Focus 1**): 1 pontos drót `End` oldalról is; `marker_points_lie_on_the_finished_part` (a jelölés pontja a `centre_line`-tól ≤ 0,05 mm-re).
- [ ] **Step 2–4:** hibázik; megvalósítás; zöld. **Step 5:** Commit: `lab: decomposition card data`

### Task 9: Tüskés szem minta és kereszt-ellenőrzés a mostani modellel

**Files:**
- Create: `beads-core/src/lab/samples.rs`; Modify: `lab/mod.rs`

**Interfaces:**
- Consumes: `Design`, `WirePart`, `CoilPart`, `linkchain::LinkType`.
- Produces: `pub struct BarbedSpec { pub d_rod: f64, pub d_barb: f64, pub rod_mm: f64, pub eye_mm: f64, pub barbs: usize, pub barb_mm: f64, pub wraps: f64 }`; `pub fn barbed_link(spec: &BarbedSpec) -> Design` (egy `Wire` rúd, mindkét végén `Loop`, a szár x mentén, + `barbs` db `Coil`, mindegyik 90°-kal elforgatott `phase_deg`-gel, a rúd szárára helyezve a `LinkType::barb_x` szerinti helyeken, `mandrel_d = d_rod`); `pub fn barbed_link_steel() -> Design` (1,0 mm acél, `rod_mm 22`, `eye_mm 4,5`, 2 tekercs, `barb_mm 4`, `wraps 3,5`; ez a böngészős mockup példája: rúd vágása 42,0, tekercs 36,3).

- [ ] **Step 1: Failing tests:** `steel_sample_matches_the_mockup_numbers` (rúd `cut_length(3.0) ≈ 42,0` ±0,1; tekercs `≈ 36,3` ±0,1; a rúd két `Eye` jelölést ad, `Eye` `s_end ≈ 11,0`); `agrees_with_the_chain_links_model` (`LinkType::default()` számaival: `d = gauge_mm(20)`, `rod_mm 24`, `eye_mm 4,5`, 2 tekercs, `barb_mm 5`, `wraps 3,5`; a rúd és a tekercs `cut_length(3.0)` a `LinkType::cuts()` megfelelő értékeitől ≤ 0,3 mm-re tér el); `coils_sit_on_the_shaft` (a tekercs-origók x koordinátái a `LinkType::barb_x()` értékei ±0,01, sorrendben); `sample_round_trips_through_save`.
- [ ] **Step 2–4:** hibázik; megvalósítás; zöld. **Step 5:** Commit: `lab: barbed link sample with cross-check`

### Task 10: A Wire Lab fül (csak olvasható) és dokumentáció

**Files:**
- Modify: `beads-core/src/stone3d.rs` (új `Scene3d::project`)
- Create: `beads-app/src/app/lab_tab.rs`
- Modify: `beads-app/src/app.rs` (a `Tab` enum, `TABS` 18 elemű, `update` ág, `mod lab_tab;`, állapotmezők), `README.md`

**Interfaces:**
- Consumes: `lab::{card, ruler_ticks, Card, Design, Library, WireEnd, samples::barbed_link_steel}`.
- Produces: `pub fn project(&self, view: View3d, p: [f64; 3]) -> (f64, f64)` a `Scene3d`-en: a pont nézeti (x, y) koordinátája mm-ben, ugyanaz a forgatás, mint az `items`-ben; `BeadApp::lab_tab(&mut self, ui: &mut egui::Ui)`; állapot: `lab_lib: Library`, `lab_design: Design`, `lab_sel: usize`, `lab_end: WireEnd`, `lab_view: View3d`, `lab_zoom: Zoom3d`.

- [ ] **Step 1: Failing test** `stone3d.rs`-ben: `project_matches_the_view_rotation`: `yaw = 0, pitch = 0`, `centre = [1,2,3]` → `project(view, [4,6,9]) == (3.0, 4.0)`; `yaw = π/2` mellett a `[1,0,0]` irányú pont `x` koordinátája 0 körüli (±1e-9), a `z` irányúé `±` a távolság.
- [ ] **Step 2:** hibázik. **Step 3:** valósítsd meg az `items`-ben lévő `rot`/`at` logikából (ne duplikáld: emeld ki közös belső függvénybe).
- [ ] **Step 4:** zöld; commit: `stone3d: project a point through a View3d`.
- [ ] **Step 5: A fül.** `lab_tab.rs`: bal oldalt az alkatrészek listája (kijelölés) és a „drótvég: eleje / vége” választó; jobbra a **C elrendezés**: bal fél a kiegyenesített drót (egyenes vonal, `ruler_ticks`-ből vonalzó, a jelölések számozott körökkel a vonal fölött és az mm-érték alatta, a `Mark` `s..s_end` szakasz sávval), jobb fél a kész alkatrész (`paint_scene` a `Card.tubes`/`beads`-ből épített `Scene3d`-del, a `marker_points` számozott körei a `Scene3d::project` + a `paint_scene` ugyanazon skálázásával: `scale = (min(w,h) − 20) / (2·radius) · zoom.k`, középpont = a terület közepe + `zoom.pan`), alatta a méretek (vágáshossz, drót, anyag) és a felhasználó `note` szövege (itt csak megjelenítve). Egy beépített minta (`barbed_link_steel`) tölt be. A jelölések mm-értékei vesszővel, egy tizedesre (`14,0`).
- [ ] **Step 6: Futtatás és ellenőrzés:** `cargo build -p beads-app`, `cargo test --workspace` zöld; `cargo run -p beads-app` → a „Wire Lab” fülön a minta mindkét alkatrésze (rúd, 2 tekercs) kijelölhető, a számozás a két oldalon azonos, a „vége” választó megfordítja és újraszámozza a jelöléseket.
- [ ] **Step 7:** `README.md`: új „Wire Lab (előnézet)” pont a funkciók közé és egy rövid bekezdés a fül leírásával (csak olvasható szétbontás; a szerkesztő a következő terv).
- [ ] **Step 8:** Commit: `Wire Lab tab: read-only decomposition of the barbed link sample`

---

## Önellenőrzés (a terv szerzőjéé)

- **A spec lefedése (1. terv):** 4. rész (szerszám/anyag könyvtár, mm, szöveges mentés) – 2., 7. feladat; 6. rész szétbontás C elrendezés, mm a drótvégtől, választható végpont – 8., 10. feladat; paraméteres alakzatok – 4., 5., 6. feladat; `note` a felhasználó szövege – 7. feladat; „a program nem ír szöveget” – a `Card` csak adat. **A következő tervekre marad:** négynézetes szerkesztő és visszavonás (2.), lépések/„meddig van kész”/robbantott rajz/ellenőrzések (3.), kapcsolódási pontok/lánc/pánt/rétegek/nyomtatás/animáció (4.).
- **Típus-egyezés:** `Mark`/`MarkKind` a 4. feladatban definiált, az 5., 7., 8. használja; `WirePart`/`EndFeature`/`Node` a 3–4.; `Part::cut_length(hold)` a 7., a `Card` a 8. feladatban használja.
- **Arányok:** a szabályokat és a képleteket adja a terv; a függvénytörzseket nem.
