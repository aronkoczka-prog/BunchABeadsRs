# Bunch-a-Beads Pattern Designer

Design bead necklaces and bracelets on screen before you string them. Choose beads from your own photo library, build patterns (or let it make automatic designs in matching colours), and see the finished piece as a circle, a straight strand, or hanging between two hands. It works out the length, a material list, the cost, and what you still need to buy, and prints a one-page design sheet.

It's a cross-platform Rust rewrite of the 2013 Visual Basic program *Bunch-a-Beads Pattern Design Pro*, and runs on Windows, Linux and macOS.

> **This is a fork.** Bunch-a-Beads is written by David Bunch: the original project is [geodave810/BunchABeadsRs](https://github.com/geodave810/BunchABeadsRs). This fork ([aronkoczka-prog/BunchABeadsRs](https://github.com/aronkoczka-prog/BunchABeadsRs)) adds a **Chain Links** tab for designing your own wire chain links and making them into chains, watch straps and layered necklaces or bracelets. It is not the original project and isn't endorsed by its author. Everything else is David Bunch's work, used under its MIT licence (see [License](#license)). The downloads and the web version below are the original's and don't include the Chain Links tab; to try it, build this fork yourself (see *Building it yourself*).

![Bunch-a-Beads Pattern Designer](images/BunchABeadsRs_cover.jpg)

## Download
Ready-to-run downloads for Windows, Linux and macOS (the original program, without Chain Links) are on the [**Releases**](https://github.com/geodave810/BunchABeadsRs/releases) page of the original project. Each one holds the program and a `BAB_library` folder of sample beads, clasps, crimps, pendants and designs.

1. Unzip it anywhere and run `BunchABeads` (Windows: `BunchABeads.exe`). Windows may say "Windows protected your PC" because the program isn't signed: click **More info > Run anyway**. On a Mac, right-click it and choose **Open** the first time.
2. On the **Bead & Clasp Folders** tab, choose `BAB_library` as the **Main Folder**.
3. Back on the **Main** tab, try **Slide Show of Designs**, or pick beads and build your own pattern.

**Try it without installing:** the web version runs in a browser at [zewind.com/bab.htm](https://www.zewind.com/bab.htm).

**Manual:** [Bunch-a-Beads User Manual (PDF)](docs/Bunch-a-Beads-Manual.pdf) explains every tab. It's also in every download, with the one-page flowchart below.

## Features
- Design from photos of your own beads, or beads drawn by the built-in **Bead Maker** (round, faceted, rondelle, tube, chip and more, in glass, stone, pearl, metal or wood, or wrapped with a stone photo).
- Up to 5 patterns of 12 beads, repeated to the length you want: linear, mirrored, two-pattern, or a fully manual design. Drag beads to rearrange them; undo anything.
- Automatic designs, random or symmetrical, in matching, contrasting or other colour schemes, plus a slide show.
- Clasps, 0 to 2 crimp beads per end, and pendants: hanging from a bail, or strung through a side-drilled hole between the beads.
- See the design as a circle, a straight strand (with zoom), or hanging between two hands.
- Material list with length and wire to cut, an inventory with prices and a shopping list, and a one-page PDF design sheet.
- **Wire Links:** wire-wrapped bead links (rosary-style chain) and earrings, with wire lengths, a cut list and step-by-step instructions.
- **Wire Parts:** hand-made figure-8 links; S-hook, toggle and four kinds of hook clasp (plain, spiral, bead and double-wire) with figure-8, ring or spiral eyes; French ear wires and spiral head pins. Each comes with an animation of how to make it.
- **Stone Wraps:** a cabochon held in a classic wire frame (square frame wires bound with half-round wire, with prongs, a bail and spirals), in a cage (wires crossed into a star under the stone, the ribs brought up over it, with belts round the middle), or in a freeform wrap (loose, curving crossings, a new pattern at the press of a button). Turn the finished piece round in 3D to see it from any side. Oval, round, teardrop (point up or down), rectangle, marquise, arrowhead or pebble stones in any Bead Maker colour, with the wire to cut, the steps and an animation.
- **Rings & Bangles:** wire rings, bangles and cuffs made on a mandrel, in 3D, with the wire to cut, the steps and an animation. Rings are sized by US ring size; bangles and cuffs from the wrist measurement.
- **Chain Links:** design your own barbed chain link from wire (a rod with an eye at each end, and short pieces of wire wound round its shaft with their ends standing out like barbs), then make it into a chain, a **watch strap** (several chains side by side, joined with jump rings, as wide as your watch's lugs, shown flat or on the wrist with the watch on top) or **layered necklaces and bracelets** (up to four chains, each its own length, link and metal, on one clasp). With the wire to cut, the jump rings and clasp to buy, the steps, an animation, a PNG, a GIF and a PDF sheet.
- **Wire Lab (preview):** design wire jewellery in 3D, and take it apart part by part, for working a hard wire (such as steel) without test pieces. A **four-view editor** (top, front, side and a turnable 3D view) lets you drag the points of a wire in any view or type them in, with a bend radius at each point and a loop or spiral at the ends; add coils with tails, rings and beads; and undo anything. Each part can be shown **taken apart**: its wire **straightened, with a mm ruler from the wire's end and the marks numbered in mm**, and beside it the **finished part with the same numbers**. Tools and wire materials are an editable library, not fixed. An **assembly order** is made by you out of steps: which parts are there, how many of a wire's bends and finished ends are done (the rest of the wire stays straight), and your own text for each step. Each step is drawn as it stands or **pulled apart with arrows**, and the program warns, with measured numbers only, when wires pass through each other, when no tool in the library makes a bend, or when a coil or ring cannot be slid onto a wire in the order you chose. The program shows measurements only; the instructions are yours to write, in a text box for every part and every step.
- Opens bookmarks and settings from the 2013 program.
- Runs on Windows, Linux and macOS, and in a web browser.
- **Screen size:** laid out for 1280 x 820 or more (a 1366 x 768 or larger laptop is fine). On smaller screens, or with Windows display scaling turned up, everything is drawn smaller to fit, down to 60%; below about 1024 x 768 the text gets small. **Options > Screen Size** sets the size by hand.

### How you design a necklace or wire piece
![How you design a necklace or wire piece in Bunch-a-Beads](docs/flowchart-user.svg)

## Building it yourself

![How the code fits together](docs/flowchart-code.svg)


```
BunchABeadsRs/
├─ Cargo.toml          workspace: lists the two crates below
├─ beads-core/         all the bead logic, with no GUI and no dependencies
│  └─ src/  arc.rs       Arc Design: 2013 arc view and the hanging (catenary) view
│           colour.rs    bead colours from the photos, and colour schemes for automatic designs
│           inventory.rs stock, prices, costs and shopping lists
│           catalog.rs   bead pictures, sizes (300 dpi), BeadGuide .txt adjustments, folder scanning
│           pdf.rs       the one-page PDF design sheet (written directly, no libraries)
│           pattern.rs   12-slot patterns, shift/reorder, random and symmetrical automatic patterns
│           design.rs    filling a necklace length, clasp/crimps, circle and line layouts, material list
│           design_file.rs  saving/opening designs, plus import of 2013 bookmark files
│           manual.rs    manual edit designs (Edit Patterns tab)
│           render.rs    fit-to-screen maths and the "Save Image" renderer
│           settings.rs  BunchABeads.ini reading/writing, plus import of the 2013 BaBPro.ini
│           wire.rs      Wire Links: wrapped/simple-loop bead links, wire maths, drawing, files
│           wire_anim.rs Show Me How: step-by-step animations of making a loop or a part
│           wire_parts.rs Wire Parts: hand-made figure-8s, clasps, ear wires, spiral head pins
│           stone.rs     Stone Wraps: frame, cage and freeform wraps (geometry, wire, steps, animation)
│           stone3d.rs   Stone Wraps in 3D: the model, turning it, and drawing it farthest first
│           linkchain.rs Chain Links: the barbed rod link and a chain of them (geometry, wire, steps)
│           strap.rs     Chain Links: the watch strap, flat or on the wrist
│           layers.rs    Chain Links: layered necklaces and bracelets on one clasp
│           linkanim.rs  Chain Links: Show Me How
│           lab/        Wire Lab: library, free wire and bend data, coils, rings, beads, designs and saving, the decomposition card, assembly steps, exploded drawings and checks
│           beadmaker.rs the Bead Maker: draws bead pictures (shapes, materials, lighting)
│           memfs.rs     the web version's in-memory file store
│           rng.rs       small random number generator
└─ beads-app/          the program's window (egui / eframe), desktop and web
   ├─ src/  main.rs  app.rs  images.rs  settings_file.rs  text.rs
   │        platform.rs  files, dialogs and background work: desktop vs web
   ├─ assets/          the program icon
   ├─ web-samples/     sample beads, clasps, crimps, pendants and designs (also packed into each download)
   └─ index.html       the web page (built with Trunk)
```

The **core** builds unchanged for Windows, Linux, Mac, the web (WebAssembly) and Android. Only the window code in `beads-app` differs between platforms.

A Rust *crate* is one library or program. A *workspace* is a folder holding several crates that build together.

---

## One-time setup on Windows 11

### 1. Install Microsoft's C++ build tools
Rust on Windows uses Microsoft's linker. The easiest route is to let the Rust installer handle it in step 2: when it asks, choose **"Quick install via the Visual Studio Community installer"**. If you already installed Visual Studio with *Desktop development with C++* for the C++ attempt, you're already done with this step.

### 2. Install Rust
Download and run **rustup-init.exe** from <https://rustup.rs>, or run this in PowerShell:
```powershell
winget install --id Rustlang.Rustup -e
```
Accept the defaults (the `stable-x86_64-pc-windows-msvc` toolchain). Then **close and reopen PowerShell** and check that it worked:
```powershell
rustc --version
cargo --version
```
`cargo` is Rust's build tool and package manager in one. It downloads libraries and builds everything, so you don't need CMake or vcpkg.

### 3. Install an editor
You can keep using **Visual Studio 2022** to edit the files and run `cargo` in its terminal (View > Terminal). Its built-in Rust support is limited, though. For error highlighting and auto-completion as you type, use **Visual Studio Code** (<https://code.visualstudio.com>) with these extensions:
- **rust-analyzer**: shows errors as you type, auto-completion, "go to definition"
- **CodeLLDB**: lets you debug with breakpoints

### 4. Get the project and run it
Unzip the project to `C:\dev\BunchABeadsRs`, then:
```powershell
cd C:\dev\BunchABeadsRs
cargo test          # runs the core tests (10 of them)
cargo run           # builds and starts the program (debug build)
```
The first build downloads about 200 small libraries and takes a few minutes. After that, builds take seconds.

On first start, use **Bead Folder…** to point the program at your existing `C:\Bunch-a-BeadsPatternDesignPro\Beads` folder. It remembers the choice. Alternatively, put a `Beads` folder next to the .exe.

For the fast, final version use `cargo run --release`. The program is written to `target\release\BunchABeads.exe`, a single file you can copy anywhere.

### 5. Put it under version control (recommended)
```powershell
git init
git add .
git commit -m "Initial Rust port skeleton"
```
When you're ready to publish, create a repository on GitHub and push to it.

### Useful commands
| Command | What it does |
|---|---|
| `cargo run` | build and run (debug) |
| `cargo run --release` | build and run (optimized) |
| `cargo test` | run the tests |
| `cargo fmt` | tidy up the code formatting |
| `cargo clippy` | extra warnings and suggestions |
| `cargo update` | update libraries to their newest compatible versions |

### If the first build fails
The app code was written for **eframe 0.31** but couldn't be compiled where it was written. Small fixes may be needed. Copy the first error (from `error[E...]` down to the next blank line) and paste it to Claude.
- *"linker `link.exe` not found"*: the C++ build tools from step 1 are missing. Run the Visual Studio Installer and add *Desktop development with C++*.

---

## How it works, tab by tab
- **Beads:** the Beads folder and its sub-folders are scanned. Use the **Folder** drop-down to show one sub-folder (like 2013's "current bead folder") and the **Find** box to search by name.
- **Main tab** is laid out like the 2013 version. It shows all **five patterns**: choose one with its radio button or by clicking its preview. That pattern is the one you edit, the one Automatic Pattern fills, and the one the 1-pattern modes draw. The 2-pattern mode always uses Pattern 1 for the sides and Pattern 2 for the bottom. Saved designs remember which pattern was selected, and so do 2013 bookmarks.
  - 12 slots with Select and Remove buttons, and the Pattern 1/2 previews
  - **Double-click** a bead in the bead list (or its preview) to put it in the next empty slot
  - **Drag** a bead in the pattern to move it to another place (the others close up or make room)
  - **Ctrl+click** beads to select them (or use Select/Deselect mode), then **< Left** / **Right >** shifts them; with nothing selected the whole pattern moves round by one bead
  - Reorder and Swap
  - 1-pattern linear, 1-pattern mirrored and 2-pattern modes
  - length setting and Sides/Bottom Add/Sub buttons
  - Auto Refresh, Show Grid and Add Clasp
  - Automatic Pattern (random or symmetrical, from the chosen sub-folder) and Slide Show
  - **Swap ↔** and **Copy to** menus beside Reorder: swap or copy the selected pattern with any of the others
  - Save Image (2400 px PNG on the chosen background)
- **Clasps and crimps:**
  - The clasp's `Name_both.png` sits at the top of the circular view, with `Name_left.png` / `Name_right.png` at the ends of the linear view.
  - 0, 1 or 2 crimps are placed at each end.
  - Both are counted in the length and listed in the material list.
- **Options tab:**
  - clasp list (grouped by sub-folder) with previews of all three clasp pictures
  - crimp list and the crimps-per-end setting
  - background colour: White, Black, Light Blue, Light Green, or any custom colour
- **Bead & Clasp Folders tab:** choose the Beads, Clasps, Crimps, Bookmarks, Images and Automatic Designs folders, and see where the settings file is kept.
- **Saving designs (bookmarks):**
  - The File menu has **New** (Ctrl+N), **Open** (Ctrl+O), **Save** (Ctrl+S), **Save As** and **Bookmark** (Ctrl+B).
  - The tan **Bookmark** button saves straight into the Bookmarks folder with an automatic name like 2013's (e.g. `RedJaSmokeAngel_6_261116_1405.txt`).
  - The window title shows the file name, with `*` when there are unsaved changes. Quitting, New or Open asks whether to save those changes first.
- **Bookmarks tab:** lists every design in the Bookmarks folder, newest first, with a Find box. Click a design to preview it; double-click it or press **Open This Design** to open it. Previewing never changes your current design.
- **2013 bookmarks:** files starting `Bead Design File VersionPro 1.10/1.12` open directly, bringing in their patterns, mode, length, Left/Right/Bottom add-sub counts, clasp, crimps and background. The original file is never overwritten: Save asks for a new name. Manual-edit designs are kept for when the Edit Patterns tab is ported.
- **Left / Right / Bottom Add/Sub,** as in 2013, each showing its current count. Right works in the mirrored and 2-pattern modes, Bottom in 2-pattern mode.
- **Main Folder:** choose one folder that holds `Beads`, `Clasps`, `Crimps`, `Pendants`, `Bookmarks`, `Images` and `AutomaticDesigns`. Every one that exists is filled in, and Bookmarks and Images are created there if missing. Each folder can still be changed on its own.
- **Pendants tab:**
  - Pick a pendant and it hangs upright from the middle of the necklace: the bottom of the circular view, the centre of the linear view. It doesn't change the length and is listed in the material list.
  - Pendants come from the **Pendants** folder. If none is set, every bead with "Pendant" in its name is listed.
  - **Hangs from** moves the strand (the red line) up or down the pendant, with the design updating live.
  - **Strung: Through a side-drilled hole** is for pendants with no bail: the wire goes straight through, so the pendant sits in the middle of the strand between the beads and adds to the length. **Room on the strand** sets the gap between the beads either side (marked on the red line); it is saved as the width on line 2 of the `.txt` file, which is 0 for hanging pendants.
  - **Save Hang Point** writes it to the pendant's `.txt` file in the BeadGuide layout, which the 2013 program reads too. Without a file, a pendant hangs from 10% below its top.
  - **Show Pendant** on the Main tab turns it on and off. Saved designs remember the pendant.
- **Edit Patterns tab (manual edit designs):**
  - Build a necklace item by item from **patterns 1-5**, each Linear or Mirrored, and single beads.
  - Patterns stay linked: change Pattern 2 on the Main tab and every use of it in the design changes too.
  - **Each pattern row** has **+ Add** (to the end), **− Sub** (remove its last use), a count of how often it's used, **Insert** and **Replace**. Clicking the pattern's preview selects it (highlighted). Its beads are changed on the Main tab.
  - **The Bead row** uses the bead chosen in the bead list: **+ Add**, **Insert**, **Replace**.
  - **Delete** and **Split a Pattern Apart** work like 2013: choose the tool, then click items. Esc or **Done** ends the tool.
  - **The design is shown as a row of item blocks**, coloured by pattern, with gaps between them. While inserting, the gaps turn green: click one to insert there. Right-click a block to **Move Left/Right**, **Flip** linear/mirrored, **Split Apart** or **Delete**.
  - **Copy Main Design** (from 1-pattern linear or mirrored, or 2 patterns) starts from the Main design and keeps exactly the same beads. **Auto Generate 5 Patterns**, **Split ALL Patterns Apart** and **Clear Design** are there too.
  - The circular result is shown underneath. **Manual Edit Design** on the Main tab's "# of Patterns" shows it everywhere. Any change on this tab switches to it.
  - 2013 manual-edit bookmarks open as manual designs. The only exception is a mirrored *single bead*, which 2013 saved by list position; those are skipped and counted in the status bar.
- **Edit menu:** Duplicate any pattern to any other, Swap any two patterns, Clear any pattern, the manual design, or everything.
- **Arc Design tab:** the necklace opened at the clasp and held up by its ends, with the clasp halves at the ends and the pendant hanging straight down from the middle.
  - **Hanging (drag the hands):** two "hands" hold the ends. Drag either one: the necklace drapes between them like a real chain (a catenary curve) at its true length. Move the hands closer together and it hangs deeper; raise one to tilt it. **Reset Hands** puts them back.
  - **Magnify** (− / % / +, or Ctrl + mouse wheel) zooms the Hanging view. At 100 % it's the same size as the Arc view. **Fit** fits the necklace as it hangs now, and dragging the background moves the view.
  - **Arc (2013 style):** the strand follows part of a circle. Set the angle with **−10° / +10°**, type it, or drag left/right on the picture.
  - **Save Image** saves this view.
  - The choice and the hand positions are remembered in the settings file.
  - **Show: Strung necklace / Wire Links chain** (here and on the Circular Design tab) swaps in the bracelet or necklace from the Wire Links tab, wire, loops, clasp and pendant included, in all three views (hanging, arc and circle). Save Image and Print / PDF then save the chain, with the Wire Links material list on the PDF.
- **Material list on the picture:** as in 2013, the length, wire length and bead counts are written inside the circle, on screen and in saved images. Switch it off with **Material List on Picture**.
- **Print / PDF design sheet (File menu, Ctrl+P):** a one-page PDF with the design name, the picture and the full material list in one or two columns. It opens in your PDF viewer to print or email. Circular Design, Linear Design and Arc Design each print their own view.
- **Length presets:** the **▾** next to Length offers bracelet (6.5-7.5 in), anklet (9 in), choker (16 in), princess (18 in), matinee (22 in), opera (30 in) and rope (36 in). The material list shows how much **beading wire to cut**: the finished length plus 4 in for crimping.
- **Bead Maker tab:** draws natural-looking beads (round, oval, faceted round, faceted oval, bicone, rondelle, faceted rondelle, barrel, heishi, tube, cube, tumbled chip) in glass, mottled, banded, veined and speckled stone, lava, wood, pearl or metal, at the same 300 dpi scale as the photos. Pick a starting colour, shape, size and colours, press **New Pattern** for a different stone pattern, then **Save to Beads Folder** (saved under `Beads\Generated\...`, never overwriting). The **Photo texture** material wraps any stone picture round the bead (for example a free CC0 texture from ambientCG or Poly Haven). Pictures don't need to be seamless. Put them in a **Textures** folder (set on the Bead & Clasp Folders tab, or found automatically in the Main Folder) and they are listed in the Bead Maker; **Picture covers** sets how big the pattern looks. **Generate Sample Library** makes 450 beads in one go, so new users have beads to try without any photos.
- **Wire Links tab:** beads on wire joined by loops instead of strung on beading wire.
  - **Bracelet / Necklace** repeats a *link pattern* (up to 8 links, A-H) to the length you set, with the clasp chosen on the Options tab. **− Link / + Link** fine-tune it. **Earrings (pair)** hangs the links once from a French ear wire, optionally with the bottom link on a head pin. **Hoop earrings (pair)** puts the links' beads (A first) on a wire hoop.
  - **Bead dangles:** the **Dangle** box under the links holds the dangle's beads (top bead first; add, drag and remove them as on a link), made on a bought or hand-made spiral head pin with a loop at the top. On a bracelet or necklace, **Dangles: every 1, 2, 3…** hangs one at every join, every other join and so on, counted out both ways from the middle (skipping the middle join when a pendant hangs there). On earrings, **Dangles: N each** hangs a cluster of up to 5 from the bottom link's loop (the bottom link then keeps its loop instead of going on a head pin), fanned out so their beads sit side by side. On hoops they hang from the bottom of the hoop between the beads. Their beads and head pins (the smallest standard length long enough, or wire for spiral ones) go in the material list, the cut list and the steps.
  - **Hoop earrings:** a hoop of half-hard wire (10 to 80 mm across, 16 to 22 ga) with an eye rolled at one end and the other end bent up to hook into it; it goes through the ear. **Beaded** threads the beads (and the dangles' loops) on the hoop, centred at the bottom. **Wrapped** binds them to the outside of the hoop with thin dead-soft wire (24 to 30 ga), with a number of turns round the hoop between beads and at each end. Hoop wire: once round, plus the eye, the catch and 10 mm to trim. Wrapping wire: its turns round the hoop, plus the beads' length, plus 25 mm at each end.
  - **Automatic Pattern** makes a starting design from 2-3 beads in the chosen bead folder and colour scheme: bigger beads become focal beads with smaller accents either side (beads over 16 mm and pendants are left out). Press it again for another.
  - Each link is up to 8 beads on one piece of wire with a loop at each end. Pick a bead in the list on the left, then **+ Bead** on a link (press it again to put more beads on the same wire), or simply **double-click** the bead in the list or its preview. **Drag** a bead on a link to move it, also onto another link; click it to take it off. Links left empty are tidied away automatically. **How Wire Links works** at the top of the list explains it in four lines. **Up**, **Down**, **Copy** and **Delete** rearrange the links.
  - Wire: metal (copper, brass, bronze, sterling, Argentium® Silver, fine silver, gold-filled, rose gold-filled, silver-plated, stainless), gauge 14-28 AWG and temper. Loops: **Wrapped** (wraps and extra wire to hold while wrapping) or **Simple**, with the loop size. Join: **Loop to loop** or **Jump rings** (size and gauge).
  - The drawing shows the real wire: loops, wraps, jump rings and the ear wire, with joined loops turned at right angles as they are in real chain. Chains can be shown **Straight** or **Hanging**.
  - The list beside it gives the finished length (or earring drop), the wire to buy, a **cut list** per link, jump rings, head pins (the smallest standard length that's long enough), ear wires and step-by-step instructions, with costs when the Inventory has prices. Wire supplies appear on the Inventory tab (wire is counted in inches).
  - **Hand-made parts** from the Wire Parts tab: **Figure-8 links** as the join; a hand-made clasp instead of a bought one (an **S-hook**, a **toggle**, or a **plain, spiral, bead or double-wire hook** with a **figure-8, ring or spiral eye**, picked beside it; the bead hook uses the first bead of Link A); for earrings, **hand-made ear wires** and a **spiral** head pin. They are drawn in the design, their wire goes in the material list (per gauge: clasps use wire two sizes thicker), and the cut list and steps include them.
  - **Pendant** (beside the clasp on a bracelet or necklace) hangs a pendant from the middle of the chain: any pendant in your Pendants folder, or the Stone Wraps piece (tick **Hang on my Wire Links chain** on that tab, and it follows your changes). It's drawn in both views, listed in the materials, and the steps say to thread it on before closing the chain, between which links. The chain needs at least two links.
  - **Show Me How…** (beside the loop settings) opens an animation of making the loop, using your wire, loop size and wraps: grip, bend, roll round the round-nose jaw, hook on the next link, wrap, cut and tuck (or trim, roll and open for a simple loop). **Play / Pause**, **< Step** and **Step >**, a slider to any moment, three speeds, and the list of steps to jump to one. Drag the line above the controls to give the picture or the step list more room. **Save GIF…** saves the whole animation (any Show Me How: loops, Wire Parts, Stone Wraps) as an animated GIF, 480 px wide at 10 frames a second and the speed chosen, each step's caption written under the picture; the finished piece stays up for 3 seconds before it starts again. The GIF is written by the program itself (one shared palette of 256 colours, and only the part of each frame that changed), so it needs no extra libraries and works on the web too.
  - **Undo / Redo** (Ctrl+Z / Ctrl+Y) and **Edit > History** cover Wire Links changes too, named like "Wire: bead added to Link B". One undo list is shared by both kinds of design, so steps undo in the order you made them, whichever tab you're on.
  - The design is kept in `WireDesign.txt` next to the settings file between runs; **Save Wire Design As…** / **Open Wire Design…** keep named designs (plain text, beads by name). **Save Image** and **Print / PDF** work as on the other tabs.
  - Wire maths: a loop uses π × (loop size + wire) of wire; each wrap uses π × 2 wires; two hooked loops overlap by two wire thicknesses.
- **Wire Parts tab:** the component library. Pick a part on the left to see it drawn, set its size (figure-8 loop size, S-hook and hook length, toggle ring size (the bar follows it), eye size, spiral size and turns), and read the wire to cut and how to make it.
  - **Show Me How…** animates making it: the wire is bent along its shape a step at a time, with the round-nose jaw drawn the size of the curve being made, the chain-nose pliers holding the work, and the cutters trimming the end.
  - **Use in Wire Links** puts it in the design (as the join, the clasp, the ear wires or the bottom of the earrings).
  - The wrapped and simple loops are listed too, with their own Show Me How.
  - Every part is described once, as the path of its wire in the order it's bent; the drawing, the wire length, the steps and the animation all come from that.
- **Stone Wraps tab:** a stone in a **frame wrap**, a **cage** or a **freeform wrap**, or a drilled stone (a **briolette** or a **top-drilled drop**) on a wrapped loop, or a **tree of life**, picked in the **Style** list. The stone, bail, spirals and metal settings are shared by all of them.
  - **The stone:** shape (oval or round, teardrop with the point up or down, rectangle, marquise, arrowhead with the point down, or pebble: a lumpy tumbled-stone outline that changes with **New pattern**), width, height and thickness, and its **look**: any Bead Maker colour (turquoise, agate and so on), drawn as a lit dome. **New pattern** gives the same colours a different stone.
  - **The frame:** 2 to 4 frame wires (square, half hard) and their gauge, the binding wire's gauge (half-round, dead soft), 3, 5 or 7 bindings and the turns in each, 0 to 3 prongs each side, the bail, and the metal (shared with Wire Links).
  - **The bail** is folded over a rod held across the back, so the necklace goes through it from side to side. **Around a bead** (the usual way) takes the two bail wires up apart, one each side of the necklace's centre bead, so the bead sits between them; **Together** takes them up side by side. Set the centre bead's size and the rod's size. The drawing shows the necklace and the centre bead in place.
  - The drawing shows the finished pendant and its size. The list gives the stone, the wire of each kind (also in the inventory's prices), the cut list and the steps: tape and bind the frame wires, bend them round the stone, bind the ends above it, lift prongs over the front and back, fold the bail over a rod (so the necklace goes through it from side to side), and curl the other ends into spirals.
  - **The cage:** 2 to 4 cage wires (round, half hard; each makes two ribs) and their gauge, the binding and belt wire's gauge (round, dead soft), the binding turns, and 0 to 2 **belts**. The wires are crossed at their middles into a star and bound there; the stone sits on the star and the ribs come up over its front and back to be gathered and bound above it, then made into the bail and spirals like the frame wrap. A belt goes round the stone's middle, looped once round each rib, to keep the ribs from sliding. Each cage wire is the length down the front and up the back at its place, plus its end, plus 20 mm to hold; a belt is once round the stone's middle (its width and thickness), a loop round each rib, plus 40 mm.
  - **The freeform wrap:** 1 to 3 round wires (half hard). The middle of each wire goes against the edge of the stone low down on one side; one half goes up across the front and the other up across the back, round the edges and across the stone in turn, in gentle curves and different directions, and both meet at the top for the bail and spirals. So the top is held front and back: the first crossing comes down the front from the top diagonally to a side (the wires taking turns left and right, so two wires make an "A" on each face), the last goes back up to the top over the back from a side, and crossings over the back run corner to corner, top half to bottom half. Each crossing heads for the part of the edge furthest from those used so far, so the wire holds the stone all round. Set the crossings each way for each wire (1 to 3), an optional **front spiral** (a short wire rolled into a flat spiral, its tail wrapped round a crossing), and press **New wrap pattern** for another way round. Each wire is its drawn length, plus 8% for the curve over the dome of the stone, plus the stone's thickness for every time it goes round the edge, plus its end and 20 mm to hold.
  - **Briolette (drilled side to side)** and **Top-drilled drop (front to back):** one round wire (half hard, 24 ga by default) goes through the hole. For a briolette both ends come up into a triangle that meets above the stone (raised as far as it takes for the legs to clear the stone's shoulders); for a drop they come up over the front and the back and meet above the top. The long end is bent straight up, the short end wrapped round it twice and trimmed, and the long end makes a **wrapped loop**, turned sideways so the necklace goes through it from side to side, then wraps the neck. Set the wire, how far below the top the **hole** is, the **loop** size, the **neck wraps**, a **wrapped cap** (the tail keeps going down over the triangle and the top of the stone, nearly to the hole), and **Faceted** (the stone is drawn cut into facets). Choosing one of these styles while the stone is still the usual 22 x 30 mm cabochon turns it into a 12 x 18 mm teardrop (and back). The wire is a 15 mm short end, the hole, both legs, the neck, the loop, every wrap (and cap turn) round what it goes round, plus 25 mm to hold. In 3D the stone is rounded front and back with a thin edge, its pattern on both faces. Show Me How threads the wire, bends the legs up, wraps the short end, makes the loop and wraps the neck (and cap); wire inside the stone or behind it shows as dashes.
  - **Tree of life:** no stone. A ring of round half-hard wire (20 to 80 mm across, 14 to 20 ga) has a wrapped-loop bail at the top, turned sideways for the necklace. 3 to 16 thin dead-soft wires (24 to 30 ga) are folded over the bottom of the ring, each wire's two ends twisted round each other up to the middle (the roots), then all the ends twisted together into a trunk, split into 2 or 3 branches and then twigs of two or three ends, and each end wrapped twice round the upper ring, clear of the bail. **Leaves:** 0 to 3 bead chips on each end near the ring, in any Bead Maker colour (**New pattern** moves them about). Each thin wire is both its strands' paths (plus a tenth for the twist), its turns round the ring and 15 mm at each end to hold; the ring is once round plus the bail. The drawing shows the twists crossing in front of and behind each other; in 3D they twist round each other. Show Me How bends the ring and bail, folds on and twists the roots, twists the trunk, the branches and twigs, threads the leaves and wraps the ends.
  - Wire maths: each frame wire is the length round its place in the frame, plus its end (bail or spiral), plus 20 mm to hold; each binding is its turns round the bundle plus 16 mm.
  - **Turn it in 3D…** shows the finished piece as a 3D model: drag to turn it round and tip it, or tick **Spin**; **Front**, **Side**, **Back** and **Three-quarter** jump to those views, and **Save Picture** saves the view. The stone is a dome with a short straight edge and a flat back, its pattern on the dome; wire over the front lies on the dome, wire across the back lies flat against it, frame wires stack round the edge, and the bail folds over its rod to the back with the necklace through it, its ends wrapped round the bundle above the top binding. It is drawn with the program's own 2D drawing (no 3D graphics needed), so it works the same everywhere: wire on the side of the stone facing away first, then the stone, then the wire on the side facing you, each point of wire knowing which way the stone faces where it lies, and the wire split wherever it goes round the edge. A test compares the drawing with a pixel-by-pixel depth reference from 180 angles for each style, so no wire goes missing; where two wires cross very closely, one may now and then show through the other. It also opens from the Show Me How window once the animation has finished.
  - In **Show Me How** for a cage or a freeform wrap, wire running behind the stone shows through as pale-edged dashes, so you can follow it round the back.
  - **Show Me How…** animates it: the straight bundle is bound, bent round the stone, the ends lifted and bound, then the prongs, the folded bail and the spirals. **Save Image**, **Print / PDF** and **Copy List to Clipboard** as on Wire Links.
  - **Hang on my necklace** (a tick box, like the Pendants tab's) makes the piece the pendant on your strung design, and **Hang on my Wire Links chain** hangs it from the middle of your Wire Links chain; both keep it up to date: every change you make on the tab redraws it. It is saved as a life-size, see-through pendant picture, `StoneWrapsTabPendant.png`, without the necklace, with a BeadGuide `.txt` that sets its hang point where the necklace goes through the bail. It goes in the Pendants folder or, if none is set, in `Beads/Generated/Pendants` (its name ends in "Pendant", so it is listed as a pendant). A split bail is drawn without its centre bead: the bead in the middle of your necklace sits there. **Save a Copy as Pendant** keeps the piece as a pendant of its own (a new picture each time) to pick later on the Pendants tab.
  - Saved in the wire design file, in a `[Stone]` section, and covered by Undo.
- **Rings & Bangles tab:** wire rings, bangles and cuffs, drawn in 3D (drag the picture to turn it round; the mouse wheel or a pinch zooms in towards the pointer, right-drag or Shift-drag moves the picture, and **−**, **+** and **Fit** do the same with buttons, here, in Turn it in 3D and in Show Me How; **Reset View**; **Turn it in 3D…** opens the bigger window with Front, Side, Back and Spin, also from Show Me How once it's finished). The **Style** list has three groups. Rings come in eight traditional forms:
  - **Bead ring:** a bead on top, the wire coming out of its hole on each side and curving down to the band, which holds it up; each end of the wire goes round the mandrel the opposite way (1 to 3 times), then is coiled round the band beside the bead. **Spiral top ring:** the same band without a bead, each end coiled twice beside the top and rolled into a flat spiral lying on top. **Wrapped stone ring:** a cabochon (oval, rectangle, marquise or teardrop, in any Bead Maker colour) on top of the band, held by the two ends crossing over its far and near ends, then coiled beside it. **Twisted band:** two wires twisted together (one twist every few mm; Show Me How twists the pair straight, across the top of the mandrel, before bending it), bent round, the ends overlapping at the top and each coiled round the band on the other side. **Coiled band:** a core of 1 to 3 turns, bound all the way round with thin dead-soft wire. **Triquetra knot ring:** a wrapped band with a trinity knot on top (8 to 22 mm across): one wire bent into three interlaced loops, each crossing over and then under, held down by the band's ends coiled round the band and the knot's wire. **Celtic weave ring:** two wires crossing over and under each other in a wave, their loop tips tucked under two twisted-wire edges (the width sets how far apart the edges are); Each loop's tip goes out over an edge, round it and back underneath, so the wave is woven into the edges. **Loops** sets how many times the wires cross in the middle: **Auto** makes each loop a little longer than the band is wide, or untick it and pick the number (an even number on a ring, so each wire meets itself where the ends join). Show Me How twists the edges, weaves the strip flat across the mandrel, then bends it round so the ends meet underneath. **Braided ring:** the braided cuff's plait at ring size, always three strands, with 1 to 3 wires side by side in each (**Wires per strand**), plaited flat, bent round so the ends meet underneath, then turned round on the mandrel so the join is on top and covered with a coil of thin wire (the Celtic weave ring is turned the same way before its ends are twisted together).
  - **Size:** US ring sizes 3 to 15 in quarter sizes, with the inside diameter (11.63 mm + 0.8128 mm a size) and the EU size (the inside circumference in mm). The coils go round the inside of the band too, so the list suggests a quarter size up for a snug fit. Wire 16 to 22 ga (round, half hard), the metal shared with Wire Links.
  - **Wire maths:** each end is its turns round the mandrel, its coils (each turn round the band's bundle), the bead or the way over the stone, and 25 mm to hold; a spiral adds its own length; a twisted pair adds a tenth for the twist; a coiled band's thin wire is its turns all the way round.
  - **Show Me How** makes it on a ring mandrel, in 3D, from above and to one side: the band going round, the bead or stone, the coils and spirals (or the twist, or the coil all the way round). Then the mandrel goes and the ring turns once round. **Save GIF…** works here too. **Save Image** saves the ring as it's turned, 1600 px square.
  - **Bangles** go over the hand and are made round a bangle mandrel (or a round jar). **Bundled bangle:** 2 to 7 heavy wires side by side, bent round together and held by 2 to 8 evenly spaced bands of thin wire; the band over the join has four more turns, so it covers the ends. **Twisted bangle:** a twisted pair, like the twisted ring band, the ends overlapping at the top and coiled round the band on the other side. **Beaded bangle:** beads (any Bead Maker colour, 3 to 14 mm; the list says how many) on one heavy wire, with a wrapped loop lying flat at one end and a doubled hook at the other, its end coiled beside the last bead so the beads can't slide. **Adjustable sliding bangle:** one wire round one and a bit times, each end coiled round the other wire so the coils slide and it opens over the hand.
  - **Cuffs** are open at the back (a 25 mm, 1 in gap). They are made flat, then bent round an oval bracelet mandrel. **Woven cuff:** a frame wire bent back and forth into 3 to 6 rows with U-turns at the ends, and thin weaving wire wrapped once round each row in turn, across and back, all along (the list suggests working with about 1 m of weaving wire at a time). **Stone cuff:** 3 to 5 frame wires; a cabochon sits on the inner ones, the outer two spread round its edge, thin wire goes over each end of the stone, and bands of thin wire bind the bundle beside the stone and near the ends. **Scroll-end cuff:** 2 to 5 heavy wires bound in the middle and near each end, the ends spread apart into open spirals lying flat, side by side. **Beaded cuff:** a long narrow loop of frame wire with a row of beads between its sides; thin wire goes through each bead and coils along the sides between them. **Braided cuff:** three strands of 1 to 4 wires each, plaited over and under each other, gathered together and bound with thin wire at the ends. **Celtic weave cuff:** the Celtic weave at cuff size (12 to 40 mm wide, any number of loops), with the weave gathered in and bound at each end.
  - **Mix metals** (braided ring and cuff, Celtic weave ring and cuff): each part in its own metal, for example copper, silver and gold-filled strands in a braid, or copper and silver wave wires with silver edges in a Celtic weave. The first part uses the tab's metal and the others are picked beside it; the picture and Show Me How use those colours, and the material list and cut list give each metal's wire separately (a Celtic weave's thin wire, its edges and end bands, is in the edges' metal). Saved with the design.
  - **Size from the wrist** (5 to 9 in, picked in quarter inches): a bangle is the wrist divided by π plus 14 mm across inside (plus 8 mm for the sliding bangle, which opens), and the list gives its inside measure round so you can check it against your hand at the knuckles with the thumb folded in. A cuff's inside is an oval 1.3 times as wide as it is deep, measuring the wrist plus 10 mm round, less the gap. Heavy wire 14 to 20 ga (half hard), thin wire 20 to 28 ga (dead soft). Picking a bangle or cuff style picks its usual wires (for example 16 ga with 22 ga bands for a bundled bangle, 18 ga with 26 ga weaving wire for a woven cuff); picking a ring again puts the ring wires back.
  - **Show Me How** for a bangle bends the wires round the mandrel and adds the bands, coils, beads and hook; for a cuff it lays out the wires flat across the top of the mandrel, adds the weaving, bands, stone, spirals or beads, then bends the cuff round the mandrel (the view zooms in as it bends), and it turns round at the end.
  - In 3D, where wires lie side by side, each piece's body reaches half a wire over the joins with the pieces either side, so the band's wires draw cleanly.
  - Saved in the wire design file, in a `[Ring]` section (bangles and cuffs too, with `wrist`, `wires` and `bands`), and covered by Undo.
- **Chain Links tab:** your own chain links, in wire. A **link** is a **rod** (round wire with an eye at each end and a straight shaft between) with 0 to 4 **barb coils** on its shaft: each is a short piece of thinner wire wound round the shaft, its two cut ends standing out sideways like the barbs of barbed wire. Links hook into each other **eye to eye**, along their length, every other link turned a quarter turn so that the eyes link. Pick **Chain**, **Watch strap** or **Layers** at the top; the rod and barb settings are the same for all three: gauge and metal for the rod and for the barbs (so a link can be two metals), the rod's length and eye size, how many coils, how long the barbs are and how many turns each coil has (a half turn more puts the two ends on opposite sides). The picture is in 3D, turned and zoomed like the Rings & Bangles tab's, and the list beside it gives the wire to cut for each piece (6 mm is kept back on each to hold it), the materials and, with an inventory, the cost.
  - **Chain:** the link repeated to the **length** you pick (the number of whole links that comes nearest). Its width is across the barbs.
  - **Watch strap:** 1 to 4 chains side by side along the strap, joined at every link by a jump ring through the two neighbouring eyes. **Lug width** is the width of the whole strap (20 or 22 mm for most smartwatches); the chains are spaced to give it. If the chains can't be packed that close (their eyes and barbs need room), the tab says how wide it comes out instead. The strap's length is the **wrist** (5 to 9 in) plus 15 mm to slip the hand through, less the **watch case** (0 to 60 mm, the watch's length between its lugs). **Flat** shows the strap laid out; **On the wrist** bends it round an oval wrist (1.3 times as wide as deep, as for cuffs) with the watch on top. The list includes a clasp; the strap's ends are not yet joined to the watch's lugs in the picture.
  - **Layers:** 1 to 4 chains, each with its own link, metal and length, on one multi-strand clasp. A **necklace's** chains hang from the two sides of the neck (**Clasp sides apart**, 60 to 200 mm) as a chain does, the longest lowest; a **bracelet's** are loops round the wrist, the longest the loosest. **Add a layer** and **Remove the last** change how many; each layer has its own panel. Each layer's two ends go to the clasp on jump rings, which are listed with the clasp.
  - **Show Me How…** builds the piece a step at a time (the first rod, its barbs, the next link hooked on, the rest of the chain; for a strap, the other chains, the jump rings and then bending it round the wrist; for layers, each layer and then the clasp), each wire drawn along its length as it is made. It uses the same window as the other animations, with **Save GIF…**. **Save Image** saves the picture as it's turned, 1600 px square, and **Save PDF…** makes a sheet to print with the picture, the materials and the cuts.
  - **Saving:** the design is kept in `LinkDesign.txt` next to the settings file between runs, with the chain, the strap and the layers each remembered; **Save As…** and **Open…** keep named designs (plain text, as the Wire Links tab does).
- **Wire Lab tab (preview):** three ways of looking at the design, **Szerkesztő** (editor), **Szétbontás** (taken apart) and **Összeszerelés** (assembly steps, the exploded drawing and the warnings). **Open…** and **Save As…** keep named designs; the design is also saved by itself to `LabDesign.txt` next to the settings. **Vissza** and **Újra** (Ctrl+Z, Ctrl+Y) undo and redo: a whole drag, or all the typing in one field, is one step.
  - **Editor:** four views: top (x, z), front (x, y), side (z, y) and a 3D one you turn by dragging. The flat views have a mm grid and fit the whole design; the wheel zooms about the pointer, and the right or middle button (or Shift and drag) moves the view. Click a part to pick it, then drag its points (the picked point is red). **Kattintás: pontot vesz fel** adds a point where you click (into the segment under the pointer, or at the end of the wire); Delete removes the picked point (a wire keeps at least two). A point dragged in one view changes two of its coordinates; the third stays.
  - **Panel (right):** the parts' list with **+ Drót / Tekercs / Gyűrű / Gyöngy**, delete and move up and down; then the picked part's name, material and diameter (the material's own diameters one click away), placement, and its numbers: a wire's points (x, y, z and bend radius; if two bends share too short a straight the radius that was asked for is shown beside the one it got), and the loop or spiral at each end; a coil's turns, the size it is wound on, pitch, tails, lean and ends; a ring's and a bead's sizes. At the bottom **A te leírásod ehhez az alkatrészhez** is a text box for your own words; the program never writes in it.
  - **Szétbontás:** the picked part's wire straightened on a ruler, with the **hold** (wire left at each end to hold it while it is worked) shaded, the marks (bends, loops, spirals, coils and tails) numbered above the line with their places in mm below it, and the finished part with the same numbers on it; **Measure the mm from the wire's start or end** turns the numbering round. A table gives each mark's place and data (bend angle, roll from the previous bend, radius; loop size; turns), and your text is shown. Roll is positive by the right-hand rule, looking along the wire.
- **Picking numbers (Stone Wraps and Rings & Bangles):** sizes and counts are picked from a list of the usual values (ring sizes in half sizes, common stone and bead sizes, and so on), with **Other…** to type any value in range, and **−** / **+** buttons beside them that step the value (a quarter size for rings, half a millimetre for most sizes, one for counts).
- **Save Image** buttons on the Circular, Linear, Arc, Bookmarks, Wire Links, Stone Wraps, Rings & Bangles and Chain Links tabs. **Help > About**.
- **Bead colours, worked out automatically:** when the Beads folder loads, each photo is analysed in the background (a spinner shows while it runs). It ignores shiny highlights and shadow edges, so a red bead counts as red even with a white glint on it.
  - Every bead in the list gets a colour swatch.
  - A **Colour** filter shows just reds, blues, neutrals and so on.
  - Automatic designs (and the Slide Show) can follow a **colour scheme**: any colours, one colour, matching shades, contrasting colours, one colour with neutrals, or light to dark.
- **Inventory tab:** every bead, clasp, crimp and pendant, with a Find box and an "only parts in this design" filter. Enter how many you **have** and the **price each**. It's saved automatically to `Inventory.csv` next to the settings file, and opens in any spreadsheet.
  - The material list then shows the **cost of the design** and what you still **need to buy**, and the PDF design sheet includes both.
  - **Export Shopping List** saves what to buy as a CSV file.
  - The currency symbol can be changed.
- **Circular Design and Material List tabs** (with Copy to Clipboard). The Circular Design tab can show the Wire Links chain instead (**Show: Wire Links chain**).
- **Linear Design tab** with **Magnify** (−/+, a % box, Fit, and Actual Size for the full 300 dpi pictures), scroll bars, and Ctrl+mouse-wheel zoom. You can also drag the picture to move along the strand.
- **Undo, Redo and History:**
  - **Ctrl+Z / Ctrl+Y** undo and redo *any* change to the design: beads, patterns, swaps, Add/Sub, length, pattern mode, clasp, crimps, pendant, manual edits and automatic patterns, up to 100 steps.
  - Dragging a value such as the length counts as one step.
  - **Edit > History (Ctrl+H)** lists every step by name (e.g. "Pattern 2: Red8mmRD into slot 3"). Click any step to jump back to just after it. Undone steps stay listed in grey and can be clicked to redo.
- **Keyboard shortcuts:** Ctrl+Z/Y (undo/redo), Ctrl+H (history), Ctrl+A/D (select/deselect all), Ctrl+←/→ (shift selected beads), Ctrl+N/O/S/B (new/open/save/bookmark).

## Settings file (BunchABeads.ini)
A plain-text INI file that you can edit while the program is closed. It's saved automatically when you change folders or options, every 30 seconds, and when you quit.
- **Where:** `%APPDATA%\BunchABeads\BunchABeads.ini`. If you put a `BunchABeads.ini` next to `BunchABeads.exe`, that one is used instead (portable mode). The Folders tab shows which file is in use.
- **First run:** if a 2013 `BaBPro.ini` is found next to the program or in `C:\Bunch-a-BeadsPatternDesignPro\`, its folders, name and clasp are imported. The old registration number is ignored.
- **If Clasps or Crimps aren't set,** the program looks for `Clasps` and `Crimps` folders next to the Beads folder.

```ini
[Folders]
beads = C:\Bunch-a-BeadsPatternDesignPro\Beads
current_beads = Natural
clasps = C:\Bunch-a-BeadsPatternDesignPro\Clasps
crimps = C:\Bunch-a-BeadsPatternDesignPro\Crimps

[Design]
clasp = CopperToggle
use_clasp = true
crimp = GoldCrimp2mm
crimps_per_end = 2
length_inches = 18
background = White
```

## Design files
New design files are plain text with a `.txt` extension, like 2013, so old and new bookmarks share one folder. Beads are stored **by name**, so a design still opens after you add beads or rearrange folders. If a bead can't be found, the status bar names it.
```ini
; Bunch-a-Beads design file
[Design]
version = 2
; linear, mirrored, two patterns or manual
mode = mirrored
length_inches = 18
left_adjust = 0
right_adjust = 0
bottom_adjust = 0
clasp = CopperToggle15mm
use_clasp = true
crimp = Crimp1x2
crimps_per_end = 2
background = White

[Patterns]
pattern1 = RedJasper_6mmRD | SmokeyQuartz4mmRD | Angelite6mmRD
pattern2 =

[Manual]
; only for manual designs: P1-P5 = pattern (m = mirrored), B:name = one bead
item = P1
item = P2m
item = B:Angelite6mmRD
```

## Web version
The same program runs in a web browser (as WebAssembly), with no install.

**What's different in the browser:**
- **Beads:** it comes with the sample photos in `beads-app/web-samples` (beads in Natural, xChokers and xColoredBeads, plus clasps, crimps and pendants) and the whole Bead Maker sample library (Gemstones, Glass, Pearls, Metal, Wood). The page opens at once; the photos download in the background and appear a few seconds later, and generated beads are drawn the first time they're shown. To change the samples, change the files in `web-samples` and build again.
- **Your work stays in the browser:** settings, Quick Bookmarks, beads saved from the Bead Maker, stone pictures and the inventory are kept in the browser's own storage, so they're still there next visit (same browser, same computer). Clearing the browser's site data removes them.
- **Save As, Save Image, Print (PDF) and Export Shopping List** download the file. **Open** and the Bead Maker's **Browse…** upload a file from your computer.
- **Folders** are built in and can't be changed.
- **Tablets and phones:** everything is drawn smaller to fit the screen (down to 60%), and on phones the page also scrolls. **Options > Screen Size** picks a fixed size instead (60% to 150%); this works in the desktop program too.

**Try it on your own computer first:**
```powershell
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
cd beads-app          # from the project folder (the one with Cargo.toml)
trunk serve --open
```
The first build takes a few minutes. Trunk opens the page at `http://127.0.0.1:8080` and rebuilds it whenever you change the code. Run Trunk from the `beads-app` folder, because that's where `index.html` is. `trunk build --release` puts the finished site in `beads-app\dist`.

**Put it on your own web site:**
1. Every GitHub Release (version tag) has **BunchABeads-web.zip**, built by the *Web version* workflow. (Or build it yourself: in `beads-app`, run `trunk build --release --public-url ./`; the files are in `beads-app\dist`.)
2. Unzip it into a new folder on the site, for example `bab-app`, keeping everything (including the `web-samples` folder and the `.htaccess` file).
3. Link to it from any page: `<a href="bab-app/">Try Bunch-a-Beads in your browser</a>`

If the page stays on "Loading…", the server is probably not sending `.wasm` files as `application/wasm`. The included `.htaccess` fixes that on Apache servers; on others, ask the host to add that file type.

**Publish it on GitHub Pages:**
1. On github.com open your repository's **Settings > Pages** and set **Source** to **GitHub Actions** (one time).
2. Push a version tag (as in *Publishing on GitHub*), or open **Actions > Web version > Run workflow**. (Until Pages is turned on, the publishing step shows as failed but the rest, including the zip on the Release, still works.)
3. A few minutes later the page is at `https://<your-name>.github.io/<repository>/`.

## Next steps (roughly in order)
1. Move to the newest eframe.
2. **Android version.**

## Bead image rules (unchanged from 2013)
Beads are PNGs with transparency at **300 dpi**, so 1 mm = 11.81 px. A 4 mm bead is 47 px and a 6 mm bead is 71 px. The formula gives 94.5 px for 8 mm; the 2013 photos use 95. The program measures every PNG, so the exact number never matters. Non-symmetrical beads (teardrops) can have a `.txt` file with the same name, holding BeadGuide offsets.

## Publishing on GitHub
Everything needed is already in the project:
- **`LICENSE`:** the MIT license (free to use, copy and change, with your copyright notice kept). To use another license, such as GPL, replace this file and change `license` in `Cargo.toml`.
- **`.github/workflows/build.yml`:** every time you push, GitHub builds and tests the program on Windows, Linux and macOS, and checks that the web version still compiles. When you push a version tag, it also makes a **Release** with a download for each system.
- **`.github/workflows/web.yml`:** builds the web version: on a version tag it attaches `BunchABeads-web.zip` to the Release, and it publishes the site on GitHub Pages when Pages is turned on. It can also be started by hand (**Actions > Web version > Run workflow**).
- **The program icon** is the original 2013 "BaB" icon (`beads-app/assets/icon.png` and `icon.ico`), built into the program.

**The first time:**
1. Install Git for Windows (git-scm.com) if `git --version` doesn't work, then tell Git who you are:
   ```powershell
   git config --global user.name "David Bunch"
   git config --global user.email "you@example.com"
   ```
2. On github.com, create a new **empty** repository (for example `BunchABeads`). Don't let it add a README, license or .gitignore.
3. In the project folder (the one with `Cargo.toml`):
   ```powershell
   git init
   git add .
   git commit -m "Bunch-a-Beads 0.17.0"
   git branch -M main
   git remote add origin https://github.com/<your-name>/BunchABeads.git
   git push -u origin main
   ```
   The first push asks you to sign in to GitHub in the browser.
4. Watch the **Actions** tab: the first build takes about 10-15 minutes. Green ticks mean Windows, Linux and macOS all built and passed the tests.

**Publishing a version with downloads:**
1. Check `version` in `Cargo.toml` (e.g. `0.17.0`), and commit and push any changes.
2. Tag it with the same number and push the tag:
   ```powershell
   git tag v0.17.0
   git push origin v0.17.0
   ```
3. About 15 minutes later the **Releases** page has `BunchABeads-windows.zip`, `BunchABeads-linux.tar.gz` and `BunchABeads-macos.tar.gz`, and `BunchABeads-web.zip` (the web version, to put on a web site). Each holds the program, the README, the license and a `BAB_library` folder with the sample beads, clasps, crimps, pendants and designs. On first run, choose `BAB_library` as the Main Folder (Bead & Clasp Folders tab).
4. Optionally edit the release on GitHub to add a description or screenshots.

**Notes for users of each system:**
- **Windows:** the program isn't signed, so Windows SmartScreen may say "Windows protected your PC". Click **More info > Run anyway**.
- **macOS:** the download is for Apple Silicon Macs (M1 and newer). The program isn't signed by Apple, so the first time, right-click it and choose **Open**, or allow it under **System Settings > Privacy & Security**.
- **Linux:** built on Ubuntu; it runs on recent Ubuntu, Mint, Debian and similar. Make it runnable with `chmod +x BunchABeads` if needed.

## Trademarks

Argentium® is a registered trademark of Argentium International Limited, used here only to name the wire alloy. Other names of materials and products belong to their owners. Bunch-a-Beads is not connected with or endorsed by any of them.

## Support This Project ☕

This project is released as open source and free to use.

If you find it useful and would like to support continued development,
documentation, and future improvements, you can:

☕ **Buy me a coffee:** <https://buymeacoffee.com/geodave> (this is the original author's page, for the original program)

Support is entirely optional, but always appreciated.

## License
MIT, see `LICENSE`. Copyright (c) 2013-2026 David Bunch. The additions in this fork (the Chain Links tab) are released under the same MIT licence.
