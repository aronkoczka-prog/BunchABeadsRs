# Wire Lab: assembly order, exploded view, checks – Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The designer builds the assembly order out of steps (which parts are present, how far each wire is bent, their own text), sees each step as an exploded drawing with arrows, and gets measured-geometry warnings (crossings, no tool for a radius, a ring or coil that cannot be threaded on).

**Architecture:** Steps live in the design (`Design.steps`, saved in the same text file, covered by the existing whole-design undo). A step names parts by **index** (kept right when parts are removed or moved). A wire's half-finished shape is computed from its finished centre line: the first N marks (bends, finished ends) from the chosen end are kept, the rest is straight. The exploded drawing is an ordinary `Scene3d` (parts shifted by an offset, arrows made of a thin tube and a small ball). The checks are pure functions over the design. The app gets a third mode, *Összeszerelés*, beside Szerkesztő and Szétbontás.

**Tech Stack:** Rust, `beads-core` (no dependencies), `beads-app` (egui 0.31). Software 3D (`Tube`, `Scene3d`, `paint_scene`).

**Spec:** `docs/superpowers/specs/2026-12-19-wire-lab-design.md` (sections 2/b, 6.3, 7, 9 phase 5, 11)

## Global Constraints

- The core stays dependency free and builds for desktop, wasm and Android; the tests are in the core.
- Millimetres; x right, y down, z towards the viewer.
- **The program writes no instruction text.** The designer's text (`Step.note`, `Part.note`) is shown and saved, never generated. Warnings may state measured numbers only.
- Saved as plain text `key = value`, values clamped on reading, no serde.
- Every edit is undoable (the whole-design `History`).
- "How far finished" is the **number of marks** (bends and finished ends, numbered along the wire as `Part::marks()` numbers them), counted from a chosen end; the default end is the start.
- A warning is a hint, never a block: the designer decides.

## Review Focus

- A design file saved before steps existed loads with no steps (Task 1).
- A part is removed or moved while steps refer to it: the steps still point at the same part, and a step never points at a part that no longer exists (Task 2).
- A step says "7 marks done" but the wire has 2 (the wire was edited later): the shape is the finished wire, no panic (Task 3).
- A wire with one point, NaN or zero length gives a finite shape (Task 3).
- An empty design, a design with no steps, a step with no parts: nothing panics, empty drawing (Tasks 4, 7).
- A ring or coil that lies beside a wire without a wire through it gives **no** threading warning (Task 6).
- Typing in a step's text box is one undo step (existing `Gesture`) (Task 7).

---

### Task 1: The step model and its file format

**Files:**
- Create: `beads-core/src/lab/steps.rs`
- Modify: `beads-core/src/lab/mod.rs` (add `pub mod steps;`), `beads-core/src/lab/design.rs` (field `steps` on `Design`, write/read), and every `Design { … }` literal the compiler reports (add `steps: vec![]`)
- Test: in `steps.rs` and `design.rs`

**Interfaces:**
- Produces (in `steps.rs`):
  ```rust
  #[derive(Clone, Debug, PartialEq)]
  pub struct StepPart { pub part: usize, pub done: usize, pub from: WireEnd, pub offset: V3 }
  #[derive(Clone, Debug, PartialEq, Default)]
  pub struct Step { pub name: String, pub note: String, pub parts: Vec<StepPart> }
  pub const MAX_STEPS: usize = 200;
  ```
  `WireEnd` is `lab::card::WireEnd` (`Start`, `End`). `Design.steps: Vec<Step>`.
- `done` is the marks done (ignored for coils, rings, beads: they are present or not). `offset` is the exploded shift in mm.

- [ ] **Step 1: Write the failing tests**
  - `a_design_with_steps_survives_write_and_read`: a design with two steps (one with parts `{part:0, done:2, from:End, offset:[0,-8,0]}` and `{part:1, done:0, from:Start, offset:[0.0;3]}`, names and notes containing `=`, a newline and a non-ASCII letter) reads back equal.
  - `an_old_file_without_steps_has_none`: `Design::read(&barbed_link_steel().write(), &lib).steps.is_empty()`.
  - `reading_tames_the_steps`: text with `part = 99 5 s 0 0 0` (index past the parts) is dropped; `part = 0 99999 e 1e9 NaN 0` gives `done <= 1000` and offsets finite within ±10 000; more than `MAX_STEPS` `[Step]` sections keep `MAX_STEPS`; a step part naming the same part twice keeps the first.
- [ ] **Step 2: Run them; expect compile failures / FAIL.** `cargo test -p beads-core lab::`
- [ ] **Step 3: Implement.** The file gets one `[Step]` section per step after the parts: `name = `, `note = ` (same `esc`/`unesc` as parts) and one `part = <index> <done> <s|e> <ox> <oy> <oz>` line per part. Reading is as tolerant as the part reader (unknown keys ignored; the reader already handles `[Part]`, add `[Step]`).
- [ ] **Step 4: Run all of `cargo test -p beads-core`; expect pass.**
- [ ] **Step 5: Commit** `Wire Lab: assembly steps in the design`.

### Task 2: Step edits that keep the part references right

**Files:**
- Modify: `beads-core/src/lab/steps.rs`, `beads-core/src/lab/edit.rs` (`remove_part`, `move_part`)
- Test: in those files

**Interfaces:**
- Consumes: Task 1 types.
- Produces (in `steps.rs`):
  ```rust
  pub fn add_step(design: &mut Design) -> usize;                       // copy of the last step's parts; first step empty; name "Lépés N" (lowest free N); returns its index
  pub fn remove_step(design: &mut Design, i: usize) -> bool;
  pub fn move_step(design: &mut Design, from: usize, to: usize) -> bool;
  pub fn set_present(design: &mut Design, step: usize, part: usize, present: bool); // present adds {done:0, from:Start, offset:[0;3]}; ignores a step or part that does not exist
  pub fn part_state_mut(design: &mut Design, step: usize, part: usize) -> Option<&mut StepPart>;
  pub fn is_new_in(design: &Design, step: usize, part: usize) -> bool; // present in `step`, not in `step - 1` (every present part is new in step 0)
  ```
  `remove_part` / `move_part` keep every step's `part` indexes pointing at the same part (a removed part leaves the steps; a move remaps).

- [ ] **Step 1: Write the failing tests**
  - `removing_a_part_removes_it_from_the_steps_and_shifts_the_rest`: steps referring to parts 0, 1, 2; `remove_part(1)`; steps now hold old 0 as 0 and old 2 as 1; none holds the removed one.
  - `moving_a_part_keeps_the_steps_on_the_same_part`: `move_part(0, 2)`: the step that held the first part now holds index 2, the others 0 and 1.
  - `add_step_copies_the_last_one_and_numbers_the_name`; `move_step_and_remove_step_report_bad_indexes` (false, nothing changes); `set_present_toggles_and_ignores_bad_indexes`; `is_new_in_is_true_only_where_a_part_first_appears`.
- [ ] **Step 2: Run; expect FAIL.**
- [ ] **Step 3: Implement** as in the Interfaces block; in `remove_part`/`move_part` rewrite the steps in the same function.
- [ ] **Step 4: Run `cargo test -p beads-core`; expect pass.**
- [ ] **Step 5: Commit** `Wire Lab: step edits that follow the parts`.

### Task 3: The half-finished shape of a wire

**Files:**
- Create: `beads-core/src/lab/partial.rs`; Modify: `beads-core/src/lab/mod.rs`
- Test: in `partial.rs`

**Interfaces:**
- Consumes: `WirePart::{marks, length, centre_line, point_at, nodes, start, end}`, `feature_len` (in `wire.rs`, `pub(crate)`), `card::WireEnd`.
- Produces:
  ```rust
  pub fn reversed(w: &WirePart) -> WirePart;                         // nodes reversed, start and end swapped: the same wire from its other end
  pub fn partial_line(w: &WirePart, done: usize, from: WireEnd) -> Vec<V3>;  // the centre line with the first `done` marks from `from` bent and the rest straight; always in the wire's own frame, in the wire's own Start→End order
  ```

**Behaviour (the algorithm the tests do not fix):** work on `w` for `Start`, on `reversed(w)` for `End` (and reverse the points back). With `marks = w.marks()` and `done = done.min(marks.len())`: if `done == marks.len()` return `w.centre_line()`. Otherwise the cut is `s_cut = marks[done - 1].s_end` (the finished part is the centre line up to arc length `s_cut`); for `done == 0` the cut point is `nodes[0].p − u·feature_len(&start, d)` with `u = unit(nodes[1].p − nodes[0].p)` (the wire unbent from its tip), direction `u`. For `done ≥ 1` the cut point is `point_at(s_cut)` and the direction is the unit of `point_at(s_cut + 1e-3) − point_at(s_cut)` (use `s_cut − 1e-3` if that is past the end). The rest is a straight polyline from the cut point along that direction for `length() − s_cut` (for `done == 0`, the whole `length()`), sampled every 1 mm. Wires with fewer than two nodes or non-finite data give the finished `centre_line()`.

- [ ] **Step 1: Write the failing tests** (a rod: two plain-end shaft nodes 30 mm apart with a `Loop{outer_d: 4.5}` at each end, `d = 1`; and a Z-shaped wire with two sharp bends)
  - `no_marks_done_is_a_straight_wire_of_the_same_length`: for the rod and for the Z wire `partial_line(w, 0, Start)` is collinear (every point within 1e-6 of the line through the first and last) and its polyline length is within 1e-3 of `w.length()`.
  - `all_marks_done_is_the_finished_centre_line`: `done = marks.len()` and `done = 99` both equal `w.centre_line()`.
  - `some_marks_done_keeps_the_finished_part_and_straightens_the_rest`: Z wire, `done = 1`: the points up to the first bend equal the finished centre line's, the points after are collinear and continue in the direction the wire has after the bend, total length within 1e-3 of `w.length()`.
  - `counting_from_the_end`: the rod with `done = 1, from = End` has the finished end loop at the wire's End and a straight start (its first points collinear, the last point equal to the finished wire's last point).
  - `bad_wires_give_finite_points`: one node, NaN node, two equal nodes: every coordinate finite, no panic.
- [ ] **Step 2: Run; expect FAIL.**
- [ ] **Step 3: Implement** as described.
- [ ] **Step 4: Run `cargo test -p beads-core lab::partial`; expect pass.**
- [ ] **Step 5: Commit** `Wire Lab: the half-finished shape of a wire`.

### Task 4: The step drawings

**Files:**
- Create: `beads-core/src/lab/explode.rs`; Modify: `beads-core/src/lab/mod.rs`
- Test: in `explode.rs`

**Interfaces:**
- Consumes: Tasks 1–3; `scene::scene_from`, `Tube`, `Scene3d`, `Part::place`, `partial_line`.
- Produces:
  ```rust
  pub fn step_scene(design: &Design, lib: &Library, step: usize, exploded: bool) -> Scene3d;
  pub fn auto_explode(design: &mut Design, step: usize);
  ```
  `step_scene` draws the parts present in the step in their placed frames, wires in their half-finished shape (`done`, `from`; a bead, coil and ring finished). Parts **new in the step** keep their colour, the others are dimmed the way `design_scene` dims (reuse its `dimmed`; make it `pub(crate)`). With `exploded` each part is shifted by its `offset`, and for every part with a non-zero offset an arrow is drawn from its shifted anchor (the placed `origin`) to its unshifted one: a tube of diameter 0.3 mm in `[200, 60, 60]` plus a ball of radius 0.8 mm at the arrow's head (`Scene3d.beads`). A step that does not exist gives the empty scene `scene_from(vec![], vec![])`.
  `auto_explode` sets offsets of the step's parts: the first part (by index) stays; the k-th other part moves `[0, −k·gap, 0]` with `gap = 6 mm + the larger of the two parts' widths in y` (my call; the designer edits the numbers).

- [ ] **Step 1: Write the failing tests** (the `barbed_link_steel` design plus a step list built in the test)
  - `an_unfinished_step_draws_the_straight_wire`: step 0 holds the rod with `done = 0`: the tube's points are collinear; with `done = 2` they equal the finished rod's.
  - `only_the_present_parts_are_drawn`: a step holding only the rod has one tube; adding the coil makes two.
  - `new_parts_keep_their_colour_and_the_others_are_dimmed`: step 0 rod, step 1 rod + coil: in step 1 the rod's tube colour differs from the library colour and the coil's equals it.
  - `exploding_shifts_the_parts_and_adds_an_arrow`: coil offset `[0,-10,0]`: its tube points are 10 mm higher in y than unexploded, and there is one more tube (the arrow) and one more ball, the ball at the unshifted anchor; with all offsets zero no arrow.
  - `auto_explode_separates_the_parts`: after it every part but the first has a non-zero offset and no two offsets are equal.
  - `a_missing_step_or_design_gives_an_empty_scene`.
- [ ] **Step 2: Run; expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test -p beads-core`; expect pass.**
- [ ] **Step 5: Commit** `Wire Lab: step and exploded drawings`.

### Task 5: Checks on the finished shape

**Files:**
- Create: `beads-core/src/lab/checks.rs`; Modify: `beads-core/src/lab/mod.rs`
- Test: in `checks.rs`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Clone, Debug, PartialEq)]
  pub enum Warning {
      Crossing { a: usize, b: usize, gap_mm: f64 },                    // a == b: the wire crosses itself
      NoTool { part: usize, mark_n: usize, radius_mm: f64 },
      CannotThread { step: usize, part: usize, onto: usize, need_mm: f64, room_mm: f64 }, // Task 6
  }
  pub fn check_shape(design: &Design, lib: &Library) -> Vec<Warning>;
  pub fn describe(w: &Warning, design: &Design) -> String;             // Hungarian, part names and measured numbers only
  ```
- `Crossing`: sample every non-bead part's finished centre line (placed) at most 0.5 mm apart; for two samples that are not neighbours (different parts, or the same part more than `4·d` apart along the wire) closer than `0.9·(d_a + d_b)/2` report the pair once with the smallest gap found. A coil on a rod touches (gap = `(d_rod + d_coil)/2`) and must **not** be reported. `NoTool`: for every `MarkKind::Bend` of a wire part, `lib.tools_for_radius(radius).is_empty()`.

- [ ] **Step 1: Write the failing tests**
  - `the_barbed_sample_has_no_crossings_and_a_tool_for_every_bend` (`barbed_link_steel`, default library).
  - `two_wires_through_each_other_are_reported`: two straight 20 mm wires of 1 mm crossing at their middles in the same plane → one `Crossing` with `gap_mm < 0.5`; moved 3 mm apart in z → none.
  - `a_wire_that_crosses_itself_is_reported_once`: a loop wire whose end passes through its start → one `Crossing{a:0,b:0,..}`.
  - `a_bend_with_no_tool_is_reported`: a bend of radius 15 mm (library jaws are 1–10 mm) → `NoTool` with `mark_n` the bend's number; radius 0 and radius 3 → none.
  - `describe_names_the_parts_and_the_numbers`: contains the part names and the mm value; never an instruction (assert it does not contain the Hungarian word "hajlítsd").
- [ ] **Step 2: Run; expect FAIL.**
- [ ] **Step 3: Implement.** Note for the runtime: this is O(n²) in samples; keep it, the app caches the result.
- [ ] **Step 4: Run `cargo test -p beads-core`; expect pass.**
- [ ] **Step 5: Commit** `Wire Lab: crossing and tool checks`.

### Task 6: The threading check

**Files:**
- Modify: `beads-core/src/lab/checks.rs`
- Test: in `checks.rs`

**Interfaces:**
- Consumes: Tasks 1–5.
- Produces: `pub fn check_steps(design: &Design) -> Vec<Warning>` (the `CannotThread` kind).

**Behaviour:** for every step `i ≥ 1` and every coil or ring `A` that is new in step `i` (`is_new_in`): its opening is `centre = place.origin`, `axis = place rotation of the x axis (coil) or z axis (ring)` (use `Placement::apply` on a point and the origin), `room = mandrel_d` (coil) or `inner_d` (ring), `half = turns·pitch/2 + d/2` (coil) or `d/2` (ring). For every wire `B` present in step `i − 1` (its shape is `partial_line` with **that** step's `done`/`from`, placed): `B` goes through `A` if a sample of `B` lies within `room/2 + d_B/2` of the axis and within `half` of the centre along it; take the first such `B` and sample. For each end of `B`, the portion of `B` between that end and the through-sample needs `need = 2·(largest distance of the portion's samples from the line through the through-sample along `B`'s local direction) + d_B`. `A` can be threaded from an end if `need ≤ room + 1e-6`; if neither end works report `CannotThread { step: i, part: A, onto: B, need_mm: the smaller need, room_mm: room }`. A part with no wire through it, or one that is not new, gives nothing.

- [ ] **Step 1: Write the failing tests** (the barbed rod, 30 mm shaft with a 4.5 mm eye at each end; the coil's mandrel equals the rod diameter)
  - `a_coil_threads_on_a_rod_with_one_end_still_straight`: step 0 rod `done = 1`; step 1 rod `done = 1` + coil → no warning.
  - `a_coil_cannot_thread_on_a_rod_with_both_eyes_closed`: step 0 rod `done = 2`; step 1 rod `done = 2` + coil → one `CannotThread` with `need_mm > room_mm`.
  - `the_second_eye_may_be_bent_after_the_coil_is_on`: step 0 rod `done = 1`, step 1 rod `done = 1` + coil, step 2 rod `done = 2` + coil → no warning (the check reads the earlier step's shape).
  - `a_ring_beside_a_wire_is_no_problem`: a ring placed 30 mm away from the rod, new in step 1 → none.
  - `a_ring_on_a_closed_eye_is_reported_but_on_a_straight_rod_is_not`: a ring of inner 6 mm placed on the shaft, rod `done = 0` → none; the same with `done = 2` → one.
- [ ] **Step 2: Run; expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `cargo test -p beads-core`; expect pass.**
- [ ] **Step 5: Commit** `Wire Lab: the threading check`.

### Task 7: The Összeszerelés mode

**Files:**
- Create: `beads-app/src/app/lab_assembly.rs`
- Modify: `beads-app/src/app/lab_editor.rs` (`LabMode::Assemble`), `beads-app/src/app/lab_tab.rs` (the mode toggle and the call), `beads-app/src/app.rs` (`mod lab_assembly;`, fields `lab_step: usize`, `lab_checks: Option<(u64, Vec<Warning>)>`, initial values)
- Test: in `lab_assembly.rs`

**Interfaces:**
- Consumes: Tasks 1–6, `Gesture` (`lab_panel`), `History`, `paint_scene`, `Zoom3d`, the existing 3D drag-to-rotate helper the editor uses.
- Produces: `pub(super) fn assembly_mode(…)`, with the same receiver and arguments shape as the neighbouring `lab_editor` / `lab_tab` mode functions, plus a pure `pub(super) fn warning_lines(design: &Design, lib: &Library) -> Vec<String>` (check_shape + check_steps, each through `describe`) that the tests call.

**Layout:** left column: the step list (select, `+ Lépés`, delete, move up/down); below it the selected step: a one-line name, a multi-line **note** (the designer's own text), then one row per design part: a checkbox "benne van"; for a wire also a `DragValue` "kész hajlítás" (0..=marks count) with a "Kezdőtől/Végtől" combo, and three `DragValue`s for the offset; a "Automatikus széthúzás" button (`auto_explode`). Right: the step's `step_scene(.., exploded)` in the 3D pane with a "Robbantott" checkbox, below it the warnings from `check_shape` + `check_steps` as plain lines through `describe`. The checks are cached on `lab_rev` like the card. Every change goes through `Gesture`/`History` like the properties panel.

- [ ] **Step 1: Write the failing tests**
  - `the_assembly_tab_draws_for_every_state`: headless egui run (the existing smoke-test pattern in `lab_panel`) for: no steps, one step with no parts, the sample with three steps, a step index past the end (must be clamped), an empty design.
  - `editing_a_step_is_undoable`: toggling a part present, changing `done` and typing in the note are each undone by one `History` undo.
  - `a_typing_session_in_the_step_note_is_one_undo_step`.
  - `the_assembly_tab_shows_a_threading_warning`: the sample design with the both-eyes-closed step list from Task 6 produces a line containing the coil's name in the warning list function (test the function that builds the list, not pixels).
- [ ] **Step 2: Run; expect FAIL.**
- [ ] **Step 3: Implement.** The two existing modes keep working; the toggle order is Szerkesztő · Szétbontás · Összeszerelés. The selected step is kept valid after deletes (`lab_step` is clamped each frame).
- [ ] **Step 4: Run `cargo test --workspace`; expect pass, and `cargo build -p beads-app` with no warnings (close the running `BunchABeads.exe` first).**
- [ ] **Step 5: Commit** `Wire Lab: the assembly mode`.

### Task 8: Documentation and the spec's status

**Files:**
- Modify: `README.md` (the Wire Lab paragraph), `docs/superpowers/specs/2026-12-19-wire-lab-design.md` (line 3 status: plans 1–3 done, 4 remaining)

- [ ] **Step 1: Update both**, stating plainly what exists now (steps, how-far-finished, exploded drawing, three checks) and what does not (connectors, chain/strap/layers on the new link, printing, animation, numbers drawn on the exploded picture).
- [ ] **Step 2: Run `cargo test --workspace`; expect pass.**
- [ ] **Step 3: Commit** `Wire Lab: documentation for the assembly mode`.

---

## Self-review notes

- Spec coverage: sections 2/b (steps, how far finished) → Tasks 1–3; 6.3 (steps, exploded drawing with arrows) → Tasks 4, 7; 7 (crossing, tool radius, threading from geometry, cut length already shown on the cards) → Tasks 5–6; 11 (marks counted, end choosable) → Task 3. Not here by design: printing sheet and animation (phase 7), connectors and chain (phase 6).
- Calls I made (the designer can overrule): steps name parts by index with the fix-up in `remove_part`/`move_part` (not stable ids); "meddig van kész" counts marks including finished ends, from a chosen end; a new step starts as a copy of the previous one; parts new in a step stand out and the rest is dimmed; arrows are thin tubes with a ball, so the existing painter is enough; **no numbers are drawn on the exploded picture** (the painter has no text; the parts are listed by name beside it); the threading check reads the wire's shape from the **previous** step; warnings are short factual lines (names and mm), never instructions.
- Types match across tasks: `Step`, `StepPart { part, done, from, offset }`, `WireEnd`, `Warning` (three kinds), `partial_line`, `step_scene`, `auto_explode`, `check_shape`, `check_steps`, `describe`.
