//! The desktop window: tabs, the Main tab (laid out like the 2013 program),
//! the Options and Folders tabs, and drawing.

use std::f64::consts::{PI, TAU};
use std::path::{Path, PathBuf};

use crate::platform::{self, AppFiles, Filter, Jobs, Pick};
use beads_core::arc::{layout_arc, layout_hanging, open_length_px};
use beads_core::beadmaker::{self, BeadSpec, Material, Shape, PRESETS};
use beads_core::catalog::{self, disk::scan_clasps};
use beads_core::colour::{self as colours, BeadColour, ColourFamily, ColourScheme};
use beads_core::design::{
    build_strand, layout_circular, layout_linear, length_inches, material_list, wire_length_inches, LENGTH_PRESETS,
    WIRE_EXTRA_INCHES,
};
use beads_core::design_file::{self, SavedDesign};
use beads_core::linkanim::LinksAnimation;
use beads_core::inventory::{self, CostLine, Inventory, Stock};
use beads_core::manual::{ManualDesign, ManualItem};
use beads_core::pattern::{arrange_random, arrange_symmetric, auto_random, auto_symmetric, move_item};
use beads_core::render::{self, Fit, Rgba};
use beads_core::ring::{RingAnimation, RingStyle, WireRing};
use beads_core::stone::{
    render3d, seg_edge, Item3d, Scene3d, StoneAnimation, StoneShape, StoneWrap, View3d, WrapStyle,
};
use beads_core::wire::{
    self, gauge_mm, link_letter, Connector, LoopStyle, Metal, Temper, WireDesign, WireDrawing, WireLink, WireMode,
    WireStroke, WireView, GAUGE_CHOICES, MAX_BEADS_PER_LINK, MAX_LINKS,
};
use beads_core::wire::{ClaspKind, EarWireKind, EyeKind, HeadPinKind, HoopStyle, DANGLE, MAX_DANGLES};
use beads_core::wire_anim::{Anim, AnimFrame, GifOptions, LoopAnimation, PathAnimation};
use beads_core::wire_parts::PartKind;
use beads_core::{
    Background, BeadCatalog, ClaspInfo, Design, DesignMode, Parts, Pattern, Placed, Rng, Settings, MAX_PATTERNS,
    PATTERN_SIZE,
};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};

use crate::images::Images;
use crate::settings_file;
use crate::text::TextPainter;

// Button colours from the 2013 program, grouped by what they do.
const PATTERN_BLUE: Color32 = Color32::from_rgb(173, 216, 230);
/// The pendant picture that follows the Stone Wraps tab ("Hang on my necklace").
const STONE_PENDANT: &str = "StoneWrapsTabPendant";
const DISPLAY_GREEN: Color32 = Color32::from_rgb(170, 230, 170);
const AUTO_GOLD: Color32 = Color32::from_rgb(240, 210, 90);
const FILE_TAN: Color32 = Color32::from_rgb(222, 196, 160);
const SELECTED_GOLD: Color32 = Color32::from_rgb(255, 230, 120);

const SLOT_PX: f32 = 64.0;
/// Colours that tell patterns 1-5 apart on the Edit Patterns tab.
const PATTERN_COLOURS: [Color32; MAX_PATTERNS] = [
    Color32::from_rgb(60, 100, 200),
    Color32::from_rgb(50, 150, 60),
    Color32::from_rgb(220, 120, 20),
    Color32::from_rgb(140, 70, 180),
    Color32::from_rgb(20, 150, 150),
];
/// Edit Patterns item blocks: 300-dpi pixels -> screen pixels.
const BLOCK_SCALE: f32 = 0.3;
const BLOCK_H: f32 = 40.0;
const UNDO_LIMIT: usize = 100;
const SLIDE_SECONDS: f64 = 3.0;

/// Borrow the three part lists as one `Parts` without borrowing all of `self`.
macro_rules! parts {
    ($s:ident) => {
        Parts {
            beads: &$s.catalog,
            crimps: &$s.crimps,
            clasps: &$s.clasps,
            pendants: &$s.pendants,
        }
    };
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Main,
    EditPatterns,
    Circular,
    Linear,
    Arc,
    Materials,
    Inventory,
    Options,
    Folders,
    Pendants,
    Bookmarks,
    BeadMaker,
    Wire,
    WireParts,
    Stone,
    Rings,
    Links,
    WireLab,
}

const TABS: [(Tab, &str); 18] = [
    (Tab::Main, "Main"),
    (Tab::EditPatterns, "Edit Patterns"),
    (Tab::Circular, "Circular Design"),
    (Tab::Linear, "Linear Design"),
    (Tab::Arc, "Arc Design"),
    (Tab::Materials, "Material List"),
    (Tab::Inventory, "Inventory"),
    (Tab::Options, "Options"),
    (Tab::Folders, "Bead & Clasp Folders"),
    (Tab::Pendants, "Pendants"),
    (Tab::Bookmarks, "Bookmarks"),
    (Tab::BeadMaker, "Bead Maker"),
    (Tab::Wire, "Wire Links"),
    (Tab::WireParts, "Wire Parts"),
    (Tab::Stone, "Stone Wraps"),
    (Tab::Rings, "Rings & Bangles"),
    (Tab::Links, "Chain Links"),
    (Tab::WireLab, "Wire Lab"),
];

mod lab_assembly;
mod lab_editor;
mod lab_panel;
mod lab_tab;
mod links_tab;

/// How the Rings & Bangles picture is first turned: from above and to one side.
const RING_VIEW: View3d = View3d { yaw: 0.55, pitch: -0.5 };

/// What the Show Me How window shows: making a loop, or a Wire Parts component.
#[derive(Clone, Copy, Debug, PartialEq)]
enum AnimSource {
    Loop(LoopStyle),
    Part(PartKind),
    /// The Stone Wraps tab's frame wrap.
    Stone,
    /// The Rings & Bangles tab's ring.
    Ring,
    /// The Chain Links tab's chain, strap or layers.
    Links,
}

/// The Wire Parts tab's list: every component (in its groups), then the two loops.
fn parts_list() -> Vec<AnimSource> {
    let mut v: Vec<AnimSource> = PartKind::ALL.into_iter().map(AnimSource::Part).collect();
    v.push(AnimSource::Loop(LoopStyle::Wrapped));
    v.push(AnimSource::Loop(LoopStyle::Simple));
    v
}

/// The heading an entry of the Wire Parts list is under.
fn source_group(src: AnimSource) -> &'static str {
    match src {
        AnimSource::Part(k) => k.group(),
        AnimSource::Loop(_) => "Loops (every link)",
        AnimSource::Stone => "Stone Wraps",
        AnimSource::Ring => "Rings & Bangles",
        AnimSource::Links => "Chain Links",
    }
}

/// The folders listed on the "Bead & Clasp Folders" tab.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FolderKind {
    Main,
    Beads,
    Clasps,
    Crimps,
    Pendants,
    Bookmarks,
    Images,
    AutomaticDesigns,
    Textures,
}

/// The screen size the program is laid out for (in points at 100%).
const LAYOUT_SIZE: Vec2 = Vec2::new(1280.0, 820.0);
/// "Fit to screen" never makes things smaller than this (text stays readable).
const MIN_AUTO_SCALE: f32 = 0.6;
/// Screens smaller than this (after scaling) scroll instead.
const SCROLL_BELOW: Vec2 = Vec2::new(1100.0, 700.0);
/// The page size to scroll around on a very small screen.
const SMALL_SCREEN_PAGE: Vec2 = Vec2::new(860.0, 640.0);
/// Narrower than this, the Main tab hides its material list panel.
const NARROW_SCREEN: f32 = 1000.0;

/// Picture files the Bead Maker can use as a stone texture.
const PICTURE_TYPES: &[&str] = &["png", "jpg", "jpeg", "bmp", "webp"];

const FOLDERS: [(FolderKind, &str); 9] = [
    (FolderKind::Main, "Main Folder"),
    (FolderKind::Beads, "Beads"),
    (FolderKind::Clasps, "Clasps"),
    (FolderKind::Crimps, "Crimps"),
    (FolderKind::Pendants, "Pendants"),
    (FolderKind::Bookmarks, "Bookmarks"),
    (FolderKind::Images, "Images"),
    (FolderKind::AutomaticDesigns, "Automatic Designs"),
    (FolderKind::Textures, "Textures"),
];

/// Sub-folder names looked for inside the Main Folder (compared ignoring case).
fn main_subfolder_names(kind: FolderKind) -> &'static [&'static str] {
    match kind {
        FolderKind::Main => &[],
        FolderKind::Beads => &["Beads"],
        FolderKind::Clasps => &["Clasps"],
        FolderKind::Crimps => &["Crimps"],
        FolderKind::Pendants => &["Pendants"],
        FolderKind::Bookmarks => &["Bookmarks"],
        FolderKind::Images => &["Images"],
        FolderKind::AutomaticDesigns => &["AutomaticDesigns", "Automatic Designs"],
        FolderKind::Textures => &["Textures"],
    }
}

/// Which Add/Sub row was clicked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Bottom,
}

/// What clicking the design does on the Edit Patterns tab (the 2013 Insert/Replace/... buttons).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EditTool {
    None,
    InsertPattern(usize),
    InsertBead,
    ReplacePattern(usize),
    ReplaceBead,
    Delete,
    Split,
}

/// One step in the undo history: what the change was, and the whole design
/// as it was just before it.
struct UndoEntry {
    label: String,
    design: Design,
    /// The Wire Links design at the same moment (so Undo covers both tabs).
    wire: WireDesign,
}

/// What to do after the "save changes?" question is answered.
#[derive(Clone, PartialEq)]
enum AfterConfirm {
    Quit,
    New,
    Open(PathBuf),
}

/// Things the user asked for this frame; applied after the UI is drawn.
enum Action {
    ChooseFolder(FolderKind),
    SelectIntoSlot(usize),
    RemoveSlot(usize),
    SlotClicked(usize),
    /// Ctrl+click (or Select mode): select or deselect a pattern bead for shifting.
    SlotToggleSelect(usize),
    /// A pattern bead dragged from one place to another.
    MoveSlot(usize, usize),
    ShiftLeft,
    ShiftRight,
    SelectAll,
    DeselectAll,
    Reorder,
    Swap(usize, usize),
    Duplicate(usize, usize),
    ClearPattern(usize),
    ClearAll,
    PrintPdf,
    ToggleAbout,
    SetLength(f64),
    Undo,
    Redo,
    /// Step back (or forward) this many steps, from the History window.
    UndoSteps(usize),
    RedoSteps(usize),
    ToggleHistory,
    Draw,
    /// A setting that changes the drawing (mode, length): redraw if Auto Refresh is on.
    SettingsChanged,
    /// Clasp, crimp or background changed: save and redraw.
    OptionsChanged,
    AutoPattern,
    SaveImage,
    Adjust(Side, i32),
    EditPattern(usize),
    /// Edit pattern N on the Main tab (from the Edit Patterns tab).
    GoEditPattern(usize),
    BackToEditTab,
    UseManual,
    ClearManual,
    ManCopyMain,
    ManAuto5,
    ManSplitAll,
    ManAddPattern(usize),
    ManRemovePattern(usize),
    ManAddBead,
    ManTool(EditTool),
    ManClickGap(usize),
    ManClickItem(usize),
    ManDelete(usize),
    ManSplit(usize),
    ManFlip(usize),
    ManMove(usize, bool),
    New,
    Open,
    Save,
    SaveAs,
    QuickBookmark,
    OpenFile(PathBuf),
    PreviewBookmark(usize),
    RefreshBookmarks,
    /// Bead Maker: save the bead being made into the Beads folder.
    MakerSave,
    /// Bead Maker: make the whole sample library (in the background).
    MakerLibrary,
    /// Bead Maker: choose the picture for the Photo texture material.
    MakerChoosePhoto,
    /// Bead Maker: use this picture from the Textures folder.
    MakerUsePhoto(PathBuf),
    /// Wire Links: add the bead chosen in the list to the selected link (double-click).
    WireAddSelected,
    Quit,
}

pub struct BeadApp {
    settings: Settings,
    settings_path: PathBuf,

    catalog: BeadCatalog,
    crimps: BeadCatalog,
    /// Pendants: from the Pendants folder, or beads with "Pendant" in their name.
    pendants: BeadCatalog,
    pendant_filter: String,
    clasps: Vec<ClaspInfo>,
    bead_subfolders: Vec<String>,
    images: Images,
    list_selection: Option<usize>,
    filter: String,

    design: Design,
    current_pat: usize,
    selected: [bool; PATTERN_SIZE],
    select_mode: bool,
    undo: Vec<UndoEntry>,
    redo: Vec<UndoEntry>,
    /// Name of the change about to be recorded (set from the action being applied).
    undo_label: String,
    /// Label of the last step if it can absorb more of the same change (e.g.
    /// dragging the length), so one drag is one undo step.
    merge_label: Option<String>,
    /// The design at the start of this frame, for changes made directly by controls.
    frame_start: Design,
    show_history: bool,
    show_about: bool,
    /// Bead colours worked out from the photos (filled in by a background thread).
    colours: Vec<Option<BeadColour>>,
    colour_rx: Option<Jobs<(u64, usize, Option<BeadColour>)>>,
    colour_generation: u64,
    colours_done: usize,
    /// Bead Maker: the bead being made, its name, the last preset picked, and
    /// the preview picture (redrawn whenever the settings change).
    maker: BeadSpec,
    maker_name: String,
    maker_preset: Option<usize>,
    maker_texture: Option<egui::TextureHandle>,
    maker_drawn: Option<BeadSpec>,
    /// Photo texture: the stone picture wrapped round the bead, and which one the preview used.
    maker_photo_path: Option<PathBuf>,
    maker_photo: Option<Rgba>,
    maker_drawn_photo: Option<PathBuf>,
    /// Pictures in the Textures folder (None = look again).
    maker_texture_list: Option<Vec<PathBuf>>,
    /// The screen scale (zoom) last set, so it is only changed when needed.
    applied_zoom: f32,
    /// Sample library being written in the background: Ok(true) = written,
    /// Ok(false) = already there, Err = could not write.
    maker_rx: Option<Jobs<Result<bool, String>>>,
    maker_total: usize,
    maker_done: usize,
    maker_written: usize,
    maker_errors: Vec<String>,
    colour_filter: Option<ColourFamily>,
    /// What you have and what it costs.
    inventory: Inventory,
    inventory_path: PathBuf,
    inventory_filter: String,
    inventory_only_design: bool,
    /// The material list with stock and prices.
    cost_lines: Vec<CostLine>,
    /// The material list as lines, for the picture and the PDF design sheet.
    material_lines: Vec<String>,
    /// Font for drawing text into saved pictures (loaded the first time it's needed).
    text_painter: Option<TextPainter>,
    /// Arc tab: which hand is being dragged (0 = left, 1 = right).
    arc_drag: Option<usize>,
    /// Arc tab, Hanging view: magnification (1 = the size the 2013 arc view
    /// would show), the view centre (fractions of the necklace length, None =
    /// automatic), and whether the background is being dragged to move the view.
    hang_zoom: f64,
    hang_center: Option<(f64, f64)>,
    arc_pan: bool,
    /// Edit Patterns tab: add/insert patterns mirrored, the active tool, and
    /// which kind of Main design "Copy Main Design" starts from.
    edit_mirrored: bool,
    edit_tool: EditTool,
    copy_from_mode: DesignMode,
    /// The Main tab was opened from Edit Patterns: show a "Back" button.
    came_from_edit_tab: bool,

    tab: Tab,
    slide_show: bool,
    next_slide_at: f64,
    rng: Rng,

    circular: Vec<Placed>,
    /// Linear Design magnify, in percent (100 = whole strand fits the window width).
    linear_zoom: f64,
    linear: Vec<Placed>,
    materials: String,
    status: String,

    /// File the current design was opened from / saved to (None = not saved yet).
    current_file: Option<PathBuf>,
    /// Name shown in the title for an imported 2013 file (saving makes a new file).
    imported_name: Option<String>,
    /// The design has changes that aren't saved.
    dirty: bool,
    confirm: Option<AfterConfirm>,
    allow_close: bool,
    title: String,

    bookmarks: Vec<PathBuf>,
    bookmark_filter: String,
    bookmark_selected: Option<usize>,
    bookmark_preview: Vec<Placed>,
    bookmark_info: String,
    bookmarks_loaded_from: String,

    /// Wire Links tab: the design, the file it's kept in between runs
    /// (`WireDesign.txt` next to the settings), and whether that file needs writing.
    wire: WireDesign,
    wire_path: PathBuf,
    wire_unsaved: bool,
    /// Chain Links tab: the file it is kept in between runs, and what was last written to it.
    links_path: PathBuf,
    links_saved: String,
    /// Which link "+ Bead" buttons and the highlight refer to.
    wire_selected: usize,
    /// Chain view: hanging from its ends (else straight), and how far apart
    /// the ends are, as a fraction of the length.
    wire_hanging: bool,
    wire_spread: f64,
    /// "Show Me How" animation window: open, which loop, where in it (seconds),
    /// playing, speed, and the animation built for the current wire settings.
    anim_open: bool,
    anim_source: AnimSource,
    anim_t: f64,
    anim_playing: bool,
    anim_speed: f64,
    anim_cache: Option<(String, Anim, (f64, f64, f64, f64))>,
    /// Stone Wraps: the stone picture, and the stone settings it was drawn for.
    stone_tex: Option<(StoneWrap, egui::TextureHandle)>,
    /// The Stone Wraps piece (and metal) last drawn as the necklace's pendant.
    stone_pendant_drawn: Option<(StoneWrap, Metal)>,
    /// "Turn it in 3D": open, how it's turned, spinning, and the model (for these settings).
    turn_open: bool,
    turn_view: View3d,
    /// Zoom and pan of the 3D pictures: Rings & Bangles, Turn it in 3D, Show Me How.
    ring_zoom: Zoom3d,
    turn_zoom: Zoom3d,
    anim_zoom: Zoom3d,
    turn_spin: bool,
    turn_cache: Option<(String, Scene3d)>,
    /// Rings & Bangles: how the ring is turned, its model (for these
    /// settings), and its stone's picture.
    ring_view: View3d,
    /// The Turn it in 3D window shows the ring (else the stone wrap).
    turn_ring: bool,
    ring_cache: Option<(String, Scene3d)>,
    /// Chain Links tab: the chain, how it is turned and zoomed, and its model (for these settings).
    links: beads_core::linkchain::LinkChain,
    links_view: View3d,
    links_zoom: Zoom3d,
    strap: beads_core::strap::Strap,
    links_mode: links_tab::LinksMode,
    /// Wire Lab tab (preview): the library, the design shown, the part picked, which wire end the mm
    /// are measured from, and how the finished part is turned and zoomed.
    lab_lib: beads_core::lab::library::Library,
    lab_design: beads_core::lab::design::Design,
    lab_sel: usize,
    lab_end: beads_core::lab::card::WireEnd,
    lab_view: View3d,
    lab_zoom: Zoom3d,
    /// What can be undone in the design, how many changes it has had (to know when to redraw), the
    /// file it is kept in between runs (`LabDesign.txt` next to the settings), and what was last written.
    lab_history: beads_core::lab::history::History,
    /// Wire Lab editor: how each flat view (top, front, side) is zoomed and moved, the picked point of
    /// the picked part, what a click does, and which way of looking the tab is in.
    lab_views: [lab_editor::LabViewState; 3],
    lab_node: Option<usize>,
    lab_drag: Option<lab_editor::DragSession>,
    lab_gesture: lab_panel::Gesture,
    /// The card last made for the Szétbontás mode, and what it was made for.
    lab_card: Option<(lab_tab::CardKey, beads_core::lab::card::Card)>,
    lab_tool: lab_editor::LabTool,
    lab_mode: lab_editor::LabMode,
    lab_rev: u64,
    lab_step: usize,
    lab_exploded: bool,
    lab_checks: Option<(u64, Vec<String>)>,
    lab_path: PathBuf,
    lab_saved: String,
    layered: beads_core::layers::Layered,
    links_worn: bool,
    links_cache: Option<(String, Scene3d)>,
    ring_tex: Option<(StoneWrap, egui::TextureHandle)>,
    /// Wire Parts tab: the entry chosen in its list (index into `parts_list()`).
    parts_selected: usize,
}

impl BeadApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let seed = random_seed();
        let settings_path = settings_file::settings_path();
        let (mut settings, status) = settings_file::load(&settings_path);

        // The first test version remembered the bead folder inside eframe's own storage.
        if settings.bead_folder.is_empty() {
            if let Some(old) = cc.storage.and_then(|s| s.get_string("bead_folder")) {
                settings.bead_folder = old;
            }
        }
        // Still nothing: a "Beads" folder next to the program.
        if settings.bead_folder.is_empty() {
            if let Some(b) = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("Beads")))
            {
                if platform::is_dir(&b) {
                    settings.bead_folder = b.to_string_lossy().into_owned();
                }
            }
        }

        let design = Design {
            target_length_inches: settings.length_inches,
            use_clasp: settings.use_clasp,
            crimps_per_end: settings.crimps_per_end,
            ..Design::default()
        };

        let mut app = BeadApp {
            settings,
            settings_path,
            catalog: BeadCatalog::new(),
            crimps: BeadCatalog::new(),
            pendants: BeadCatalog::new(),
            pendant_filter: String::new(),
            clasps: Vec::new(),
            bead_subfolders: Vec::new(),
            images: Images::default(),
            list_selection: None,
            filter: String::new(),
            design,
            current_pat: 0,
            selected: [false; PATTERN_SIZE],
            select_mode: false,
            undo: Vec::new(),
            redo: Vec::new(),
            undo_label: String::new(),
            merge_label: None,
            frame_start: Design::default(),
            show_history: false,
            show_about: false,
            colours: Vec::new(),
            colour_rx: None,
            colour_generation: 0,
            colours_done: 0,
            maker: BeadSpec::default(),
            maker_name: "RedJasper".into(),
            maker_preset: PRESETS.iter().position(|p| p.name == "RedJasper"),
            maker_texture: None,
            maker_drawn: None,
            maker_photo_path: None,
            maker_photo: None,
            maker_drawn_photo: None,
            maker_texture_list: None,
            applied_zoom: 0.0,
            maker_rx: None,
            maker_total: 0,
            maker_done: 0,
            maker_written: 0,
            maker_errors: Vec::new(),
            colour_filter: None,
            inventory: Inventory::default(),
            inventory_path: PathBuf::new(),
            inventory_filter: String::new(),
            inventory_only_design: false,
            cost_lines: Vec::new(),
            material_lines: Vec::new(),
            text_painter: None,
            arc_drag: None,
            hang_zoom: 1.0,
            hang_center: None,
            arc_pan: false,
            edit_mirrored: false,
            edit_tool: EditTool::None,
            copy_from_mode: DesignMode::OnePatternLinear,
            came_from_edit_tab: false,
            tab: Tab::Main,
            slide_show: false,
            next_slide_at: 0.0,
            rng: Rng::new(seed),
            circular: Vec::new(),
            linear_zoom: 100.0,
            linear: Vec::new(),
            materials: String::new(),
            status,
            current_file: None,
            imported_name: None,
            dirty: false,
            confirm: None,
            allow_close: false,
            title: String::new(),
            bookmarks: Vec::new(),
            bookmark_filter: String::new(),
            bookmark_selected: None,
            bookmark_preview: Vec::new(),
            bookmark_info: String::new(),
            bookmarks_loaded_from: String::new(),
            wire: WireDesign::default(),
            wire_path: PathBuf::new(),
            wire_unsaved: false,
            wire_selected: 0,
            wire_hanging: false,
            wire_spread: 0.55,
            anim_open: false,
            anim_source: AnimSource::Loop(LoopStyle::Wrapped),
            anim_t: 0.0,
            anim_playing: false,
            anim_speed: 1.0,
            anim_cache: None,
            stone_tex: None,
            stone_pendant_drawn: None,
            turn_open: false,
            turn_view: View3d { yaw: 0.5, pitch: 0.2 },
            ring_zoom: Zoom3d::FIT,
            turn_zoom: Zoom3d::FIT,
            anim_zoom: Zoom3d::FIT,
            turn_spin: false,
            turn_cache: None,
            ring_view: RING_VIEW,
            turn_ring: false,
            ring_cache: None,
            links: Default::default(),
            links_view: links_tab::LINKS_VIEW,
            links_zoom: Zoom3d::FIT,
            strap: Default::default(),
            links_mode: Default::default(),
            lab_lib: beads_core::lab::library::Library::default_set(),
            lab_design: beads_core::lab::samples::barbed_link_steel(),
            lab_sel: 0,
            lab_end: beads_core::lab::card::WireEnd::Start,
            lab_view: View3d { yaw: 0.5, pitch: -0.6 },
            lab_zoom: Zoom3d::FIT,
            lab_history: Default::default(),
            lab_views: [lab_editor::LabViewState::default(); 3],
            lab_node: None,
            lab_drag: None,
            lab_gesture: Default::default(),
            lab_card: None,
            lab_tool: Default::default(),
            lab_mode: Default::default(),
            lab_rev: 0,
            lab_step: 0,
            lab_exploded: false,
            lab_checks: None,
            lab_path: PathBuf::new(),
            lab_saved: String::new(),
            layered: Default::default(),
            links_worn: false,
            links_cache: None,
            links_path: PathBuf::new(),
            links_saved: String::new(),
            ring_tex: None,
            parts_selected: 0,
        };
        app.guess_missing_folders();
        app.load_beads();
        app.load_clasps();
        app.load_crimps();
        app.load_pendants();
        app.inventory_path = app.settings_path.with_file_name("Inventory.csv");
        app.inventory = platform::read_to_string(&app.inventory_path)
            .map(|t| Inventory::from_csv(&t))
            .unwrap_or_default();
        app.wire_path = app.settings_path.with_file_name("WireDesign.txt");
        if let Ok(text) = platform::read_to_string(&app.wire_path) {
            let (w, missing) = WireDesign::from_text(&text, &app.catalog);
            app.wire = w;
            if !missing.is_empty() {
                app.status = format!(
                    "Wire Links design: {} bead(s) not found ({})",
                    missing.len(),
                    missing.join(", ")
                );
            }
        }
        app.lab_path = app.settings_path.with_file_name("LabDesign.txt");
        if let Ok(text) = platform::read_to_string(&app.lab_path) {
            lab_tab::apply_lab_text(&mut app.lab_design, &mut app.lab_history, &text, &app.lab_lib);
        }
        app.lab_saved = app.lab_design.write();
        app.links_path = app.settings_path.with_file_name("LinkDesign.txt");
        if let Ok(text) = platform::read_to_string(&app.links_path) {
            app.apply_links_text(&text);
            app.links_saved = app.links_text();
        }
        app.save_settings();
        app.draw_design();
        if platform::IS_WEB {
            platform::start_sample_downloads(&cc.egui_ctx);
            app.status = "Welcome! Loading the sample bead photos…".into();
        }
        app
    }

    // ----- settings & folders ------------------------------------------------------

    /// If clasp/crimp folders aren't set, look for "Clasps" / "Crimps" next to the Beads folder.
    fn guess_missing_folders(&mut self) {
        let Some(root) = Path::new(&self.settings.bead_folder).parent().map(Path::to_path_buf) else {
            return;
        };
        for (field, name) in [
            (&mut self.settings.clasp_folder, "Clasps"),
            (&mut self.settings.crimp_folder, "Crimps"),
        ] {
            if field.is_empty() && platform::is_dir(&root.join(name)) {
                *field = root.join(name).to_string_lossy().into_owned();
            }
        }
    }

    fn save_settings(&mut self) {
        let s = &mut self.settings;
        s.length_inches = self.design.target_length_inches;
        s.use_clasp = self.design.use_clasp;
        s.crimps_per_end = self.design.crimps_per_end;
        if let Some(c) = self.design.clasp.and_then(|i| self.clasps.get(i)) {
            s.clasp = c.name.clone();
        }
        if let Some(c) = self.design.crimp.and_then(|i| self.crimps.get(i)) {
            s.crimp = c.name.clone();
        }
        if let Err(e) = settings_file::save(&self.settings_path, &self.settings) {
            self.status = format!("Could not save settings to {}: {e}", self.settings_path.display());
        }
    }

    fn folder_mut(&mut self, kind: FolderKind) -> &mut String {
        let s = &mut self.settings;
        match kind {
            FolderKind::Main => &mut s.main_folder,
            FolderKind::Beads => &mut s.bead_folder,
            FolderKind::Clasps => &mut s.clasp_folder,
            FolderKind::Crimps => &mut s.crimp_folder,
            FolderKind::Pendants => &mut s.pendant_folder,
            FolderKind::Bookmarks => &mut s.bookmarks_folder,
            FolderKind::Images => &mut s.images_folder,
            FolderKind::AutomaticDesigns => &mut s.automatic_designs_folder,
            FolderKind::Textures => &mut s.textures_folder,
        }
    }

    fn choose_folder(&mut self, kind: FolderKind) {
        let current = self.folder_mut(kind).clone();
        let Some(folder) = platform::pick_folder(&current) else {
            if platform::IS_WEB {
                self.status = "The web version's folders are built in.".into();
            }
            return;
        };
        *self.folder_mut(kind) = folder.to_string_lossy().into_owned();
        match kind {
            FolderKind::Main => {
                let found = self.use_main_folder(&folder);
                self.settings.current_bead_folder.clear();
                self.load_beads();
                self.load_clasps();
                self.load_crimps();
                self.load_pendants();
                self.status = format!("Main folder {}: found {}.", folder.display(), found.join(", "));
            }
            FolderKind::Beads => {
                self.settings.current_bead_folder.clear();
                self.guess_missing_folders();
                self.load_beads();
                self.load_clasps();
                self.load_crimps();
                self.load_pendants();
            }
            FolderKind::Clasps => self.load_clasps(),
            FolderKind::Crimps => self.load_crimps(),
            FolderKind::Pendants => self.load_pendants(),
            FolderKind::Textures => self.maker_texture_list = None,
            _ => {}
        }
        self.save_settings();
        self.draw_design();
    }

    /// Fills in every folder that exists inside `main` (Beads, Clasps, ...).
    /// Bookmarks and Images are created there if missing. Returns what was found.
    fn use_main_folder(&mut self, main: &Path) -> Vec<String> {
        let subdirs: Vec<PathBuf> = platform::list(main).into_iter().filter(|e| e.1).map(|e| e.0).collect();
        let mut found = Vec::new();
        for (kind, label) in FOLDERS {
            let names = main_subfolder_names(kind);
            if names.is_empty() {
                continue;
            }
            let hit = subdirs.iter().find(|d| {
                d.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| names.iter().any(|want| n.eq_ignore_ascii_case(want)))
            });
            let dir = match (hit, kind) {
                (Some(d), _) => Some(d.clone()),
                (None, FolderKind::Bookmarks | FolderKind::Images | FolderKind::Textures) => {
                    let d = main.join(names[0]);
                    platform::create_dir_all(&d).ok().map(|_| d)
                }
                _ => None,
            };
            if let Some(d) = dir {
                *self.folder_mut(kind) = d.to_string_lossy().into_owned();
                found.push(label.to_string());
            }
        }
        if found.is_empty() {
            found.push("no known sub-folders".into());
        }
        found
    }

    fn load_beads(&mut self) {
        // Bead numbers change when the folder is re-read: keep the wire design by name.
        let wire_text = (!self.catalog.is_empty()).then(|| self.wire.to_text(&self.catalog));
        self.load_beads_inner();
        if let Some(text) = wire_text {
            self.wire = WireDesign::from_text(&text, &self.catalog).0;
        }
    }

    fn load_beads_inner(&mut self) {
        self.catalog.clear();
        self.images.clear();
        self.design.patterns = [Pattern::default(); MAX_PATTERNS];
        self.design.manual.clear(); // bead numbers change when the folder is re-read
        self.design.left_adjust = 0;
        self.design.bottom_adjust = 0;
        self.undo.clear();
        self.redo.clear();
        self.list_selection = None;
        let folder = PathBuf::from(&self.settings.bead_folder);
        if self.settings.bead_folder.is_empty() || !platform::is_dir(&folder) {
            return;
        }
        let n = self.catalog.add_folder(&AppFiles, &folder);
        let mut subs: Vec<String> = self.catalog.all().iter().map(|b| b.folder.clone()).collect();
        subs.sort_by_key(|s| s.to_lowercase());
        subs.dedup();
        self.bead_subfolders = subs;
        if !self.bead_subfolders.contains(&self.settings.current_bead_folder) {
            self.settings.current_bead_folder.clear();
        }
        self.status = format!("{n} beads loaded from {}", folder.display());
        self.start_colour_analysis();
        self.draw_design();
    }

    /// Works out every bead's colour from its photo, in the background so the
    /// program stays responsive. Results arrive in `update()`.
    fn start_colour_analysis(&mut self) {
        self.colour_generation += 1;
        let generation = self.colour_generation;
        self.colours = vec![None; self.catalog.len()];
        self.colours_done = 0;
        let jobs: Vec<(usize, PathBuf)> = self
            .catalog
            .all()
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.image_path.clone().map(|p| (i, p)))
            .collect();
        let jobs = jobs
            .into_iter()
            .map(|(i, path)| -> platform::Job<(u64, usize, Option<BeadColour>)> {
                Box::new(move || {
                    let colour = platform::read(&path)
                        .ok()
                        .and_then(|bytes| image::load_from_memory(&bytes).ok())
                        .and_then(|img| {
                            let rgba = img.to_rgba8();
                            colours::analyse(rgba.as_raw(), rgba.width(), rgba.height())
                        });
                    (generation, i, colour)
                })
            })
            .collect();
        // Starting a new run drops the old one, which stops it.
        self.colour_rx = Some(Jobs::start(jobs));
    }

    /// Collects finished colour results (called every frame).
    fn receive_colours(&mut self, ctx: &egui::Context) {
        let Some(jobs) = &mut self.colour_rx else { return };
        let mut got = false;
        for (generation, i, colour) in jobs.poll() {
            if generation == self.colour_generation {
                if let Some(slot) = self.colours.get_mut(i) {
                    *slot = colour;
                }
                self.colours_done += 1;
                got = true;
            }
        }
        if self.colours_done >= self.colours.len() {
            self.colour_rx = None;
            if got {
                self.status = format!("Colours worked out for {} beads.", self.colours.len());
            }
        } else if platform::IS_WEB {
            ctx.request_repaint(); // the web does the work between frames, so keep going
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn save_inventory(&mut self) {
        if let Some(dir) = self.inventory_path.parent() {
            let _ = platform::create_dir_all(dir);
        }
        if let Err(e) = platform::write(&self.inventory_path, self.inventory.to_csv()) {
            self.status = format!("Could not save {}: {e}", self.inventory_path.display());
        }
    }

    fn load_clasps(&mut self) {
        self.clasps = if self.settings.clasp_folder.is_empty() {
            Vec::new()
        } else {
            scan_clasps(&AppFiles, Path::new(&self.settings.clasp_folder))
        };
        let want = self.settings.clasp.to_lowercase();
        self.design.clasp = self
            .clasps
            .iter()
            .position(|c| c.name.to_lowercase() == want)
            .or(if self.clasps.is_empty() { None } else { Some(0) });
    }

    fn load_crimps(&mut self) {
        self.crimps.clear();
        if !self.settings.crimp_folder.is_empty() {
            self.crimps
                .add_folder_flat(&AppFiles, Path::new(&self.settings.crimp_folder));
        }
        self.design.crimp = self
            .crimps
            .find_by_name(&self.settings.crimp)
            .or(if self.crimps.is_empty() { None } else { Some(0) });
    }

    /// Pendants come from the Pendants folder (and its sub-folders). If none is set,
    /// beads with "pendant" in their name are used, as in the 2013 bead folders.
    fn load_pendants(&mut self) {
        let previous = self
            .design
            .pendant
            .and_then(|i| self.pendants.get(i))
            .map(|p| p.name.clone());
        self.pendants.clear();
        let folder = Path::new(&self.settings.pendant_folder);
        if !self.settings.pendant_folder.is_empty() && platform::is_dir(folder) {
            self.pendants.add_folder(&AppFiles, folder);
        } else {
            for b in self.catalog.all() {
                if b.name.to_lowercase().contains("pendant") {
                    self.pendants.push(b.clone());
                }
            }
            self.pendants.sort_by_name();
        }
        self.design.pendant = previous.and_then(|n| self.pendants.find_by_name(&n));
        if self.design.pendant.is_none() {
            self.design.use_pendant = false;
        }
    }

    /// Changes where the chosen pendant hangs (pixels from the top of its picture).
    fn set_pendant_hang(&mut self, index: usize, hang_from_top: f64) {
        let Some(p) = self.pendants.get_mut(index) else { return };
        let drop = (p.height_px as f64 / 2.0 - hang_from_top).round() as i32;
        // 0 means "not set" in BeadGuide files, so nudge an exact centre by one pixel.
        p.adjust.y_offset_px = if drop == 0 { 1 } else { drop };
        // The 2013 program drew from the picture's left edge: a shift of minus half the
        // width keeps the pendant centred there too, if the file is used by it.
        if p.adjust.x_shift_px == 0 {
            p.adjust.x_shift_px = -((p.width_px as i32 + 1) / 2);
        }
        let (name, adjust) = (p.name.clone(), p.adjust);
        // Keep the same bead in the bead list in step (when pendants come from there).
        if let Some(b) = self.catalog.find_by_name(&name).and_then(|i| self.catalog.get_mut(i)) {
            b.adjust = adjust;
        }
    }

    /// Strung-through pendants: the room the pendant takes on the strand (0 = hangs from a bail).
    fn set_pendant_strand_width(&mut self, index: usize, width_px: i32) {
        let Some(p) = self.pendants.get_mut(index) else { return };
        p.adjust.string_width_px = width_px.max(0);
        let (name, adjust) = (p.name.clone(), p.adjust);
        if let Some(b) = self.catalog.find_by_name(&name).and_then(|i| self.catalog.get_mut(i)) {
            b.adjust = adjust;
        }
    }

    /// Writes the pendant's hang point to its BeadGuide .txt file (next to the picture).
    fn save_pendant_adjust(&mut self, index: usize) {
        let Some(p) = self.pendants.get(index) else { return };
        let Some(image) = p.image_path.clone() else { return };
        let txt = image.with_extension("txt");
        let existing = platform::read_to_string(&txt).unwrap_or_default();
        let file_name = image
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = p.adjust.to_text(&existing, &file_name, p.height_px);
        self.status = match platform::write(&txt, text) {
            Ok(()) => format!("Saved hang point to {}", txt.display()),
            Err(e) => format!("Could not save {}: {e}", txt.display()),
        };
    }

    /// Re-reads the pendant's .txt file, undoing unsaved hang-point changes.
    fn reload_pendant_adjust(&mut self, index: usize) {
        let Some(p) = self.pendants.get_mut(index) else { return };
        let Some(image) = p.image_path.clone() else { return };
        p.adjust = platform::read_to_string(&image.with_extension("txt"))
            .map(|t| beads_core::BeadAdjust::parse(&t))
            .unwrap_or_default();
        let (name, adjust) = (p.name.clone(), p.adjust);
        if let Some(b) = self.catalog.find_by_name(&name).and_then(|i| self.catalog.get_mut(i)) {
            b.adjust = adjust;
        }
    }

    // ----- editing -----------------------------------------------------------------

    /// Chooses the pattern to edit, which is also the one the 1-pattern modes draw.
    fn select_pattern(&mut self, p: usize) {
        self.current_pat = p.min(MAX_PATTERNS - 1);
        self.selected = [false; PATTERN_SIZE];
        if self.design.active_pattern != self.current_pat {
            self.design.active_pattern = self.current_pat;
            if matches!(
                self.design.mode,
                DesignMode::OnePatternLinear | DesignMode::OnePatternMirrored
            ) {
                self.draw_design();
            }
        }
    }

    fn pattern_mut(&mut self) -> &mut Pattern {
        &mut self.design.patterns[self.current_pat]
    }

    /// Records `before` as the state to return to when the change named in
    /// `undo_label` is undone. With `merge`, a repeat of the same change (like
    /// dragging the length) stays one step.
    fn push_entry(&mut self, before: Design, merge: bool) {
        let label = if self.undo_label.is_empty() {
            "Change".to_string()
        } else {
            self.undo_label.clone()
        };
        if merge && self.redo.is_empty() && self.merge_label.as_deref() == Some(label.as_str()) {
            return;
        }
        self.undo.push(UndoEntry {
            label: label.clone(),
            design: before,
            wire: self.wire.clone(),
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.merge_label = merge.then_some(label);
    }

    /// Records the current design before changing it.
    fn push_undo(&mut self) {
        let before = self.design.clone();
        self.push_entry(before, false);
    }

    /// Records the Wire Links design as it was before a change on its tab.
    /// `merge`: part of a drag, so the whole drag is one step.
    fn push_wire_undo(&mut self, before: WireDesign, label: String, merge: bool) {
        if merge && self.redo.is_empty() && self.merge_label.as_deref() == Some(label.as_str()) {
            return;
        }
        self.undo.push(UndoEntry {
            label: label.clone(),
            design: self.design.clone(),
            wire: before,
        });
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.merge_label = merge.then_some(label);
    }

    fn undo_once(&mut self) -> Option<String> {
        let entry = self.undo.pop()?;
        let now = std::mem::replace(&mut self.design, entry.design);
        let now_wire = std::mem::replace(&mut self.wire, entry.wire);
        self.redo.push(UndoEntry {
            label: entry.label.clone(),
            design: now,
            wire: now_wire,
        });
        Some(entry.label)
    }

    fn redo_once(&mut self) -> Option<String> {
        let entry = self.redo.pop()?;
        let now = std::mem::replace(&mut self.design, entry.design);
        let now_wire = std::mem::replace(&mut self.wire, entry.wire);
        self.undo.push(UndoEntry {
            label: entry.label.clone(),
            design: now,
            wire: now_wire,
        });
        Some(entry.label)
    }

    /// After undo/redo: follow the restored design's selected pattern and redraw.
    fn after_history_move(&mut self, what: &str, label: Option<String>) {
        self.merge_label = None;
        // The wire design may have changed too: keep its file and selection in step.
        self.wire_selected = self.wire_selected.min(self.wire.links.len().saturating_sub(1));
        self.save_wire_autosave();
        self.current_pat = self.design.active_pattern;
        self.selected = [false; PATTERN_SIZE];
        self.draw_design();
        if let Some(l) = label {
            self.status = format!("{what}: {l}");
        }
    }

    /// A short name for an action, shown in the History list.
    fn action_label(&self, action: &Action) -> String {
        use Action::*;
        let pat = self.current_pat + 1;
        match action {
            SelectIntoSlot(s) => {
                let bead = self
                    .list_selection
                    .and_then(|b| self.catalog.get(b))
                    .map_or("bead", |b| b.name.as_str());
                format!("Pattern {pat}: {bead} into slot {}", s + 1)
            }
            RemoveSlot(s) => format!("Pattern {pat}: remove slot {}", s + 1),
            MoveSlot(from, to) => format!("Pattern {pat}: move bead {} to {}", from + 1, to + 1),
            ShiftLeft => format!("Pattern {pat}: shift left"),
            ShiftRight => format!("Pattern {pat}: shift right"),
            Reorder => format!("Pattern {pat}: reorder"),
            Swap(a, b) => format!("Swap patterns {} and {}", a + 1, b + 1),
            Duplicate(a, b) => format!("Copy pattern {} to {}", a + 1, b + 1),
            ClearPattern(p) => format!("Clear pattern {}", p + 1),
            ClearAll => "Clear everything".into(),
            SettingsChanged => "Change length or pattern mode".into(),
            OptionsChanged => "Change clasp, crimp or pendant".into(),
            AutoPattern => format!("Automatic pattern {pat}"),
            Adjust(side, d) => format!(
                "{} {}",
                match side {
                    Side::Left => "Left",
                    Side::Right => "Right",
                    Side::Bottom => "Bottom",
                },
                if *d > 0 { "+1" } else { "-1" }
            ),
            UseManual => "Show manual edit design".into(),
            ClearManual => "Manual: clear design".into(),
            ManCopyMain => "Manual: copy main design".into(),
            ManAuto5 => "Automatic patterns 1-5".into(),
            ManSplitAll => "Manual: split all apart".into(),
            ManAddPattern(p) => format!("Manual: add pattern {}", p + 1),
            ManRemovePattern(p) => format!("Manual: remove pattern {}", p + 1),
            ManAddBead => "Manual: add bead".into(),
            ManClickGap(_) => "Manual: insert".into(),
            ManClickItem(_) => match self.edit_tool {
                EditTool::Delete => "Manual: delete".into(),
                EditTool::Split => "Manual: split pattern".into(),
                _ => "Manual: replace".into(),
            },
            ManDelete(_) => "Manual: delete".into(),
            ManSplit(_) => "Manual: split pattern".into(),
            ManFlip(_) => "Manual: flip".into(),
            ManMove(_, left) => format!("Manual: move {}", if *left { "left" } else { "right" }),
            _ => "Change".into(),
        }
    }

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        use Action::*;
        if !matches!(
            action,
            Undo | Redo | UndoSteps(_) | RedoSteps(_) | ToggleHistory | ToggleAbout | PrintPdf
        ) {
            self.undo_label = self.action_label(&action);
        }
        let edited = matches!(
            action,
            SelectIntoSlot(_)
                | RemoveSlot(_)
                | MoveSlot(..)
                | ShiftLeft
                | ShiftRight
                | Reorder
                | Swap(..)
                | Duplicate(..)
                | ClearPattern(_)
                | ClearAll
                | Undo
                | Redo
        );
        if edited
            || matches!(
                action,
                SettingsChanged | OptionsChanged | AutoPattern | Adjust(..) | UndoSteps(_) | RedoSteps(_)
            )
        {
            self.dirty = true;
        }
        match action {
            ChooseFolder(kind) => self.choose_folder(kind),
            SelectIntoSlot(slot) => match self.list_selection {
                Some(bead) => {
                    self.push_undo();
                    self.pattern_mut().set(slot, bead);
                }
                None => self.status = "Pick a bead from the list first.".into(),
            },
            RemoveSlot(slot) => {
                self.push_undo();
                self.pattern_mut().remove(slot);
            }
            SlotClicked(slot) => {
                if self.select_mode {
                    self.selected[slot] = !self.selected[slot];
                } else if let Some(bead) = self.design.patterns[self.current_pat].get(slot) {
                    self.list_selection = Some(bead); // reuse this bead elsewhere
                }
            }
            SlotToggleSelect(slot) => {
                self.selected[slot] = !self.selected[slot];
                if self.selected.iter().any(|&x| x) {
                    self.select_mode = true;
                }
            }
            MoveSlot(from, to) => {
                self.push_undo();
                self.pattern_mut().move_slot(from, to);
                move_item(&mut self.selected, from, to); // the selection moves with the bead
            }
            ShiftLeft | ShiftRight => {
                self.push_undo();
                let right = matches!(action, ShiftRight);
                if self.selected.iter().any(|&x| x) {
                    let mut sel = self.selected;
                    self.pattern_mut().shift_selected(&mut sel, right);
                    self.selected = sel;
                } else {
                    // Nothing selected: move the whole pattern round by one bead.
                    self.pattern_mut().rotate(right);
                }
            }
            SelectAll => {
                self.selected = [true; PATTERN_SIZE];
                self.select_mode = true;
            }
            DeselectAll => {
                self.selected = [false; PATTERN_SIZE];
                self.select_mode = false;
            }
            Reorder => {
                self.push_undo();
                self.pattern_mut().reorder();
            }
            Swap(a, b) => {
                self.push_undo();
                self.design.patterns.swap(a, b);
            }
            Duplicate(from, to) => {
                self.push_undo();
                self.design.patterns[to] = self.design.patterns[from];
            }
            ClearPattern(i) => {
                self.push_undo();
                self.design.patterns[i].clear();
            }
            ClearAll => {
                self.push_undo();
                self.design.patterns = [Pattern::default(); MAX_PATTERNS];
                self.design.manual.clear();
            }
            Undo => {
                let label = self.undo_once();
                self.after_history_move("Undo", label);
            }
            Redo => {
                let label = self.redo_once();
                self.after_history_move("Redo", label);
            }
            UndoSteps(n) => {
                let mut last = None;
                for _ in 0..n {
                    last = self.undo_once().or(last);
                }
                self.after_history_move("Went back to before", last);
            }
            RedoSteps(n) => {
                let mut last = None;
                for _ in 0..n {
                    last = self.redo_once().or(last);
                }
                self.after_history_move("Went forward to after", last);
            }
            ToggleHistory => self.show_history = !self.show_history,
            WireAddSelected => {
                let before = self.wire.clone();
                let op = if self.wire.links.is_empty() {
                    WireOp::AddLink
                } else {
                    WireOp::AddBead(self.wire_selected.min(self.wire.links.len() - 1))
                };
                self.wire_link_op(op);
                if self.wire != before {
                    let label = self.wire.describe_change(&before);
                    self.push_wire_undo(before, label, false);
                    self.wire_unsaved = true;
                    self.status = format!("Added to Link {}.", link_letter(self.wire_selected));
                }
            }
            ToggleAbout => self.show_about = !self.show_about,
            PrintPdf => self.print_pdf(ctx),
            SetLength(inches) => {
                if self.design.target_length_inches != inches {
                    self.undo_label = "Length".into();
                    self.push_undo();
                    self.design.target_length_inches = inches;
                    self.dirty = true;
                    self.draw_design();
                }
            }
            Draw => self.draw_design(),
            SettingsChanged => {
                // The control already changed the design: record how it was at the start of the frame.
                if self.frame_start != self.design {
                    self.undo_label = describe_change(&self.frame_start, &self.design);
                    let before = self.frame_start.clone();
                    self.push_entry(before, true);
                }
                if self.settings.auto_refresh {
                    self.draw_design();
                }
            }
            OptionsChanged => {
                if self.frame_start != self.design {
                    self.undo_label = describe_change(&self.frame_start, &self.design);
                    let before = self.frame_start.clone();
                    self.push_entry(before, true);
                }
                self.save_settings();
                self.draw_design();
            }
            AutoPattern => self.auto_pattern(),
            SaveImage => self.save_image(ctx),
            Adjust(side, delta) => {
                match side {
                    Side::Left => self.design.left_adjust += delta,
                    Side::Right => self.design.right_adjust += delta,
                    Side::Bottom => self.design.bottom_adjust += delta,
                }
                self.draw_design();
            }
            EditPattern(i) => self.select_pattern(i),
            GoEditPattern(p) => self.select_pattern(p),
            BackToEditTab => {
                self.tab = Tab::EditPatterns;
                self.came_from_edit_tab = false;
            }
            UseManual => {
                self.design.mode = DesignMode::Manual;
                self.dirty = true;
                self.draw_design();
            }
            ClearManual => self.manual_edit(|m, _| {
                m.clear();
                Ok(())
            }),
            ManCopyMain => {
                let mut from = self.design.clone();
                from.mode = self.copy_from_mode;
                let strand = build_strand(&from, &self.catalog);
                if strand.is_empty() {
                    self.status = "The Main design is empty: add beads to Pattern 1 first.".into();
                } else {
                    self.manual_edit(|m, pats| {
                        *m = ManualDesign::from_strand(&strand, pats);
                        Ok(())
                    });
                }
            }
            ManAuto5 => {
                if self.catalog.is_empty() {
                    return;
                }
                self.push_undo();
                for p in 0..MAX_PATTERNS {
                    self.design.patterns[p] = self.random_pattern();
                }
                if self.design.manual.is_empty() {
                    for p in 0..MAX_PATTERNS {
                        self.design.manual.push(ManualItem::Pattern {
                            pattern: p,
                            mirrored: false,
                        });
                    }
                }
                self.design.mode = DesignMode::Manual;
                self.dirty = true;
                self.draw_design();
                self.status = "Made 5 new automatic patterns (Undo with Ctrl+Z).".into();
            }
            ManSplitAll => self.manual_edit(|m, pats| {
                m.split_all(pats);
                Ok(())
            }),
            ManAddPattern(p) => {
                let mirrored = self.edit_mirrored;
                self.manual_edit(|m, pats| {
                    if pats[p].is_empty() {
                        return Err(format!("Pattern {} is empty.", p + 1));
                    }
                    if m.push(ManualItem::Pattern { pattern: p, mirrored }) {
                        Ok(())
                    } else {
                        Err("The design is full (500 items).".into())
                    }
                });
            }
            ManRemovePattern(p) => self.manual_edit(|m, _| {
                if m.remove_last_pattern(p) {
                    Ok(())
                } else {
                    Err(format!("Pattern {} isn't used in the design.", p + 1))
                }
            }),
            ManAddBead => match self.list_selection {
                Some(b) => self.manual_edit(|m, _| {
                    if m.push(ManualItem::Bead(b)) {
                        Ok(())
                    } else {
                        Err("The design is full (500 items).".into())
                    }
                }),
                None => self.status = "Pick a bead from the list on the Main tab first.".into(),
            },
            ManTool(tool) => {
                self.edit_tool = if self.edit_tool == tool { EditTool::None } else { tool };
            }
            ManClickGap(at) => {
                let item = match self.edit_tool {
                    EditTool::InsertPattern(p) => Some(ManualItem::Pattern {
                        pattern: p,
                        mirrored: self.edit_mirrored,
                    }),
                    EditTool::InsertBead => self.list_selection.map(ManualItem::Bead),
                    _ => None,
                };
                if let Some(item) = item {
                    self.manual_edit(|m, _| {
                        if m.insert(at, item) {
                            Ok(())
                        } else {
                            Err("The design is full (500 items).".into())
                        }
                    });
                } else if self.edit_tool == EditTool::InsertBead {
                    self.status = "Pick a bead from the list on the Main tab first.".into();
                }
            }
            ManClickItem(i) => {
                let mirrored = self.edit_mirrored;
                let bead = self.list_selection;
                match self.edit_tool {
                    EditTool::ReplacePattern(p) => self.manual_edit(|m, _| {
                        m.replace(i, ManualItem::Pattern { pattern: p, mirrored });
                        Ok(())
                    }),
                    EditTool::ReplaceBead => match bead {
                        Some(b) => self.manual_edit(|m, _| {
                            m.replace(i, ManualItem::Bead(b));
                            Ok(())
                        }),
                        None => self.status = "Pick a bead from the list on the Main tab first.".into(),
                    },
                    EditTool::Delete => self.manual_edit(|m, _| {
                        m.remove(i);
                        Ok(())
                    }),
                    EditTool::Split => self.manual_edit(|m, pats| {
                        m.split(i, pats);
                        Ok(())
                    }),
                    _ => {}
                }
            }
            ManDelete(i) => self.manual_edit(|m, _| {
                m.remove(i);
                Ok(())
            }),
            ManSplit(i) => self.manual_edit(|m, pats| {
                m.split(i, pats);
                Ok(())
            }),
            ManFlip(i) => self.manual_edit(|m, _| {
                m.flip(i);
                Ok(())
            }),
            ManMove(i, left) => self.manual_edit(|m, _| {
                m.move_item(i, left);
                Ok(())
            }),
            New => self.ask_then(AfterConfirm::New, ctx),
            Open => {
                let dir = self.bookmarks_dir(false);
                let filter = Filter("Bead design", &[design_file::EXTENSION]);
                // On the web the file arrives later (see `take_picked` in update).
                if let Some(path) = platform::pick_file(ctx, Pick::Design, filter, dir.as_deref()) {
                    self.ask_then(AfterConfirm::Open(path), ctx);
                }
            }
            OpenFile(path) => self.ask_then(AfterConfirm::Open(path), ctx),
            Save => self.save_design(),
            SaveAs => self.save_as(),
            QuickBookmark => self.quick_bookmark(),
            PreviewBookmark(i) => self.preview_bookmark(i),
            RefreshBookmarks => self.refresh_bookmarks(),
            MakerSave => self.maker_save(),
            MakerLibrary => self.maker_library(),
            MakerChoosePhoto => self.maker_choose_photo(ctx),
            MakerUsePhoto(path) => self.maker_load_photo(path),
            Quit => self.ask_then(AfterConfirm::Quit, ctx),
        }
        if edited && self.settings.auto_refresh {
            self.draw_design();
        }
    }

    // ----- design files (bookmarks) -----------------------------------------------

    fn has_design(&self) -> bool {
        self.design.patterns.iter().any(|p| !p.is_empty())
    }

    /// Runs `next` now, or first asks to save unsaved changes.
    fn ask_then(&mut self, next: AfterConfirm, ctx: &egui::Context) {
        if self.dirty && self.has_design() {
            self.confirm = Some(next);
        } else {
            self.do_after(next, ctx);
        }
    }

    fn do_after(&mut self, next: AfterConfirm, ctx: &egui::Context) {
        match next {
            AfterConfirm::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            AfterConfirm::New => self.new_design(),
            AfterConfirm::Open(path) => self.open_design(&path),
        }
    }

    fn new_design(&mut self) {
        self.undo_label = "New design".into();
        self.push_undo(); // Undo brings the old design back
        let keep = self.design.clone();
        self.design = Design {
            mode: keep.mode,
            target_length_inches: keep.target_length_inches,
            clasp: keep.clasp,
            use_clasp: keep.use_clasp,
            crimp: keep.crimp,
            crimps_per_end: keep.crimps_per_end,
            ..Design::default()
        };
        self.current_file = None;
        self.imported_name = None;
        self.dirty = false;
        self.current_pat = 0;
        self.selected = [false; PATTERN_SIZE];
        self.draw_design();
        self.status = "New design.".into();
    }

    /// The bookmarks folder; with `create`, makes one (next to the Beads folder) if none is set.
    fn bookmarks_dir(&mut self, create: bool) -> Option<PathBuf> {
        let set = PathBuf::from(&self.settings.bookmarks_folder);
        if !self.settings.bookmarks_folder.is_empty() && platform::is_dir(&set) {
            return Some(set);
        }
        if !create {
            return None;
        }
        let base = if !self.settings.main_folder.is_empty() {
            PathBuf::from(&self.settings.main_folder)
        } else {
            Path::new(&self.settings.bead_folder).parent()?.to_path_buf()
        };
        let dir = base.join("Bookmarks");
        platform::create_dir_all(&dir).ok()?;
        self.settings.bookmarks_folder = dir.to_string_lossy().into_owned();
        self.save_settings();
        Some(dir)
    }

    fn write_design(&mut self, path: &Path) {
        let saved = SavedDesign::from_design(&self.design, &parts!(self), self.settings.background);
        match platform::write(path, saved.to_text()) {
            Ok(()) => {
                self.current_file = Some(path.to_path_buf());
                self.imported_name = None;
                self.dirty = false;
                self.status = format!("Saved {}", path.display());
                self.bookmarks_loaded_from.clear(); // refresh the Bookmarks tab list
            }
            Err(e) => self.status = format!("Could not save {}: {e}", path.display()),
        }
    }

    fn save_design(&mut self) {
        match self.current_file.clone() {
            Some(path) => self.write_design(&path),
            None => self.save_as(),
        }
    }

    fn save_as(&mut self) {
        if !self.has_design() {
            self.status = "Nothing to save yet: add beads to Pattern 1.".into();
            return;
        }
        let saved = SavedDesign::from_design(&self.design, &parts!(self), self.settings.background);
        let name = self
            .current_file
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| saved.auto_file_name(&timestamp()));
        let dir = self.bookmarks_dir(true);
        let filter = Filter("Bead design", &[design_file::EXTENSION]);
        if let Some(path) = platform::save_file(&name, filter, dir.as_deref()) {
            self.write_design(&path);
        }
    }

    /// The 2013 "BookMark" button: save straight into the Bookmarks folder with an automatic name.
    fn quick_bookmark(&mut self) {
        if !self.has_design() {
            self.status = "Nothing to bookmark yet: add beads to Pattern 1.".into();
            return;
        }
        let Some(dir) = self.bookmarks_dir(true) else {
            self.status = "Choose a Bookmarks folder on the \"Bead & Clasp Folders\" tab first.".into();
            return;
        };
        let saved = SavedDesign::from_design(&self.design, &parts!(self), self.settings.background);
        let name = saved.auto_file_name(&timestamp());
        let mut path = dir.join(&name);
        let mut n = 2;
        while platform::exists(&path) {
            let stem = name.trim_end_matches(&format!(".{}", design_file::EXTENSION));
            path = dir.join(format!("{stem}_{n}.{}", design_file::EXTENSION));
            n += 1;
        }
        self.write_design(&path);
    }

    fn open_design(&mut self, path: &Path) {
        let text = match platform::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("Could not open {}: {e}", path.display());
                return;
            }
        };
        let saved = match SavedDesign::parse(&text) {
            Ok(s) => s,
            Err(msg) => {
                self.status = format!("{}: {msg}", path.display());
                return;
            }
        };
        let (design, missing) = saved.to_design(&parts!(self), &self.design);
        self.undo_label = format!(
            "Open {}",
            path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()
        );
        self.push_undo();
        self.design = design;
        if let Some(bg) = saved.background {
            self.settings.background = bg;
        }
        let is_2013 = text.starts_with("Bead Design File");
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if is_2013 {
            // Keep the original 2013 file untouched: Save will ask for a new name.
            self.current_file = None;
            self.imported_name = Some(file_name.clone());
        } else {
            self.current_file = Some(path.to_path_buf());
            self.imported_name = None;
        }
        self.dirty = false;
        self.current_pat = self.design.active_pattern; // the pattern that was selected when saved
        self.selected = [false; PATTERN_SIZE];
        self.draw_design();

        let mut msg = format!("Opened {file_name}");
        if is_2013 {
            msg += " (2013 bookmark; Save will make a new file)";
        }
        if !missing.is_empty() {
            msg += &format!(". Beads not found: {}", missing.join(", "));
        }
        if saved.unreadable_manual > 0 {
            msg += &format!(
                ". {} single bead(s) of the 2013 manual design were saved by list position and couldn't be read",
                saved.unreadable_manual
            );
        }
        self.status = msg;
    }

    // ----- Bookmarks tab ------------------------------------------------------------

    fn refresh_bookmarks(&mut self) {
        let dir = self.settings.bookmarks_folder.clone();
        self.bookmarks_loaded_from = dir.clone();
        self.bookmarks.clear();
        self.bookmark_selected = None;
        self.bookmark_preview.clear();
        self.bookmark_info.clear();
        if dir.is_empty() {
            return;
        }
        let mut files: Vec<(u64, PathBuf)> = platform::list(Path::new(&dir))
            .into_iter()
            .filter(|(p, is_dir)| {
                !is_dir
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case(design_file::EXTENSION))
            })
            .map(|(p, _)| (platform::modified_millis(&p), p))
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0)); // newest first
        self.bookmarks = files.into_iter().map(|(_, p)| p).collect();
    }

    fn preview_bookmark(&mut self, i: usize) {
        self.bookmark_selected = Some(i);
        self.bookmark_preview.clear();
        let Some(path) = self.bookmarks.get(i).cloned() else {
            return;
        };
        let parsed = platform::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| SavedDesign::parse(&t));
        let saved = match parsed {
            Ok(s) => s,
            Err(msg) => {
                self.bookmark_info = msg;
                return;
            }
        };
        let parts = parts!(self);
        let (design, missing) = saved.to_design(&parts, &self.design);
        let strand = build_strand(&design, &self.catalog);
        self.bookmark_preview = layout_circular(&strand, &design, &parts);
        let mode = match design.mode {
            DesignMode::OnePatternLinear => "1 pattern, linear",
            DesignMode::OnePatternMirrored => "1 pattern, mirrored",
            DesignMode::TwoPattern => "2 patterns",
            DesignMode::Manual => "manual edit design",
        };
        let mut info = format!(
            "{mode}, {} beads, {:.2} in",
            strand.len(),
            length_inches(&strand, &design, &parts)
        );
        if !missing.is_empty() {
            info += &format!("\nBeads not found: {}", missing.join(", "));
        }
        if saved.unreadable_manual > 0 {
            info += &format!(
                "\n{} single bead(s) of the 2013 manual design couldn't be read",
                saved.unreadable_manual
            );
        }
        self.bookmark_info = info;
    }

    /// Runs one change to the manual design with undo, switching the Main tab to
    /// the Manual Edit design and redrawing. An `Err` message means nothing changed.
    fn manual_edit(&mut self, change: impl FnOnce(&mut ManualDesign, &[Pattern; MAX_PATTERNS]) -> Result<(), String>) {
        let before = self.design.clone();
        let patterns = self.design.patterns;
        match change(&mut self.design.manual, &patterns) {
            Ok(()) => {
                self.push_entry(before, false);
                if self.design.mode != DesignMode::Manual {
                    self.design.mode = DesignMode::Manual;
                    self.status = "The Main tab now shows the Manual Edit design.".into();
                }
                self.dirty = true;
                self.draw_design();
            }
            Err(msg) => self.status = msg,
        }
    }

    /// One automatic pattern (random or symmetrical, as set on the Main tab).
    fn random_pattern(&mut self) -> Pattern {
        // Like 2013: use the beads in the chosen sub-folder if one is selected.
        let pool: Vec<usize> = (0..self.catalog.len()).filter(|&i| self.in_current_folder(i)).collect();
        let pool = if pool.is_empty() {
            (0..self.catalog.len()).collect()
        } else {
            pool
        };
        let (min, max) = (self.settings.auto_min_beads, self.settings.auto_max_beads);
        // A colour scheme (once the colours are known).
        let scheme = ColourScheme::from_key(&self.settings.auto_colours).unwrap_or_default();
        let coloured: Vec<(usize, BeadColour)> = pool
            .iter()
            .filter_map(|&b| self.colours.get(b).copied().flatten().map(|c| (b, c)))
            .collect();
        if scheme != ColourScheme::Any && coloured.len() >= 2 {
            let cap = if self.settings.auto_symmetrical {
                (PATTERN_SIZE + 2) / 2
            } else {
                PATTERN_SIZE
            };
            let n = self.rng.between(min.clamp(1, cap), max.clamp(1, cap));
            let chosen = colours::choose_beads(&coloured, n, scheme, &mut self.rng);
            return if self.settings.auto_symmetrical {
                arrange_symmetric(&chosen)
            } else {
                arrange_random(&chosen, scheme.keeps_order(), &mut self.rng)
            };
        }
        let picked = if self.settings.auto_symmetrical {
            auto_symmetric(pool.len(), min, max, &mut self.rng)
        } else {
            auto_random(pool.len(), min, max, &mut self.rng)
        };
        let mut p = Pattern::default();
        for (slot, bead) in picked.slots.iter().enumerate() {
            if let Some(b) = bead {
                p.set(slot, pool[*b]);
            }
        }
        p
    }

    fn auto_pattern(&mut self) {
        if self.catalog.is_empty() {
            return;
        }
        self.undo_label = format!("Automatic pattern {}", self.current_pat + 1);
        self.push_undo();
        // Fill the pattern being edited (Pattern 1, 2, ... as chosen under "Editing").
        let target = self.current_pat;
        self.design.patterns[target] = self.random_pattern();
        // A 2-pattern design can't be drawn without Pattern 2: fall back to one pattern.
        if self.design.mode == DesignMode::TwoPattern && self.design.patterns[1].is_empty() {
            self.design.mode = DesignMode::OnePatternLinear;
        }
        self.selected = [false; PATTERN_SIZE];
        self.dirty = true;
        self.draw_design();
        self.status = format!("New automatic Pattern {}.", target + 1);
    }

    fn in_current_folder(&self, bead: usize) -> bool {
        let want = &self.settings.current_bead_folder;
        want.is_empty() || self.catalog.get(bead).is_some_and(|b| &b.folder == want)
    }

    // ----- drawing -----------------------------------------------------------------

    fn draw_design(&mut self) {
        if self.design.mode == DesignMode::TwoPattern && self.design.patterns[1].is_empty() {
            self.status = "2 Patterns needs at least one bead in Pattern 2.".into();
            return;
        }
        if self.design.mode == DesignMode::Manual && self.design.manual.is_empty() {
            self.status = "The Manual Edit design is empty: add patterns on the Edit Patterns tab.".into();
        }
        let parts = parts!(self);
        let strand = build_strand(&self.design, &self.catalog);
        self.circular = layout_circular(&strand, &self.design, &parts);
        self.linear = layout_linear(&strand, &self.design, &parts);

        let items = material_list(&strand, &self.design, &parts);
        let mut text = String::new();
        for (count, name) in &items {
            text += &format!("{count:>3}  {name}\n");
        }
        self.material_lines.clear();
        if !strand.is_empty() {
            let length = length_inches(&strand, &self.design, &parts);
            text += &format!(
                "\nTotal beads: {}\nCalculated length: {:.2} in\nBeading wire to cut: {:.1} in\n  ({} in extra for crimping)\n",
                strand.len(),
                length,
                wire_length_inches(length),
                WIRE_EXTRA_INCHES
            );
            self.material_lines.push(format!("{length:.2} in necklace length"));
            self.material_lines
                .push(format!("{:.1} in beading wire to cut", wire_length_inches(length)));
            self.material_lines.push(String::new());
            self.material_lines
                .extend(items.iter().map(|(c, n)| format!("{c:>3}  {n}")));
        }
        // Stock and prices (only shown once something is entered on the Inventory tab).
        self.cost_lines = self.inventory.cost(&items);
        if !strand.is_empty() && !self.inventory.is_empty() {
            let cur = &self.settings.currency;
            let total: f64 = self.cost_lines.iter().map(|l| l.cost()).sum();
            let to_buy: Vec<&CostLine> = self.cost_lines.iter().filter(|l| l.to_buy > 0).collect();
            let buy_cost: f64 = to_buy.iter().map(|l| l.buy_cost()).sum();
            text += &format!("\nCost of this design: {cur}{total:.2}\n");
            if to_buy.is_empty() {
                text += "You have everything you need.\n";
            } else {
                text += &format!("To buy ({cur}{buy_cost:.2}):\n");
                for l in &to_buy {
                    text += &format!("{:>3}  {}\n", l.to_buy, inventory::base_name(&l.name));
                }
            }
        }
        self.materials = text;
    }

    /// Lines for the PDF design sheet: the material list, then cost and shopping list.
    fn pdf_lines(&self) -> Vec<String> {
        let mut lines = self.material_lines.clone();
        if !self.inventory.is_empty() && !self.cost_lines.is_empty() {
            let cur = &self.settings.currency;
            let total: f64 = self.cost_lines.iter().map(|l| l.cost()).sum();
            lines.push(String::new());
            lines.push(format!("Cost of this design: {cur}{total:.2}"));
            for l in self.cost_lines.iter().filter(|l| l.to_buy > 0) {
                lines.push(format!(
                    "Buy {} x {} (have {})",
                    l.to_buy,
                    inventory::base_name(&l.name),
                    l.on_hand
                ));
            }
        }
        lines
    }

    /// The pieces shown on the current tab (the circle for tabs without their own view).
    fn placed_for_tab(&self) -> Vec<Placed> {
        match self.tab {
            Tab::Linear => self.linear.clone(),
            Tab::Arc => self.arc_layout(),
            Tab::Bookmarks if !self.bookmark_preview.is_empty() => self.bookmark_preview.clone(),
            _ => self.circular.clone(),
        }
    }

    /// Renders `placed` into a picture `width` pixels wide on the chosen
    /// background. With `with_list`, the material list is written inside the circle.
    fn render_picture(&mut self, ctx: &egui::Context, placed: &[Placed], width: u32, with_list: bool) -> Rgba {
        let parts = parts!(self);
        for p in placed {
            if let Some(file) = parts.info(p.piece).and_then(|i| i.path) {
                self.images.get(ctx, file); // make sure pixels are loaded
            }
        }
        let margin = width as f64 / 120.0;
        let height = ((width as f64) * Fit::aspect(placed)).ceil().max(1.0) as u32 + 2 * margin as u32;
        let [r, g, b] = self.settings.background.rgb();
        let mut canvas = Rgba::filled(width, height, [r, g, b, 255]);
        let images = &self.images;
        render::compose(&mut canvas, placed, margin, |piece| {
            parts
                .info(piece)
                .and_then(|i| i.path)
                .and_then(|file| images.pixels(file))
        });
        if with_list && !self.material_lines.is_empty() {
            if self.text_painter.is_none() {
                self.text_painter = TextPainter::new();
            }
            if let (Some(tp), Some(fit), Some(radius)) = (
                self.text_painter.as_ref(),
                Fit::compute(placed, width as f64, height as f64, margin),
                ring_radius(placed),
            ) {
                let half = radius * 0.62;
                let (x0, y0) = fit.apply(-half, -half);
                let (x1, y1) = fit.apply(half, half);
                let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
                let lines = &self.material_lines;
                let widest = lines.iter().map(|l| tp.width(l, 100.0)).fold(1.0, f32::max) / 100.0;
                let size = (bh / (lines.len() as f32 * 1.3))
                    .min(bw / widest)
                    .clamp(8.0, width as f32 / 40.0);
                let top = y0 as f32 + (bh - lines.len() as f32 * size * 1.3).max(0.0) / 2.0;
                let colour = text_colour(self.settings.background);
                for (i, line) in lines.iter().enumerate() {
                    tp.draw(&mut canvas, x0 as f32, top + i as f32 * size * 1.3, line, size, colour);
                }
            }
        }
        canvas
    }

    fn save_image(&mut self, ctx: &egui::Context) {
        if let Some(dr) = self.wire_on_tab() {
            if dr.is_empty() {
                self.status = "Add links on the Wire Links tab first.".into();
            } else {
                self.wire_save_image(ctx, &dr);
            }
            return;
        }
        let placed = self.placed_for_tab();
        if placed.is_empty() {
            self.status = "Draw a design first.".into();
            return;
        }
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let Some(path) = platform::save_file("BeadDesign.png", Filter("PNG image", &["png"]), start.as_deref()) else {
            return;
        };
        // The material list goes inside the circle (like 2013), not on the other views.
        let circle = !matches!(self.tab, Tab::Linear | Tab::Arc | Tab::Bookmarks);
        let canvas = self.render_picture(ctx, &placed, 2400, circle && self.settings.materials_on_picture);
        self.status = match encode_png(&canvas).and_then(|png| platform::write(&path, png)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save image: {e}"),
        };
    }

    /// File > Print: a one-page PDF design sheet (picture + material list), opened
    /// in the computer's PDF viewer to print.
    fn print_pdf(&mut self, ctx: &egui::Context) {
        if let Some(dr) = self.wire_on_tab() {
            if dr.is_empty() {
                self.status = "Add links on the Wire Links tab first.".into();
            } else {
                let (_, lines) = self.wire_text_and_pdf_lines();
                self.wire_print(ctx, &dr, lines);
            }
            return;
        }
        let placed = if matches!(self.tab, Tab::Linear | Tab::Arc) {
            self.placed_for_tab()
        } else {
            self.circular.clone()
        };
        if placed.is_empty() {
            self.status = "Draw a design first.".into();
            return;
        }
        let name = match (&self.current_file, &self.imported_name) {
            (Some(p), _) => p
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            (None, Some(n)) => n.trim_end_matches(".txt").to_string(),
            (None, None) => "Bead design".to_string(),
        };
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let Some(path) = platform::save_file(
            &format!("{name}.pdf"),
            Filter("PDF document", &["pdf"]),
            start.as_deref(),
        ) else {
            return;
        };

        let canvas = self.render_picture(ctx, &placed, 1800, false);
        // The PDF holds the picture as a JPEG on the background colour (no transparency needed).
        let rgb: Vec<u8> = canvas.pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut jpeg = Vec::new();
        let encoded = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode(
            &rgb,
            canvas.width,
            canvas.height,
            image::ExtendedColorType::Rgb8,
        );
        if let Err(e) = encoded {
            self.status = format!("Could not make the picture: {e}");
            return;
        }
        let mode = match self.design.mode {
            DesignMode::OnePatternLinear => "1 pattern, linear",
            DesignMode::OnePatternMirrored => "1 pattern, mirrored",
            DesignMode::TwoPattern => "2 patterns",
            DesignMode::Manual => "manual edit design",
        };
        let date = chrono::Local::now().format("%d %b %Y").to_string();
        let subtitle = format!("Bead design  -  {mode}  -  {date}");
        let pdf =
            beads_core::pdf::design_sheet(&name, &subtitle, &jpeg, canvas.width, canvas.height, &self.pdf_lines());
        match platform::write(&path, pdf) {
            Ok(()) if platform::IS_WEB => {
                self.status = format!("Downloaded {name}.pdf - open it to print.");
            }
            Ok(()) => {
                self.status = format!("Saved {} - opening it to print", path.display());
                if let Err(e) = platform::open_with_system(&path) {
                    self.status = format!("Saved {} (couldn't open it: {e})", path.display());
                }
            }
            Err(e) => self.status = format!("Could not save {}: {e}", path.display()),
        }
    }

    // ----- UI pieces ---------------------------------------------------------------

    fn menu_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Choose Bead Folder…").clicked() {
                    actions.push(Action::ChooseFolder(FolderKind::Beads));
                    ui.close_menu();
                }
                let file_items: [(&str, fn() -> Action); 5] = [
                    ("New Design            Ctrl+N", || Action::New),
                    ("Open Necklace File…   Ctrl+O", || Action::Open),
                    ("Save Necklace File    Ctrl+S", || Action::Save),
                    ("Save As…", || Action::SaveAs),
                    ("Bookmark (quick save) Ctrl+B", || Action::QuickBookmark),
                ];
                for (label, make) in file_items {
                    if ui.button(label).clicked() {
                        actions.push(make());
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button("Save Design Image…").clicked() {
                    actions.push(Action::SaveImage);
                    ui.close_menu();
                }
                if ui.button("Print / PDF Design Sheet…  Ctrl+P").clicked() {
                    actions.push(Action::PrintPdf);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    actions.push(Action::Quit);
                }
            });
            ui.menu_button("Edit", |ui| {
                let items: [(&str, fn() -> Action); 7] = [
                    ("Undo            Ctrl+Z", || Action::Undo),
                    ("Redo            Ctrl+Y", || Action::Redo),
                    ("History…        Ctrl+H", || Action::ToggleHistory),
                    ("Select All      Ctrl+A", || Action::SelectAll),
                    ("Deselect All    Ctrl+D", || Action::DeselectAll),
                    ("Shift Left      Ctrl+←", || Action::ShiftLeft),
                    ("Shift Right     Ctrl+→", || Action::ShiftRight),
                ];
                for (label, make) in items {
                    if ui.button(label).clicked() {
                        actions.push(make());
                        ui.close_menu();
                    }
                }
                ui.separator();
                ui.menu_button("Duplicate Pattern", |ui| {
                    for from in 0..MAX_PATTERNS {
                        ui.menu_button(format!("Pattern {} to", from + 1), |ui| {
                            for to in (0..MAX_PATTERNS).filter(|&t| t != from) {
                                if ui.button(format!("Pattern {}", to + 1)).clicked() {
                                    actions.push(Action::Duplicate(from, to));
                                    ui.close_menu();
                                }
                            }
                        });
                    }
                });
                ui.menu_button("Swap Patterns", |ui| {
                    for a in 0..MAX_PATTERNS {
                        for b in a + 1..MAX_PATTERNS {
                            if ui.button(format!("Pattern {} and {}", a + 1, b + 1)).clicked() {
                                actions.push(Action::Swap(a, b));
                                ui.close_menu();
                            }
                        }
                    }
                });
                ui.menu_button("Clear", |ui| {
                    for p in 0..MAX_PATTERNS {
                        if ui.button(format!("Pattern {}", p + 1)).clicked() {
                            actions.push(Action::ClearPattern(p));
                            ui.close_menu();
                        }
                    }
                    if ui.button("Manual Edit Design").clicked() {
                        actions.push(Action::ClearManual);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Everything").clicked() {
                        actions.push(Action::ClearAll);
                        ui.close_menu();
                    }
                });
            });
            ui.menu_button("Help", |ui| {
                if ui.button("About Bunch-a-Beads…").clicked() {
                    actions.push(Action::ToggleAbout);
                    ui.close_menu();
                }
            });
        });
    }

    fn bead_list_panel(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        // Double-clicking a bead (in the list or its preview) adds it to the design.
        let mut double_clicked = false;
        if ui
            .add(colour_button("Bead Folder…", FILE_TAN))
            .on_hover_text("Choose the folder that holds your bead pictures")
            .clicked()
        {
            actions.push(Action::ChooseFolder(FolderKind::Beads));
        }
        let before = self.settings.current_bead_folder.clone();
        let shown_name = if before.is_empty() {
            "All folders".to_string()
        } else {
            before.clone()
        };
        egui::ComboBox::from_label("Folder")
            .selected_text(shown_name)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.settings.current_bead_folder, String::new(), "All folders");
                for f in &self.bead_subfolders {
                    ui.selectable_value(&mut self.settings.current_bead_folder, f.clone(), f.as_str());
                }
            });
        if self.settings.current_bead_folder != before {
            self.save_settings();
        }
        ui.horizontal(|ui| {
            ui.label("Find:");
            ui.text_edit_singleline(&mut self.filter);
        });
        ui.horizontal(|ui| {
            let label = self.colour_filter.map_or("All colours", |f| f.label());
            egui::ComboBox::from_id_salt("colour_filter")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.colour_filter, None, "All colours");
                    for fam in ColourFamily::ALL {
                        ui.selectable_value(&mut self.colour_filter, Some(fam), fam.label());
                    }
                });
            ui.label("Colour");
            if self.colour_rx.is_some() {
                ui.spinner().on_hover_text("Working out bead colours from the photos…");
            }
        });
        let filter = self.filter.to_lowercase();
        let colour_filter = self.colour_filter;
        let shown: Vec<usize> = (0..self.catalog.len())
            .filter(|&i| self.in_current_folder(i))
            .filter(|&i| match colour_filter {
                None => true,
                Some(f) => self.colours.get(i).copied().flatten().is_some_and(|c| c.family == f),
            })
            .filter(|&i| {
                filter.is_empty()
                    || self
                        .catalog
                        .get(i)
                        .is_some_and(|b| b.name.to_lowercase().contains(&filter))
            })
            .collect();

        let preview_h = 170.0;
        let row_h = ui.text_style_height(&egui::TextStyle::Body) + 2.0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height((ui.available_height() - preview_h).max(100.0))
            .show_rows(ui, row_h, shown.len(), |ui, rows| {
                for &i in &shown[rows] {
                    let name = self.catalog.get(i).map(|b| b.name.as_str()).unwrap_or("?");
                    ui.horizontal(|ui| {
                        // A small swatch of the bead's colour.
                        let (sw, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        if let Some(c) = self.colours.get(i).copied().flatten() {
                            ui.painter()
                                .rect_filled(sw, 2.0, Color32::from_rgb(c.rgb[0], c.rgb[1], c.rgb[2]));
                        }
                        let resp = ui.selectable_label(self.list_selection == Some(i), name);
                        if resp.clicked() {
                            self.list_selection = Some(i);
                        }
                        if resp.double_clicked() {
                            self.list_selection = Some(i);
                            double_clicked = true;
                        }
                    });
                }
            });

        ui.separator();
        if let Some(info) = self.list_selection.and_then(|i| self.catalog.get(i)) {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(120.0), Sense::click());
            let hint = match self.tab {
                Tab::Wire => "Double-click to add this bead to the selected link",
                _ => "Double-click to put this bead in the next empty place in the pattern",
            };
            if resp.on_hover_text(hint).double_clicked() {
                double_clicked = true;
            }
            ui.painter().rect_filled(rect, 4.0, Color32::WHITE);
            if let Some(img) = info.image_path.as_deref().and_then(|p| self.images.get(ui.ctx(), p)) {
                paint_thumb(
                    ui.painter(),
                    img.texture.id(),
                    info.width_px,
                    info.height_px,
                    rect,
                    true,
                );
            }
            ui.label(format!(
                "{}\n{} × {} px  ({:.1} × {:.1} mm)",
                match self.list_selection.and_then(|i| self.colours.get(i).copied().flatten()) {
                    Some(c) => format!("{}  ({})", info.name, c.family.label()),
                    None => info.name.clone(),
                },
                info.width_px,
                info.height_px,
                catalog::px_to_mm(info.width_px as f64),
                catalog::px_to_mm(info.height_px as f64)
            ));
        }
        if double_clicked && self.list_selection.is_some() {
            match self.tab {
                Tab::Wire => actions.push(Action::WireAddSelected),
                _ => {
                    let pattern = &self.design.patterns[self.current_pat];
                    match (0..PATTERN_SIZE).find(|&s| pattern.get(s).is_none()) {
                        Some(slot) => actions.push(Action::SelectIntoSlot(slot)),
                        None => self.status = format!("Pattern {} is full.", self.current_pat + 1),
                    }
                }
            }
        }
    }

    fn main_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ctx = ui.ctx().clone();
        // All five patterns, as in 2013. The selected one is edited below and is
        // the one drawn by the 1-pattern modes.
        let shown = MAX_PATTERNS;

        // Which pattern is being edited: one row per pattern, radio button beside its preview.
        if self.came_from_edit_tab
            && ui
                .add(colour_button("◀ Back to Edit Patterns", PATTERN_BLUE))
                .on_hover_text("Return to the Edit Patterns tab")
                .clicked()
        {
            actions.push(Action::BackToEditTab);
        }
        ui.horizontal(|ui| {
            egui::Grid::new("pattern_rows").spacing([8.0, 3.0]).show(ui, |ui| {
                ui.label(RichText::new("Editing").strong());
                ui.label(
                    RichText::new("(also the pattern drawn by the 1-pattern designs)")
                        .small()
                        .color(Color32::GRAY),
                );
                ui.end_row();
                for i in 0..shown {
                    if ui.radio(self.current_pat == i, format!("Pattern {}", i + 1)).clicked() {
                        actions.push(Action::EditPattern(i));
                    }
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(420.0, 22.0), Sense::click());
                    let bg = if i == self.current_pat {
                        Color32::from_rgb(225, 240, 255)
                    } else {
                        Color32::WHITE
                    };
                    ui.painter().rect_filled(rect, 2.0, bg);
                    ui.painter().rect_stroke(
                        rect,
                        2.0,
                        Stroke::new(1.0_f32, Color32::LIGHT_GRAY),
                        egui::StrokeKind::Inside,
                    );
                    let mut x = rect.left() + 2.0;
                    for bead in self.design.patterns[i].beads() {
                        let Some(info) = self.catalog.get(bead) else { continue };
                        let Some(img) = info.image_path.as_deref().and_then(|p| self.images.get(&ctx, p)) else {
                            continue;
                        };
                        let h = rect.height() - 4.0;
                        let w = h * info.width_px as f32 / info.height_px.max(1) as f32;
                        let r = Rect::from_min_size(Pos2::new(x, rect.top() + 2.0), Vec2::new(w, h));
                        ui.painter().image(img.texture.id(), r, full_uv(), Color32::WHITE);
                        x += w + 1.0;
                    }
                    if resp.on_hover_text(format!("Click to edit Pattern {}", i + 1)).clicked() {
                        actions.push(Action::EditPattern(i));
                    }
                    ui.end_row();
                }
            });
        });
        ui.add_space(4.0);

        // The 12 slots: picture / Select n / Remove.
        egui::Grid::new("slots").spacing([4.0, 2.0]).show(ui, |ui| {
            let pattern = self.design.patterns[self.current_pat];
            // Dragging a bead to another place: (from slot, its picture) while dragging.
            let mut slot_rects = [Rect::NOTHING; PATTERN_SIZE];
            let mut dragging: Option<(usize, Option<(egui::TextureId, u32, u32)>)> = None;
            let mut dropped: Option<usize> = None;
            for s in 0..PATTERN_SIZE {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(SLOT_PX), Sense::click_and_drag());
                slot_rects[s] = rect;
                let painter = ui.painter();
                painter.rect_filled(
                    rect,
                    3.0,
                    if self.selected[s] {
                        SELECTED_GOLD
                    } else {
                        Color32::from_gray(250)
                    },
                );
                let stroke = if self.selected[s] {
                    Stroke::new(3.0_f32, Color32::from_rgb(200, 120, 0))
                } else {
                    Stroke::new(1.0_f32, Color32::from_gray(200))
                };
                painter.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Inside);
                let mut tip = "(empty)".to_string();
                let mut picture = None;
                if let Some(info) = pattern.get(s).and_then(|b| self.catalog.get(b)) {
                    if let Some(img) = info.image_path.as_deref().and_then(|p| self.images.get(&ctx, p)) {
                        picture = Some((img.texture.id(), info.width_px, info.height_px));
                        if !resp.dragged() {
                            paint_thumb(
                                ui.painter(),
                                img.texture.id(),
                                info.width_px,
                                info.height_px,
                                rect.shrink(3.0),
                                true,
                            );
                        }
                    }
                    tip = format!("{}\nDrag to move it; Ctrl+click to select it for shifting", info.name);
                }
                if pattern.get(s).is_some() && resp.dragged() {
                    dragging = Some((s, picture));
                }
                if pattern.get(s).is_some() && resp.drag_stopped() {
                    dropped = Some(s);
                }
                let resp = resp.on_hover_text(tip);
                if resp.clicked() {
                    let (ctrl, shift) = ui.input(|i| (i.modifiers.command, i.modifiers.shift));
                    actions.push(if ctrl || shift {
                        Action::SlotToggleSelect(s)
                    } else {
                        Action::SlotClicked(s)
                    });
                }
            }
            // While dragging: mark where it will go and carry the picture under the pointer.
            let pointer = ui.ctx().pointer_latest_pos();
            let target = |p: Option<Pos2>| p.and_then(|p| slot_rects.iter().position(|r| r.expand(2.0).contains(p)));
            if let Some((from, picture)) = dragging {
                if let Some(to) = target(pointer).filter(|&to| to != from) {
                    let r = slot_rects[to];
                    let x = if to > from { r.right() + 2.0 } else { r.left() - 2.0 };
                    ui.painter().line_segment(
                        [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
                        Stroke::new(3.0_f32, Color32::from_rgb(200, 120, 0)),
                    );
                }
                if let (Some(p), Some((tex, w, h))) = (pointer, picture) {
                    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("slot_drag"));
                    let r = Rect::from_center_size(p, Vec2::splat(SLOT_PX));
                    paint_thumb(&ui.ctx().layer_painter(layer), tex, w, h, r.shrink(3.0), true);
                }
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            if let Some(from) = dropped {
                if let Some(to) = target(pointer).filter(|&to| to != from) {
                    actions.push(Action::MoveSlot(from, to));
                }
            }
            ui.end_row();
            for s in 0..PATTERN_SIZE {
                if ui
                    .add(colour_button(&format!("Select {}", s + 1), PATTERN_BLUE))
                    .on_hover_text("Put the bead chosen in the list into this position")
                    .clicked()
                {
                    actions.push(Action::SelectIntoSlot(s));
                }
            }
            ui.end_row();
            for s in 0..PATTERN_SIZE {
                if ui.add(colour_button("Remove", PATTERN_BLUE)).clicked() {
                    actions.push(Action::RemoveSlot(s));
                }
            }
            ui.end_row();
        });

        // Pattern edit buttons.
        ui.horizontal(|ui| {
            let was = self.select_mode;
            ui.toggle_value(&mut self.select_mode, "Select/Deselect Beads")
                .on_hover_text(
                    "Turn on, then click beads in the pattern to select them for shifting \
                 (or Ctrl+click them at any time)",
                );
            if was && !self.select_mode {
                self.selected = [false; PATTERN_SIZE];
            }
            let buttons: [(&str, &str, Action); 3] = [
                (
                    "< Left",
                    "Shift the selected beads left; with none selected, the whole pattern (Ctrl+Left)",
                    Action::ShiftLeft,
                ),
                (
                    "Right >",
                    "Shift the selected beads right; with none selected, the whole pattern (Ctrl+Right)",
                    Action::ShiftRight,
                ),
                (
                    "<<Reorder>>",
                    "Remove blanks and rotate the pattern one bead to the right",
                    Action::Reorder,
                ),
            ];
            for (label, tip, action) in buttons {
                if ui.add(colour_button(label, PATTERN_BLUE)).on_hover_text(tip).clicked() {
                    actions.push(action);
                }
            }
            // Swap or copy the selected pattern with any other one.
            let cur = self.current_pat;
            ui.menu_button(
                RichText::new(format!("Swap {} ↔ ▾", cur + 1)).color(Color32::BLACK),
                |ui| {
                    for other in (0..MAX_PATTERNS).filter(|&o| o != cur) {
                        if ui.button(format!("with Pattern {}", other + 1)).clicked() {
                            actions.push(Action::Swap(cur, other));
                            ui.close_menu();
                        }
                    }
                },
            )
            .response
            .on_hover_text("Swap this pattern with another one");
            ui.menu_button(
                RichText::new(format!("Copy {} to ▾", cur + 1)).color(Color32::BLACK),
                |ui| {
                    for other in (0..MAX_PATTERNS).filter(|&o| o != cur) {
                        if ui.button(format!("Pattern {}", other + 1)).clicked() {
                            actions.push(Action::Duplicate(cur, other));
                            ui.close_menu();
                        }
                    }
                },
            )
            .response
            .on_hover_text("Copy this pattern over another one");
        });
        ui.separator();

        // Controls on the left, the design on the right.
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(210.0);
                self.design_controls(ui, actions);
            });
            let (grid, bg) = (self.settings.show_grid, self.settings.background);
            let list = self
                .settings
                .materials_on_picture
                .then_some(self.material_lines.as_slice());
            design_canvas_listed(ui, &mut self.images, &parts!(self), &self.circular, grid, bg, list);
        });
    }

    fn design_controls(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        ui.label(RichText::new("# of Patterns").strong());
        for (mode, label) in [
            (DesignMode::OnePatternLinear, "1 Pattern - Linear"),
            (DesignMode::OnePatternMirrored, "1 Pattern - Mirrored"),
            (DesignMode::TwoPattern, "2 Patterns"),
            (DesignMode::Manual, "Manual Edit Design"),
        ] {
            if ui.radio_value(&mut self.design.mode, mode, label).changed() {
                actions.push(Action::SettingsChanged);
            }
        }
        let manual = self.design.mode == DesignMode::Manual;
        ui.add_enabled_ui(!manual, |ui| {
            ui.horizontal(|ui| {
                ui.label("Length:");
                let r = ui.add(
                    egui::DragValue::new(&mut self.design.target_length_inches)
                        .range(1.0..=36.0)
                        .speed(0.25)
                        .suffix(" in"),
                );
                if r.changed() {
                    actions.push(Action::SettingsChanged);
                }
                ui.menu_button("▾", |ui| {
                    for (name, inches) in LENGTH_PRESETS {
                        if ui.button(format!("{name}  ({inches} in)")).clicked() {
                            actions.push(Action::SetLength(inches));
                            ui.close_menu();
                        }
                    }
                })
                .response
                .on_hover_text("Common necklace and bracelet lengths");
            })
        });
        egui::Grid::new("adjust").show(ui, |ui| {
            let mode = self.design.mode;
            for (side, label, value, enabled) in [
                (Side::Left, "Left", self.design.left_adjust, true),
                (
                    Side::Right,
                    "Right",
                    self.design.right_adjust,
                    mode != DesignMode::OnePatternLinear,
                ),
                (
                    Side::Bottom,
                    "Bottom",
                    self.design.bottom_adjust,
                    mode == DesignMode::TwoPattern,
                ),
            ] {
                let enabled = enabled && !manual;
                ui.add_enabled(enabled, egui::Label::new(label));
                if ui.add_enabled(enabled, colour_button("- Sub", DISPLAY_GREEN)).clicked() {
                    actions.push(Action::Adjust(side, -1));
                }
                if ui.add_enabled(enabled, colour_button("+ Add", DISPLAY_GREEN)).clicked() {
                    actions.push(Action::Adjust(side, 1));
                }
                ui.add_enabled(enabled, egui::Label::new(format!("{value:+}")));
                ui.end_row();
            }
        });
        ui.checkbox(&mut self.settings.auto_refresh, "Auto Refresh");
        ui.checkbox(&mut self.settings.show_grid, "Show Grid");
        ui.checkbox(&mut self.settings.materials_on_picture, "Material List on Picture");
        if ui.checkbox(&mut self.design.use_clasp, "Add Clasp").changed() {
            actions.push(Action::OptionsChanged);
        }
        let has_pendant = self.design.pendant.is_some();
        if ui
            .add_enabled(
                has_pendant,
                egui::Checkbox::new(&mut self.design.use_pendant, "Show Pendant"),
            )
            .on_disabled_hover_text("Choose a pendant on the Pendants tab first")
            .changed()
        {
            actions.push(Action::OptionsChanged);
        }
        if ui
            .add_sized([200.0, 24.0], colour_button("Draw Design", DISPLAY_GREEN))
            .clicked()
        {
            actions.push(Action::Draw);
        }
        ui.add_space(8.0);

        ui.label(RichText::new("Automatic Designs").strong());
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.settings.auto_symmetrical, false, "Random");
            ui.radio_value(&mut self.settings.auto_symmetrical, true, "Symmetrical");
        });
        ui.horizontal(|ui| {
            ui.label("Colours");
            let current = ColourScheme::from_key(&self.settings.auto_colours).unwrap_or_default();
            egui::ComboBox::from_id_salt("colour_scheme")
                .selected_text(current.label())
                .show_ui(ui, |ui| {
                    for scheme in ColourScheme::ALL {
                        if ui.selectable_label(current == scheme, scheme.label()).clicked() {
                            self.settings.auto_colours = scheme.key().to_string();
                        }
                    }
                })
                .response
                .on_hover_text("How automatic designs pick bead colours");
        });
        ui.horizontal(|ui| {
            ui.label("Min");
            ui.add(egui::DragValue::new(&mut self.settings.auto_min_beads).range(1..=12));
            ui.label("Max");
            ui.add(egui::DragValue::new(&mut self.settings.auto_max_beads).range(1..=12));
        });
        if ui
            .add_sized([200.0, 24.0], colour_button("Automatic Pattern", AUTO_GOLD))
            .on_hover_text("Fill the pattern being edited (see \"Editing\") with an automatic pattern")
            .clicked()
        {
            actions.push(Action::AutoPattern);
        }
        let label = if self.slide_show {
            "Stop Slide Show"
        } else {
            "Slide Show of Designs"
        };
        if ui
            .add_sized([200.0, 24.0], colour_button(label, AUTO_GOLD))
            .on_hover_text("A new automatic design every 3 seconds")
            .clicked()
        {
            self.slide_show = !self.slide_show;
            self.next_slide_at = 0.0;
        }
        ui.add_space(8.0);
        if ui
            .add_sized([200.0, 24.0], colour_button("Bookmark", FILE_TAN))
            .on_hover_text("Quick save into the Bookmarks folder with an automatic name (Ctrl+B)")
            .clicked()
        {
            actions.push(Action::QuickBookmark);
        }
        if ui
            .add_sized([200.0, 24.0], colour_button("Open…", FILE_TAN))
            .on_hover_text("Open a saved design or a 2013 bookmark (Ctrl+O)")
            .clicked()
        {
            actions.push(Action::Open);
        }
        if ui
            .add_sized([200.0, 24.0], colour_button("Save Image", FILE_TAN))
            .clicked()
        {
            actions.push(Action::SaveImage);
        }
        if ui.add_sized([200.0, 24.0], colour_button("Quit", FILE_TAN)).clicked() {
            actions.push(Action::Quit);
        }
    }

    fn options_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ctx = ui.ctx().clone();
        ui.columns(3, |cols| {
            // ---- Clasp ----
            let ui = &mut cols[0];
            ui.heading("Clasp");
            if ui.checkbox(&mut self.design.use_clasp, "Add clasp to design").changed() {
                actions.push(Action::OptionsChanged);
            }
            if self.clasps.is_empty() {
                ui.label(
                    "No clasps found. Set the Clasps folder on the \"Bead & Clasp Folders\" tab.\n\
                          Clasps are pictures named Name_both.png (with optional Name_left.png and Name_right.png).",
                );
            }
            egui::ScrollArea::vertical()
                .id_salt("clasp_list")
                .max_height(260.0)
                .show(ui, |ui| {
                    let mut last_folder = None;
                    for (i, c) in self.clasps.iter().enumerate() {
                        if last_folder != Some(&c.folder) {
                            ui.label(RichText::new(&c.folder).strong());
                            last_folder = Some(&c.folder);
                        }
                        if ui
                            .selectable_label(self.design.clasp == Some(i), format!("   {}", c.name))
                            .clicked()
                        {
                            self.design.clasp = Some(i);
                            actions.push(Action::OptionsChanged);
                        }
                    }
                });
            if let Some(c) = self.design.clasp.and_then(|i| self.clasps.get(i)) {
                ui.separator();
                for (label, img) in [
                    ("Circular view", Some(&c.both)),
                    ("Linear left", c.left.as_ref()),
                    ("Linear right", c.right.as_ref()),
                ] {
                    let Some(img) = img else {
                        ui.label(format!("{label}: (no picture)"));
                        continue;
                    };
                    ui.label(format!("{label}: {} × {} px", img.width_px, img.height_px));
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(200.0, 80.0), Sense::hover());
                    if let Some(t) = img.path.as_deref().and_then(|p| self.images.get(&ctx, p)) {
                        paint_thumb(ui.painter(), t.texture.id(), img.width_px, img.height_px, rect, false);
                    }
                }
            }

            // ---- Crimp ----
            let ui = &mut cols[1];
            ui.heading("Crimp Beads");
            ui.horizontal(|ui| {
                ui.label("Crimp beads at each end of the strand:");
                for n in 0..=2u32 {
                    if ui
                        .radio_value(&mut self.design.crimps_per_end, n, n.to_string())
                        .on_hover_text(match n {
                            0 => "No crimp beads",
                            1 => "One crimp bead next to each half of the clasp",
                            _ => "Two crimp beads next to each half of the clasp (stronger)",
                        })
                        .changed()
                    {
                        actions.push(Action::OptionsChanged);
                    }
                }
            });
            let per_end = self.design.crimps_per_end;
            ui.label(format!(
                "{} crimp bead{} per end = {} in the necklace",
                per_end,
                if per_end == 1 { "" } else { "s" },
                per_end * 2
            ));
            if self.crimps.is_empty() {
                ui.label("No crimps found. Set the Crimps folder on the \"Bead & Clasp Folders\" tab.");
            }
            egui::ScrollArea::vertical()
                .id_salt("crimp_list")
                .max_height(260.0)
                .show(ui, |ui| {
                    for (i, c) in self.crimps.all().iter().enumerate() {
                        if ui
                            .selectable_label(self.design.crimp == Some(i), c.name.as_str())
                            .clicked()
                        {
                            self.design.crimp = Some(i);
                            actions.push(Action::OptionsChanged);
                        }
                    }
                });
            if let Some(c) = self.design.crimp.and_then(|i| self.crimps.get(i)) {
                ui.separator();
                ui.label(format!(
                    "{} × {} px  ({:.1} × {:.1} mm), shown enlarged:",
                    c.width_px,
                    c.height_px,
                    catalog::px_to_mm(c.width_px as f64),
                    catalog::px_to_mm(c.height_px as f64)
                ));
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(80.0), Sense::hover());
                ui.painter().rect_filled(rect, 4.0, Color32::WHITE);
                if let Some(t) = c.image_path.as_deref().and_then(|p| self.images.get(&ctx, p)) {
                    paint_thumb(
                        ui.painter(),
                        t.texture.id(),
                        c.width_px,
                        c.height_px,
                        rect.shrink(8.0),
                        false,
                    );
                }
            }

            // ---- Background ----
            let ui = &mut cols[2];
            ui.heading("Design Background");
            for choice in Background::CHOICES {
                if ui
                    .radio_value(&mut self.settings.background, choice, choice.label())
                    .changed()
                {
                    actions.push(Action::OptionsChanged);
                }
            }
            ui.horizontal(|ui| {
                let mut rgb = self.settings.background.rgb();
                let is_custom = matches!(self.settings.background, Background::Custom(_));
                if ui.radio(is_custom, "Custom:").clicked() && !is_custom {
                    self.settings.background = Background::Custom(rgb);
                    actions.push(Action::OptionsChanged);
                }
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    self.settings.background = Background::Custom(rgb);
                    actions.push(Action::OptionsChanged);
                }
            });

            // ---- Screen size ----
            ui.add_space(12.0);
            ui.heading("Screen Size");
            let mut scale = self.settings.screen_scale;
            let shown = if scale == 0 {
                "Fit to screen".to_string()
            } else {
                format!("{scale}%")
            };
            egui::ComboBox::from_id_salt("screen_scale")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut scale, 0, "Fit to screen");
                    for p in [60, 70, 80, 90, 100, 110, 125, 150] {
                        ui.selectable_value(&mut scale, p, format!("{p}%"));
                    }
                });
            if scale != self.settings.screen_scale {
                self.settings.screen_scale = scale;
                self.save_settings();
            }
            ui.label(
                RichText::new(
                    "Fit to screen makes everything smaller on tablets and small laptops; \
                     on phones the page also scrolls.",
                )
                .small()
                .weak(),
            );
        });
    }

    fn folders_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        ui.heading("Folders");
        ui.label("Bead pictures are read from the Beads folder and all its sub-folders.");
        ui.label(
            "Choosing a Main Folder fills in every folder below that it contains (Beads, Clasps, Crimps, Pendants, \
             Bookmarks, Images, AutomaticDesigns). You can still change any of them on its own.",
        );
        ui.add_space(6.0);
        egui::Grid::new("folders")
            .num_columns(3)
            .spacing([12.0, 8.0])
            .striped(true)
            .show(ui, |ui| {
                for (kind, label) in FOLDERS {
                    ui.label(RichText::new(label).strong());
                    let path = self.folder_mut(kind).clone();
                    let exists = !path.is_empty() && platform::is_dir(Path::new(&path));
                    let shown = if path.is_empty() {
                        "(not chosen)".to_string()
                    } else {
                        path
                    };
                    ui.label(if exists {
                        RichText::new(shown)
                    } else {
                        RichText::new(shown).color(Color32::from_rgb(180, 60, 40))
                    });
                    if ui.add(colour_button("Choose…", FILE_TAN)).clicked() {
                        actions.push(Action::ChooseFolder(kind));
                    }
                    ui.end_row();
                }
            });
        ui.add_space(10.0);
        ui.label(format!(
            "Found: {} beads in {} folders, {} clasps, {} crimps, {} pendants.",
            self.catalog.len(),
            self.bead_subfolders.len(),
            self.clasps.len(),
            self.crimps.len(),
            self.pendants.len()
        ));
        ui.add_space(10.0);
        ui.label(format!("Settings are saved in: {}", self.settings_path.display()));
        ui.label(
            "Tip: put a BunchABeads.ini next to BunchABeads.exe to keep the settings with the program (portable mode).",
        );
    }

    /// Linear Design: the straight strand, with magnify and scroll bars.
    fn linear_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        const MIN_ZOOM: f64 = 100.0;
        const MAX_ZOOM: f64 = 2500.0;
        const SCROLLBAR: f32 = 16.0;
        let avail_w = (ui.available_width() - SCROLLBAR).max(100.0);

        ui.horizontal(|ui| {
            ui.label("Magnify:");
            if ui
                .add(colour_button(" − ", DISPLAY_GREEN))
                .on_hover_text("Zoom out")
                .clicked()
            {
                self.linear_zoom /= 1.25;
            }
            ui.add(
                egui::DragValue::new(&mut self.linear_zoom)
                    .range(MIN_ZOOM..=MAX_ZOOM)
                    .speed(5.0)
                    .suffix(" %"),
            );
            if ui
                .add(colour_button(" + ", DISPLAY_GREEN))
                .on_hover_text("Zoom in")
                .clicked()
            {
                self.linear_zoom *= 1.25;
            }
            if ui
                .add(colour_button("Fit", DISPLAY_GREEN))
                .on_hover_text("Whole strand fits the window")
                .clicked()
            {
                self.linear_zoom = MIN_ZOOM;
            }
            if ui
                .add(colour_button("Actual Size", DISPLAY_GREEN))
                .on_hover_text("Bead pictures at their full 300 dpi size")
                .clicked()
            {
                let (min_x, max_x) = self.linear.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                    (lo.min(p.cx - p.width / 2.0), hi.max(p.cx + p.width / 2.0))
                });
                if max_x > min_x {
                    self.linear_zoom = 100.0 * (max_x - min_x + 40.0) / avail_w as f64;
                }
            }
            if ui.add(colour_button("Save Image", FILE_TAN)).clicked() {
                actions.push(Action::SaveImage);
            }
            if ui.add(colour_button("Print / PDF", FILE_TAN)).clicked() {
                actions.push(Action::PrintPdf);
            }
            ui.label("Tip: Ctrl + mouse wheel also zooms. Drag the picture or use the scroll bars to move along it.");
        });
        self.linear_zoom = self.linear_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        ui.separator();

        let avail_h = (ui.available_height() - SCROLLBAR).max(100.0);
        let width = avail_w * (self.linear_zoom / 100.0) as f32;
        let height = (width * Fit::aspect(&self.linear) as f32 + 20.0).max(avail_h);
        let (grid, bg) = (self.settings.show_grid, self.settings.background);
        let response = egui::ScrollArea::both()
            .id_salt("linear_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                design_canvas_sized(
                    ui,
                    Vec2::new(width, height),
                    &mut self.images,
                    &parts!(self),
                    &self.linear,
                    grid,
                    bg,
                    None,
                )
            })
            .inner;
        if response.hovered() {
            let z = ui.input(|i| i.zoom_delta()) as f64;
            if z != 1.0 {
                self.linear_zoom = (self.linear_zoom * z).clamp(MIN_ZOOM, MAX_ZOOM);
            }
        }
    }

    /// Edit Patterns: the manual design, built from patterns 1-5 and single beads.
    fn edit_patterns_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.edit_tool = EditTool::None;
        }
        let tool = self.edit_tool;

        if self.design.mode != DesignMode::Manual {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(
                        "The Main tab is showing a pattern design. Changes here switch it to the Manual Edit design.",
                    )
                    .color(Color32::from_rgb(160, 80, 20)),
                );
                if ui
                    .add(colour_button("Show Manual Edit Design", DISPLAY_GREEN))
                    .clicked()
                {
                    actions.push(Action::UseManual);
                }
            });
        }

        // ---- start from / whole-design buttons ----
        ui.horizontal_wrapped(|ui| {
            ui.label("Start from the Main design as:");
            egui::ComboBox::from_id_salt("copy_from")
                .selected_text(match self.copy_from_mode {
                    DesignMode::OnePatternMirrored => "1 Pattern - Mirrored",
                    DesignMode::TwoPattern => "2 Patterns",
                    _ => "1 Pattern - Linear",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.copy_from_mode,
                        DesignMode::OnePatternLinear,
                        "1 Pattern - Linear",
                    );
                    ui.selectable_value(
                        &mut self.copy_from_mode,
                        DesignMode::OnePatternMirrored,
                        "1 Pattern - Mirrored",
                    );
                    ui.selectable_value(&mut self.copy_from_mode, DesignMode::TwoPattern, "2 Patterns");
                });
            if ui
                .add(colour_button("Copy Main Design", PATTERN_BLUE))
                .on_hover_text("Replace the manual design with the Main design (same length and Add/Sub settings)")
                .clicked()
            {
                actions.push(Action::ManCopyMain);
            }
            if ui
                .add(colour_button("Auto Generate 5 Patterns", AUTO_GOLD))
                .on_hover_text("Fill patterns 1-5 with automatic patterns (Ctrl+Z undoes it)")
                .clicked()
            {
                actions.push(Action::ManAuto5);
            }
            if ui
                .add(colour_button("Split ALL Patterns Apart", PATTERN_BLUE))
                .on_hover_text("Turn every pattern in the design into single beads")
                .clicked()
            {
                actions.push(Action::ManSplitAll);
            }
            if ui.add(colour_button("Clear Design", PATTERN_BLUE)).clicked() {
                actions.push(Action::ClearManual);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Add and insert patterns:");
            ui.radio_value(&mut self.edit_mirrored, false, "Linear (as shown)");
            ui.radio_value(&mut self.edit_mirrored, true, "Mirrored (reversed)");
        });
        ui.separator();

        // ---- patterns 1-5 and the chosen bead ----
        let tool_button = |ui: &mut egui::Ui, label: &str, this: EditTool, tip: &str, actions: &mut Vec<Action>| {
            let on = tool == this;
            let fill = if on { SELECTED_GOLD } else { PATTERN_BLUE };
            if ui
                .add(colour_button(label, fill).selected(on))
                .on_hover_text(tip)
                .clicked()
            {
                actions.push(Action::ManTool(this));
            }
        };
        egui::Grid::new("manual_patterns").spacing([8.0, 4.0]).show(ui, |ui| {
            for p in 0..MAX_PATTERNS {
                ui.label(
                    RichText::new(format!("Pattern {}", p + 1))
                        .strong()
                        .color(PATTERN_COLOURS[p]),
                );
                let beads = self.design.patterns[p].beads();
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(300.0, 26.0), Sense::click());
                let fill = if p == self.current_pat {
                    Color32::from_rgb(225, 240, 255)
                } else {
                    Color32::WHITE
                };
                ui.painter().rect_filled(rect, 3.0, fill);
                ui.painter().rect_stroke(
                    rect,
                    3.0,
                    Stroke::new(1.5_f32, PATTERN_COLOURS[p]),
                    egui::StrokeKind::Inside,
                );
                let mut x = rect.left() + 3.0;
                for b in &beads {
                    let Some(info) = self.catalog.get(*b) else { continue };
                    let Some(img) = info.image_path.as_deref().and_then(|path| self.images.get(&ctx, path)) else {
                        continue;
                    };
                    let h = rect.height() - 6.0;
                    let w = h * info.width_px as f32 / info.height_px.max(1) as f32;
                    if x + w > rect.right() {
                        break;
                    }
                    let r = Rect::from_min_size(Pos2::new(x, rect.top() + 3.0), Vec2::new(w, h));
                    ui.painter().image(img.texture.id(), r, full_uv(), Color32::WHITE);
                    x += w + 1.0;
                }
                if beads.is_empty() {
                    ui.painter().text(
                        rect.left_center() + Vec2::new(6.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "(empty: click to choose beads on the Main tab)",
                        egui::FontId::proportional(12.0),
                        Color32::GRAY,
                    );
                }
                if resp
                    .on_hover_text(format!(
                        "Click to select Pattern {} (its beads are changed on the Main tab)",
                        p + 1
                    ))
                    .clicked()
                {
                    actions.push(Action::GoEditPattern(p));
                }
                ui.label(format!("× {}", self.design.manual.count_pattern(p)));
                if ui
                    .add(colour_button("+ Add", PATTERN_BLUE))
                    .on_hover_text("Add to the end of the design")
                    .clicked()
                {
                    actions.push(Action::ManAddPattern(p));
                }
                if ui
                    .add(colour_button("− Sub", PATTERN_BLUE))
                    .on_hover_text("Remove its last use")
                    .clicked()
                {
                    actions.push(Action::ManRemovePattern(p));
                }
                tool_button(
                    ui,
                    "Insert",
                    EditTool::InsertPattern(p),
                    "Then click a gap in the design",
                    actions,
                );
                tool_button(
                    ui,
                    "Replace",
                    EditTool::ReplacePattern(p),
                    "Then click an item in the design",
                    actions,
                );
                ui.end_row();
            }
            // The bead chosen in the bead list (Main tab).
            ui.label(RichText::new("Bead").strong());
            let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, 26.0), Sense::hover());
            ui.painter().rect_filled(rect, 3.0, Color32::WHITE);
            match self.list_selection.and_then(|b| self.catalog.get(b)) {
                Some(info) => {
                    let h = rect.height() - 6.0;
                    let w = h * info.width_px as f32 / info.height_px.max(1) as f32;
                    if let Some(img) = info.image_path.as_deref().and_then(|path| self.images.get(&ctx, path)) {
                        let r = Rect::from_min_size(rect.left_top() + Vec2::new(3.0, 3.0), Vec2::new(w, h));
                        ui.painter().image(img.texture.id(), r, full_uv(), Color32::WHITE);
                    }
                    ui.painter().text(
                        rect.left_center() + Vec2::new(w + 10.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        &info.name,
                        egui::FontId::proportional(13.0),
                        Color32::DARK_GRAY,
                    );
                }
                None => {
                    ui.painter().text(
                        rect.left_center() + Vec2::new(6.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        "(choose a bead in the list on the Main tab)",
                        egui::FontId::proportional(12.0),
                        Color32::GRAY,
                    );
                }
            }
            ui.label("");
            if ui
                .add(colour_button("+ Add", PATTERN_BLUE))
                .on_hover_text("Add this bead to the end")
                .clicked()
            {
                actions.push(Action::ManAddBead);
            }
            ui.label("");
            tool_button(
                ui,
                "Insert",
                EditTool::InsertBead,
                "Then click a gap in the design",
                actions,
            );
            tool_button(
                ui,
                "Replace",
                EditTool::ReplaceBead,
                "Then click an item in the design",
                actions,
            );
            ui.end_row();
        });
        ui.horizontal(|ui| {
            tool_button(
                ui,
                "Delete",
                EditTool::Delete,
                "Then click items in the design to delete them",
                actions,
            );
            tool_button(
                ui,
                "Split a Pattern Apart",
                EditTool::Split,
                "Then click a pattern in the design",
                actions,
            );
            let hint = match tool {
                EditTool::None => "Right-click an item for more choices (move, flip, delete, split).".to_string(),
                EditTool::InsertPattern(p) => format!("Click a gap (green line) to insert Pattern {}.", p + 1),
                EditTool::InsertBead => "Click a gap (green line) to insert the bead.".into(),
                EditTool::ReplacePattern(p) => format!("Click an item to replace it with Pattern {}.", p + 1),
                EditTool::ReplaceBead => "Click an item to replace it with the bead.".into(),
                EditTool::Delete => "Click items to delete them.".into(),
                EditTool::Split => "Click a pattern to split it into single beads.".into(),
            };
            ui.label(RichText::new(hint).italics());
            if tool != EditTool::None && ui.button("Done (Esc)").clicked() {
                actions.push(Action::ManTool(EditTool::None));
            }
        });
        ui.separator();

        // ---- the design as a row of item blocks, with gaps for inserting ----
        let mut preview = self.design.clone();
        preview.mode = DesignMode::Manual;
        let strand = build_strand(&preview, &self.catalog);
        let parts = parts!(self);
        ui.label(format!(
            "Design: {} items, {} beads, {:.2} in",
            preview.manual.len(),
            strand.len(),
            if strand.is_empty() {
                0.0
            } else {
                length_inches(&strand, &preview, &parts)
            }
        ));
        let inserting = matches!(tool, EditTool::InsertPattern(_) | EditTool::InsertBead);
        let item_tool = matches!(
            tool,
            EditTool::ReplacePattern(_) | EditTool::ReplaceBead | EditTool::Delete | EditTool::Split
        );
        let patterns = self.design.patterns;
        egui::ScrollArea::vertical()
            .id_salt("manual_items")
            .max_height(170.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                ui.horizontal_wrapped(|ui| {
                    let n = self.design.manual.len();
                    if n == 0 {
                        ui.label("No items yet: use + Add, or Copy Main Design.");
                    }
                    for i in 0..=n {
                        // Gap before item i (and one at the very end).
                        let (gap, gap_resp) = ui.allocate_exact_size(Vec2::new(9.0, BLOCK_H), Sense::click());
                        let colour = if inserting && gap_resp.hovered() {
                            Color32::from_rgb(0, 170, 0)
                        } else if inserting {
                            Color32::from_rgb(120, 200, 120)
                        } else {
                            Color32::from_gray(215)
                        };
                        let width = if inserting { 3.0_f32 } else { 1.0_f32 };
                        ui.painter()
                            .line_segment([gap.center_top(), gap.center_bottom()], Stroke::new(width, colour));
                        if inserting && gap_resp.clicked() {
                            actions.push(Action::ManClickGap(i));
                        }
                        if i == n {
                            break;
                        }

                        // Item block: its beads drawn side by side.
                        let item = self.design.manual.items[i];
                        let beads = item.beads(&patterns);
                        let width: f32 = beads
                            .iter()
                            .map(|&b| (self.catalog.width_of(b) as f32 * BLOCK_SCALE).max(4.0))
                            .sum::<f32>()
                            .max(16.0)
                            + 6.0;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, BLOCK_H), Sense::click());
                        let (border, label) = match item {
                            ManualItem::Pattern { pattern, mirrored } => (
                                PATTERN_COLOURS[pattern.min(MAX_PATTERNS - 1)],
                                format!("{}{}", pattern + 1, if mirrored { "m" } else { "" }),
                            ),
                            ManualItem::Bead(_) => (Color32::from_gray(150), String::new()),
                        };
                        let hot = item_tool && resp.hovered();
                        ui.painter()
                            .rect_filled(rect, 3.0, if hot { SELECTED_GOLD } else { Color32::WHITE });
                        ui.painter().rect_stroke(
                            rect,
                            3.0,
                            Stroke::new(if hot { 3.0_f32 } else { 1.5_f32 }, border),
                            egui::StrokeKind::Inside,
                        );
                        let mut x = rect.left() + 3.0;
                        for &b in &beads {
                            let w = (self.catalog.width_of(b) as f32 * BLOCK_SCALE).max(4.0);
                            if let Some(info) = self.catalog.get(b) {
                                let h = (info.height_px as f32 * BLOCK_SCALE).min(BLOCK_H - 12.0);
                                let w_img = info.width_px as f32 * BLOCK_SCALE * h
                                    / (info.height_px as f32 * BLOCK_SCALE).max(1.0);
                                let r = Rect::from_center_size(
                                    Pos2::new(x + w / 2.0, rect.center().y - 3.0),
                                    Vec2::new(w_img.min(w + 4.0), h),
                                );
                                if let Some(img) =
                                    info.image_path.as_deref().and_then(|path| self.images.get(&ctx, path))
                                {
                                    ui.painter().image(img.texture.id(), r, full_uv(), Color32::WHITE);
                                }
                            }
                            x += w;
                        }
                        if !label.is_empty() {
                            ui.painter().text(
                                rect.right_bottom() + Vec2::new(-3.0, -1.0),
                                egui::Align2::RIGHT_BOTTOM,
                                &label,
                                egui::FontId::proportional(10.0),
                                border,
                            );
                        }
                        let tip = match item {
                            ManualItem::Pattern { pattern, mirrored } => format!(
                                "Pattern {}{} ({} beads)",
                                pattern + 1,
                                if mirrored { ", mirrored" } else { "" },
                                beads.len()
                            ),
                            ManualItem::Bead(b) => self.catalog.get(b).map(|i| i.name.clone()).unwrap_or_default(),
                        };
                        let resp = resp.on_hover_text(tip);
                        if item_tool && resp.clicked() {
                            actions.push(Action::ManClickItem(i));
                        }
                        let is_pattern = matches!(item, ManualItem::Pattern { .. });
                        resp.context_menu(|ui| {
                            let mut choice = |ui: &mut egui::Ui, label: &str, a: Action| {
                                if ui.button(label).clicked() {
                                    actions.push(a);
                                    ui.close_menu();
                                }
                            };
                            choice(ui, "◀ Move Left", Action::ManMove(i, true));
                            choice(ui, "Move Right ▶", Action::ManMove(i, false));
                            if is_pattern {
                                choice(ui, "Flip (Linear ↔ Mirrored)", Action::ManFlip(i));
                                choice(ui, "Split Apart", Action::ManSplit(i));
                            }
                            choice(ui, "Delete", Action::ManDelete(i));
                        });
                    }
                });
            });
        ui.separator();

        // ---- the result ----
        let placed = layout_circular(&strand, &preview, &parts);
        let (grid, bg) = (self.settings.show_grid, self.settings.background);
        design_canvas(ui, &mut self.images, &parts, &placed, grid, bg);
    }

    /// The current design laid out for the Arc tab (Hanging or 2013 Arc view).
    fn arc_layout(&self) -> Vec<Placed> {
        let strand = build_strand(&self.design, &self.catalog);
        let parts = parts!(self);
        if self.settings.arc_hanging {
            layout_hanging(
                &strand,
                &self.design,
                &parts,
                self.settings.hand_left,
                self.settings.hand_right,
            )
        } else {
            layout_arc(&strand, &self.design, &parts, self.settings.arc_angle)
        }
    }

    /// Inventory: how many of each part you have and what one costs.
    fn inventory_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // How many of each part this design uses (by name).
        let mut in_design: std::collections::HashMap<String, usize> = self
            .cost_lines
            .iter()
            .map(|l| (inventory::base_name(&l.name).to_lowercase(), l.needed))
            .collect();
        // Wire Links supplies (wire by the inch, jump rings, head pins, ear wires).
        let wire_items: Vec<(usize, String)> = self
            .wire
            .report(&parts!(self), self.design.clasp)
            .items
            .into_iter()
            .filter(|(_, n)| self.catalog.find_by_name(n).is_none() && !n.ends_with(" (clasp)"))
            .collect();
        for (count, name) in &wire_items {
            in_design.entry(name.to_lowercase()).or_insert(*count);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Find:");
            ui.text_edit_singleline(&mut self.inventory_filter);
            ui.checkbox(&mut self.inventory_only_design, "Only parts in this design");
            ui.label("Currency:");
            if ui
                .add(egui::TextEdit::singleline(&mut self.settings.currency).desired_width(30.0))
                .lost_focus()
            {
                self.save_settings();
                self.draw_design();
            }
            if ui
                .add(colour_button("Export Shopping List…", FILE_TAN))
                .on_hover_text("What to buy for this design, as a spreadsheet (CSV) file")
                .clicked()
            {
                let csv = inventory::shopping_list_csv(&self.cost_lines);
                if let Some(path) = platform::save_file("Shopping list.csv", Filter("CSV spreadsheet", &["csv"]), None)
                {
                    self.status = match platform::write(&path, csv) {
                        Ok(()) => format!("Saved {}", path.display()),
                        Err(e) => format!("Could not save {}: {e}", path.display()),
                    };
                }
            }
        });
        ui.label(
            RichText::new(format!(
                "Saved automatically to {}. It's a CSV file, so it also opens in a spreadsheet.",
                self.inventory_path.display()
            ))
            .small(),
        );
        ui.separator();

        // Every part by name: beads, clasps, crimps, pendants.
        let mut rows: Vec<(String, &'static str, Option<PathBuf>, Option<[u8; 3]>)> = Vec::new();
        for (i, b) in self.catalog.all().iter().enumerate() {
            let rgb = self.colours.get(i).copied().flatten().map(|c| c.rgb);
            rows.push((b.name.clone(), "Bead", b.image_path.clone(), rgb));
        }
        for c in &self.clasps {
            rows.push((c.name.clone(), "Clasp", c.both.path.clone(), None));
        }
        for c in self.crimps.all() {
            rows.push((c.name.clone(), "Crimp", c.image_path.clone(), None));
        }
        for p in self.pendants.all() {
            if !rows.iter().any(|r| r.0 == p.name) {
                rows.push((p.name.clone(), "Pendant", p.image_path.clone(), None));
            }
        }
        for (_, name) in &wire_items {
            rows.push((name.clone(), "Wire", None, None));
        }
        let filter = self.inventory_filter.to_lowercase();
        let only_design = self.inventory_only_design;
        rows.retain(|r| {
            (filter.is_empty() || r.0.to_lowercase().contains(&filter))
                && (!only_design || in_design.contains_key(&r.0.to_lowercase()))
        });

        ui.horizontal(|ui| {
            let columns: [(&str, f32); 7] = [
                ("", 28.0),
                ("Name", 260.0),
                ("Kind", 60.0),
                ("In design", 70.0),
                ("Have", 80.0),
                ("Price each", 90.0),
                ("To buy", 60.0),
            ];
            for (text, w) in columns {
                ui.add_sized([w, 18.0], egui::Label::new(RichText::new(text).strong()));
            }
        });
        let cur = self.settings.currency.clone();
        let mut changed = false;
        let row_h = 26.0;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, row_h, rows.len(), |ui, range| {
                for (name, kind, path, rgb) in &rows[range] {
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::hover());
                        if let Some(img) = path.as_deref().and_then(|p| self.images.get(&ctx, p)) {
                            let size = img.texture.size_vec2();
                            let s = (rect.height() / size.y).min(rect.width() / size.x);
                            ui.painter().image(
                                img.texture.id(),
                                Rect::from_center_size(rect.center(), size * s),
                                full_uv(),
                                Color32::WHITE,
                            );
                        } else if let Some(c) = rgb {
                            ui.painter()
                                .rect_filled(rect.shrink(4.0), 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                        }
                        ui.add_sized([260.0, 20.0], egui::Label::new(name.as_str()).truncate());
                        ui.add_sized([60.0, 20.0], egui::Label::new(*kind));
                        let used = in_design.get(&name.to_lowercase()).copied().unwrap_or(0);
                        let used_text = if used > 0 { used.to_string() } else { String::new() };
                        ui.add_sized([70.0, 20.0], egui::Label::new(used_text));
                        let mut stock: Stock = self.inventory.get(name);
                        let a = ui.add_sized([80.0, 20.0], egui::DragValue::new(&mut stock.on_hand).range(0..=99_999));
                        let b = ui.add_sized(
                            [90.0, 20.0],
                            egui::DragValue::new(&mut stock.price_each)
                                .range(0.0..=99_999.0)
                                .speed(0.01)
                                .fixed_decimals(2)
                                .prefix(cur.as_str()),
                        );
                        if a.changed() || b.changed() {
                            self.inventory.set(name, stock);
                            changed = true;
                        }
                        let buy = used.saturating_sub(stock.on_hand as usize);
                        let text = if buy > 0 {
                            RichText::new(buy.to_string()).color(Color32::from_rgb(190, 60, 30))
                        } else {
                            RichText::new("")
                        };
                        ui.add_sized([60.0, 20.0], egui::Label::new(text));
                    });
                }
            });
        if changed {
            self.save_inventory();
            self.draw_design();
        }
    }

    /// Arc Design: the necklace held up by its clasp ends.
    fn arc_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ctx = ui.ctx().clone();
        let mut fit_now = false;
        ui.horizontal_wrapped(|ui| {
            self.show_choice(ui);
            ui.separator();
            let mut changed = ui
                .radio_value(&mut self.settings.arc_hanging, true, "Hanging (drag the hands)")
                .on_hover_text("The necklace drapes between two hands like a real chain")
                .changed();
            changed |= ui
                .radio_value(&mut self.settings.arc_hanging, false, "Arc (2013 style)")
                .on_hover_text("The necklace follows part of a circle")
                .changed();
            ui.separator();
            if self.settings.arc_hanging {
                if ui.add(colour_button("Reset Hands", DISPLAY_GREEN)).clicked() {
                    self.settings.hand_left = beads_core::settings::DEFAULT_HAND_LEFT;
                    self.settings.hand_right = beads_core::settings::DEFAULT_HAND_RIGHT;
                    self.hang_zoom = 1.0;
                    self.hang_center = None;
                    changed = true;
                }
                ui.separator();
                ui.label("Magnify:");
                if ui
                    .add(colour_button(" − ", DISPLAY_GREEN))
                    .on_hover_text("Zoom out")
                    .clicked()
                {
                    self.hang_zoom /= 1.25;
                }
                let mut percent = self.hang_zoom * 100.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut percent)
                            .range(20.0..=500.0)
                            .speed(2.0)
                            .suffix(" %"),
                    )
                    .changed()
                {
                    self.hang_zoom = percent / 100.0;
                }
                if ui
                    .add(colour_button(" + ", DISPLAY_GREEN))
                    .on_hover_text("Zoom in")
                    .clicked()
                {
                    self.hang_zoom *= 1.25;
                }
                if ui
                    .add(colour_button("Fit", DISPLAY_GREEN))
                    .on_hover_text("Fit the necklace as it hangs now into the window")
                    .clicked()
                {
                    fit_now = true;
                }
                self.hang_zoom = self.hang_zoom.clamp(0.2, 5.0);
                ui.label(
                    RichText::new(
                        "Drag a hand to move it, drag the background to move the view, Ctrl + mouse wheel zooms.",
                    )
                    .italics(),
                );
            } else {
                ui.label("Angle:");
                if ui.add(colour_button("− 10°", DISPLAY_GREEN)).clicked() {
                    self.settings.arc_angle = (self.settings.arc_angle - 10.0).max(10.0);
                    changed = true;
                }
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut self.settings.arc_angle)
                            .range(10.0..=360.0)
                            .speed(1.0)
                            .suffix("°"),
                    )
                    .changed();
                if ui.add(colour_button("+ 10°", DISPLAY_GREEN)).clicked() {
                    self.settings.arc_angle = (self.settings.arc_angle + 10.0).min(360.0);
                    changed = true;
                }
                ui.label(RichText::new("Tip: drag left/right on the picture to change the angle.").italics());
            }
            ui.separator();
            if ui.add(colour_button("Save Image", FILE_TAN)).clicked() {
                actions.push(Action::SaveImage);
            }
            if changed {
                self.save_settings();
            }
        });
        ui.separator();

        let parts = parts!(self);
        // What's shown: the strung necklace, or the Wire Links chain (as wire
        // strokes and pieces). `total` is its length; `base` is how it hangs
        // from the hands in their starting places.
        let show_wire = self.settings.show_wire;
        if show_wire && self.wire.mode != WireMode::Chain {
            ui.label(
                "The Wire Links tab is set to earrings or hoops: pick Bracelet / Necklace there to see a chain here.",
            );
            return;
        }
        let (total, drawing, base) = if show_wire {
            let clasp = self.design.clasp;
            let seq = self.wire.build(&parts, clasp);
            let total = if seq.is_empty() {
                0.0
            } else {
                self.wire.length_px(&seq, &parts, clasp)
            };
            let drawing = self.wire_on_tab().unwrap_or_default();
            let base = self
                .wire
                .layout(
                    &parts,
                    clasp,
                    WireView::Held(
                        beads_core::settings::DEFAULT_HAND_LEFT,
                        beads_core::settings::DEFAULT_HAND_RIGHT,
                    ),
                )
                .bounds();
            (total, drawing, base)
        } else {
            let strand = build_strand(&self.design, &self.catalog);
            let total = open_length_px(&strand, &self.design, &parts);
            let drawing = WireDrawing {
                pieces: self.arc_layout(),
                ..WireDrawing::default()
            };
            let base = render::bounds(&layout_hanging(
                &strand,
                &self.design,
                &parts,
                beads_core::settings::DEFAULT_HAND_LEFT,
                beads_core::settings::DEFAULT_HAND_RIGHT,
            ));
            (total, drawing, base)
        };

        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = resp.rect;
        paint_background(&painter, area, self.settings.show_grid, self.settings.background);
        if drawing.is_empty() || total <= 0.0 {
            painter.text(
                area.left_top() + Vec2::splat(10.0),
                egui::Align2::LEFT_TOP,
                if show_wire {
                    "Add links on the Wire Links tab first."
                } else {
                    "Add beads to a pattern on the Main tab first."
                },
                egui::FontId::proportional(14.0),
                Color32::GRAY,
            );
            return;
        }

        if !self.settings.arc_hanging {
            let fit = drawing
                .bounds()
                .and_then(|b| Fit::for_box(b, area.width() as f64, area.height() as f64, 10.0));
            if let Some(fit) = fit {
                paint_drawing(&painter, area, &mut self.images, &parts, &drawing, fit, &ctx);
            }
            // Drag sideways to open or close the arc.
            if resp.dragged() {
                let dx = resp.drag_delta().x as f64;
                self.settings.arc_angle = (self.settings.arc_angle + dx * 0.4).clamp(10.0, 360.0);
            }
            if resp.drag_stopped() {
                self.save_settings();
            }
            if resp.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            return;
        }

        // Hanging: a steady view (it doesn't jump while a hand is dragged). At 100 %
        // it's sized to the necklace held by the hands in their starting places,
        // which matches the size of the 2013 arc view.
        let Some((bx0, by0, bx1, by1)) = base else { return };
        let (base_w, base_h) = ((bx1 - bx0) * 1.06, (by1 - by0) * 1.06);
        if fit_now {
            if let Some((x0, y0, x1, y1)) = drawing.bounds() {
                self.hang_center = Some(((x0 + x1) / 2.0 / total, (y0 + y1) / 2.0 / total));
                self.hang_zoom = (base_w / ((x1 - x0) * 1.06))
                    .min(base_h / ((y1 - y0) * 1.06))
                    .clamp(0.2, 5.0);
            }
        }
        // Ctrl + mouse wheel zooms.
        if resp.hovered() {
            let z = ctx.input(|i| i.zoom_delta()) as f64;
            if z != 1.0 {
                self.hang_zoom = (self.hang_zoom * z).clamp(0.2, 5.0);
            }
        }
        let (cx, cy) = self
            .hang_center
            .map(|c| (c.0 * total, c.1 * total))
            .unwrap_or(((bx0 + bx1) / 2.0, (by0 + by1) / 2.0));
        let (half_w, half_h) = (base_w / 2.0 / self.hang_zoom, base_h / 2.0 / self.hang_zoom);
        let view = (cx - half_w, cy - half_h, cx + half_w, cy + half_h);
        let Some(fit) = Fit::for_box(view, area.width() as f64, area.height() as f64, 10.0) else {
            return;
        };
        paint_drawing(&painter, area, &mut self.images, &parts, &drawing, fit, &ctx);

        let to_screen = |frac: (f64, f64)| {
            let (x, y) = fit.apply(frac.0 * total, frac.1 * total);
            area.min + Vec2::new(x as f32, y as f32)
        };
        let hands = [self.settings.hand_left, self.settings.hand_right];
        let pointer = resp.hover_pos();

        // Start dragging the hand nearest the pointer.
        if resp.drag_started() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let (best, dist) = (0..2)
                    .map(|i| (i, to_screen(hands[i]).distance(pos)))
                    .fold((0, f32::MAX), |acc, x| if x.1 < acc.1 { x } else { acc });
                self.arc_drag = (dist < 40.0).then_some(best);
                // Not on a hand: drag the background to move the view.
                self.arc_pan = self.arc_drag.is_none();
            }
        }
        if self.arc_pan && resp.dragged() {
            let d = resp.drag_delta();
            let (c0, c1) = self
                .hang_center
                .unwrap_or(((bx0 + bx1) / 2.0 / total, (by0 + by1) / 2.0 / total));
            self.hang_center = Some((c0 - d.x as f64 / fit.scale / total, c1 - d.y as f64 / fit.scale / total));
        }
        if let (Some(i), true) = (self.arc_drag, resp.dragged()) {
            if let Some(pos) = resp.interact_pointer_pos() {
                let (x, y) = fit.unapply((pos.x - area.min.x) as f64, (pos.y - area.min.y) as f64);
                let mut frac = ((x / total).clamp(-1.0, 1.0), (y / total).clamp(-1.0, 1.0));
                let other = hands[1 - i];
                // Keep the left hand left of the right one.
                if i == 0 {
                    frac.0 = frac.0.min(other.0 - 0.01);
                } else {
                    frac.0 = frac.0.max(other.0 + 0.01);
                }
                // The hands can't be further apart than the necklace is long.
                let (dx, dy) = (frac.0 - other.0, frac.1 - other.1);
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > 0.99 {
                    frac = (other.0 + dx * 0.99 / dist, other.1 + dy * 0.99 / dist);
                }
                if i == 0 {
                    self.settings.hand_left = frac;
                } else {
                    self.settings.hand_right = frac;
                }
            }
        }
        if resp.drag_stopped() {
            self.arc_drag = None;
            self.arc_pan = false;
            self.save_settings();
        }

        // Draw the hands.
        for (i, frac) in [self.settings.hand_left, self.settings.hand_right]
            .into_iter()
            .enumerate()
        {
            let c = to_screen(frac);
            let near = pointer.is_some_and(|p| p.distance(c) < 40.0);
            let active = self.arc_drag == Some(i);
            let radius = if active || near { 13.0 } else { 10.0 };
            painter.circle(
                c,
                radius,
                Color32::from_rgba_unmultiplied(240, 170, 60, if active { 230 } else { 170 }),
                Stroke::new(2.0_f32, Color32::from_rgb(150, 80, 0)),
            );
            painter.text(
                c + Vec2::new(0.0, -radius - 4.0),
                egui::Align2::CENTER_BOTTOM,
                if i == 0 { "left hand" } else { "right hand" },
                egui::FontId::proportional(11.0),
                Color32::from_rgb(150, 80, 0),
            );
            if near && self.arc_drag.is_none() {
                ctx.set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if self.arc_drag.is_some() || self.arc_pan {
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
        }
    }

    fn pendants_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let ctx = ui.ctx().clone();
        egui::SidePanel::left("pendant_list")
            .resizable(true)
            .default_width(280.0)
            .show_inside(ui, |ui| {
                ui.heading("Pendants");
                let ok = self.design.pendant.is_some();
                if ui
                    .add_enabled(
                        ok,
                        egui::Checkbox::new(&mut self.design.use_pendant, "Show pendant on design"),
                    )
                    .changed()
                {
                    actions.push(Action::OptionsChanged);
                }
                if !self.settings.pendant_folder.is_empty()
                    && platform::is_dir(Path::new(&self.settings.pendant_folder))
                {
                    ui.label(RichText::new(format!("From {}", self.settings.pendant_folder)).small());
                } else {
                    ui.label(
                        RichText::new(
                            "Showing beads with \"Pendant\" in their name. To use a separate folder, \
                             set Pendants on the \"Bead & Clasp Folders\" tab.",
                        )
                        .small(),
                    );
                }
                if ui.add(colour_button("Pendants Folder…", FILE_TAN)).clicked() {
                    actions.push(Action::ChooseFolder(FolderKind::Pendants));
                }
                ui.horizontal(|ui| {
                    ui.label("Find:");
                    ui.text_edit_singleline(&mut self.pendant_filter);
                });
                ui.separator();
                let filter = self.pendant_filter.to_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    if self.pendants.is_empty() {
                        ui.label("No pendants found.");
                    }
                    for (i, p) in self.pendants.all().iter().enumerate() {
                        if !filter.is_empty() && !p.name.to_lowercase().contains(&filter) {
                            continue;
                        }
                        if ui
                            .selectable_label(self.design.pendant == Some(i), p.name.as_str())
                            .clicked()
                        {
                            self.design.pendant = Some(i);
                            self.design.use_pendant = true; // picking one means "show it"
                            actions.push(Action::OptionsChanged);
                        }
                    }
                });
            });

        let Some(index) = self.design.pendant else {
            ui.add_space(20.0);
            ui.label("Pick a pendant on the left. It hangs from the middle of the necklace.");
            return;
        };
        let Some(info) = self.pendants.get(index).cloned() else {
            return;
        };
        let (w, h) = (info.width_px as f64, info.height_px as f64);
        let drop = beads_core::design::pendant_drop_px(h, info.adjust.y_offset_px);
        let mut hang = h / 2.0 - drop; // strand position, in pixels from the top of the picture

        ui.horizontal(|ui| {
            ui.label(RichText::new(&info.name).strong());
            ui.label(format!(
                "{} × {} px  ({:.1} × {:.1} mm)",
                info.width_px,
                info.height_px,
                catalog::px_to_mm(w),
                catalog::px_to_mm(h)
            ));
        });
        // How the wire goes through it: a bail at the top, or a side-drilled hole.
        let through = info.adjust.string_width_px > 0;
        ui.horizontal(|ui| {
            ui.label("Strung:");
            let mut choice = through;
            ui.radio_value(&mut choice, false, "From a bail (hangs below the beads)")
                .on_hover_text("The wire goes through a loop at the top of the pendant");
            ui.radio_value(
                &mut choice,
                true,
                "Through a side-drilled hole (sits between the beads)",
            )
            .on_hover_text("The wire goes straight through the pendant, like a big bead");
            if choice != through {
                // A first guess at the room it needs: most of its width.
                let room = if choice { (w * 0.85).round() as i32 } else { 0 };
                self.set_pendant_strand_width(index, room);
                actions.push(Action::OptionsChanged);
            }
        });
        if through {
            ui.horizontal(|ui| {
                ui.label("Room on the strand:");
                let mut mm = catalog::px_to_mm(info.adjust.string_width_px as f64);
                let max = (catalog::px_to_mm(w) * 1.5).max(5.0);
                if ui
                    .add(
                        egui::DragValue::new(&mut mm)
                            .range(1.0..=max)
                            .speed(0.1)
                            .fixed_decimals(1)
                            .suffix(" mm"),
                    )
                    .on_hover_text("How far apart the beads on either side sit (the marks on the red line)")
                    .changed()
                {
                    self.set_pendant_strand_width(index, catalog::mm_to_px(mm).max(1));
                    actions.push(Action::OptionsChanged);
                }
                ui.label(format!(
                    "({} px; the pendant is {:.1} mm wide)",
                    info.adjust.string_width_px,
                    catalog::px_to_mm(w)
                ));
            });
        }
        ui.horizontal(|ui| {
            ui.label(if through { "Hole at:" } else { "Hangs from:" });
            let r = ui
                .add(
                    egui::DragValue::new(&mut hang)
                        .range(0.0..=h)
                        .speed(1.0)
                        .suffix(" px from top"),
                )
                .on_hover_text("Where the strand passes through the pendant's bail or hole (the red line)");
            if r.changed() {
                self.set_pendant_hang(index, hang);
                actions.push(Action::OptionsChanged);
            }
            ui.label(format!("({:.1} mm)", catalog::px_to_mm(hang)));
            if ui
                .add(colour_button("Save Hang Point", FILE_TAN))
                .on_hover_text(
                    "Write the hang point (and the room on the strand) to the pendant's .txt file \
                     (BeadGuide layout) so it's remembered",
                )
                .clicked()
            {
                self.save_pendant_adjust(index);
            }
            if ui
                .add(colour_button("Undo Changes", FILE_TAN))
                .on_hover_text("Re-read the .txt file")
                .clicked()
            {
                self.reload_pendant_adjust(index);
                actions.push(Action::OptionsChanged);
            }
        });
        ui.separator();

        ui.horizontal_top(|ui| {
            // The pendant picture with the strand drawn through its hang point.
            let (rect, _) = ui.allocate_exact_size(Vec2::new(300.0, 420.0), Sense::hover());
            let [r, g, b] = self.settings.background.rgb();
            ui.painter().rect_filled(rect, 4.0, Color32::from_rgb(r, g, b));
            let s = ((rect.width() - 20.0) / w as f32).min((rect.height() - 20.0) / h as f32);
            let pic = Rect::from_center_size(rect.center(), Vec2::new(w as f32 * s, h as f32 * s));
            let line_y = pic.top() + hang as f32 * s;
            let strand = Stroke::new(2.0_f32, Color32::from_rgb(200, 40, 40));
            ui.painter().line_segment(
                [Pos2::new(rect.left(), line_y), Pos2::new(rect.right(), line_y)],
                strand,
            );
            if let Some(img) = info.image_path.as_deref().and_then(|p| self.images.get(&ctx, p)) {
                ui.painter().image(img.texture.id(), pic, full_uv(), Color32::WHITE);
            }
            ui.painter().line_segment(
                [Pos2::new(rect.left(), line_y), Pos2::new(pic.left(), line_y)],
                Stroke::new(3.0_f32, Color32::from_rgb(200, 40, 40)),
            );
            ui.painter().line_segment(
                [Pos2::new(pic.right(), line_y), Pos2::new(rect.right(), line_y)],
                Stroke::new(3.0_f32, Color32::from_rgb(200, 40, 40)),
            );
            // Strung through: marks where the beads on either side end.
            if through {
                let half = info.adjust.string_width_px as f32 * s / 2.0;
                for x in [pic.center().x - half, pic.center().x + half] {
                    ui.painter().line_segment(
                        [Pos2::new(x, line_y - 12.0), Pos2::new(x, line_y + 12.0)],
                        Stroke::new(3.0_f32, Color32::from_rgb(200, 40, 40)),
                    );
                }
            }
            // The whole design, so the effect can be seen straight away.
            let (grid, bg) = (self.settings.show_grid, self.settings.background);
            design_canvas(ui, &mut self.images, &parts!(self), &self.circular, grid, bg);
        });
    }

    fn bookmarks_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        if self.bookmarks_loaded_from != self.settings.bookmarks_folder || self.bookmarks_loaded_from.is_empty() {
            self.refresh_bookmarks();
        }
        egui::SidePanel::left("bookmark_list")
            .resizable(true)
            .default_width(320.0)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.add(colour_button("Folder…", FILE_TAN)).clicked() {
                        actions.push(Action::ChooseFolder(FolderKind::Bookmarks));
                    }
                    if ui.add(colour_button("Refresh", FILE_TAN)).clicked() {
                        actions.push(Action::RefreshBookmarks);
                    }
                });
                if self.settings.bookmarks_folder.is_empty() {
                    ui.label("No Bookmarks folder yet. It is created the first time you click Bookmark.");
                } else {
                    ui.label(RichText::new(&self.settings.bookmarks_folder).small());
                }
                ui.horizontal(|ui| {
                    ui.label("Find:");
                    ui.text_edit_singleline(&mut self.bookmark_filter);
                });
                ui.label(format!("{} designs, newest first", self.bookmarks.len()));
                ui.separator();
                let filter = self.bookmark_filter.to_lowercase();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, path) in self.bookmarks.iter().enumerate() {
                        let name = path
                            .file_stem()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                            continue;
                        }
                        let r = ui.selectable_label(self.bookmark_selected == Some(i), name);
                        if r.clicked() {
                            actions.push(Action::PreviewBookmark(i));
                        }
                        if r.double_clicked() {
                            actions.push(Action::OpenFile(path.clone()));
                        }
                    }
                });
            });

        // Preview of the selected design (doesn't change the current design until "Open").
        if let Some(path) = self.bookmark_selected.and_then(|i| self.bookmarks.get(i)).cloned() {
            ui.horizontal(|ui| {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ui.label(RichText::new(name).strong());
                if ui
                    .add(colour_button("Open This Design", DISPLAY_GREEN))
                    .on_hover_text("Replace the current design with this one (you can also double-click it)")
                    .clicked()
                {
                    actions.push(Action::OpenFile(path.clone()));
                }
            });
            ui.horizontal(|ui| {
                ui.label(&self.bookmark_info);
                if ui
                    .add(colour_button("Save Image", FILE_TAN))
                    .on_hover_text("Save this preview as a picture")
                    .clicked()
                {
                    actions.push(Action::SaveImage);
                }
            });
            let (grid, bg) = (self.settings.show_grid, self.settings.background);
            design_canvas(ui, &mut self.images, &parts!(self), &self.bookmark_preview, grid, bg);
        } else {
            ui.add_space(20.0);
            ui.label("Click a design on the left to preview it here. Double-click to open it.");
            ui.label("2013 bookmark files in the same folder are listed too and open the same way.");
        }
    }

    /// Makes everything smaller on screens smaller than the layout (tablets, small
    /// laptops), or uses the size chosen in Options.
    fn fit_to_screen(&mut self, ctx: &egui::Context) {
        let target = if self.settings.screen_scale == 0 {
            // The screen's size at 100%, whatever scale is in use now.
            let full = ctx.screen_rect().size() * ctx.zoom_factor();
            if full.x < 100.0 || full.y < 100.0 {
                return; // not laid out yet
            }
            (full.x / LAYOUT_SIZE.x)
                .min(full.y / LAYOUT_SIZE.y)
                .clamp(MIN_AUTO_SCALE, 1.0)
        } else {
            self.settings.screen_scale as f32 / 100.0
        };
        if (target - self.applied_zoom).abs() > 0.01 {
            ctx.set_zoom_factor(target);
            self.applied_zoom = target;
        }
    }

    // ------------------------------------------------------------ Bead Maker

    /// Re-reads the Beads folder (e.g. after new beads were saved) and puts the
    /// design back by bead name, since bead numbers change when the list does.
    fn reload_beads_keeping_design(&mut self) {
        let saved = SavedDesign::from_design(&self.design, &parts!(self), self.settings.background);
        let base = self.design.clone();
        let dirty = self.dirty;
        self.load_beads();
        let (design, _missing) = saved.to_design(&parts!(self), &base);
        self.design = design;
        self.dirty = dirty;
        self.draw_design();
    }

    /// `<Beads folder>/Generated`, asking for the Beads folder first if there isn't one.
    fn maker_root(&mut self) -> Option<PathBuf> {
        if !platform::is_dir(Path::new(&self.settings.bead_folder)) {
            self.choose_folder(FolderKind::Beads);
        }
        if self.settings.bead_folder.is_empty() || !platform::is_dir(Path::new(&self.settings.bead_folder)) {
            self.status = "Choose your Beads folder first (Bead & Clasp Folders tab).".into();
            return None;
        }
        Some(PathBuf::from(&self.settings.bead_folder).join("Generated"))
    }

    fn maker_save(&mut self) {
        let Some(root) = self.maker_root() else { return };
        let dir = root.join(self.maker.material.folder());
        // Never overwrite: RedJasper_8mmRD, then RedJasper2_8mmRD, ...
        let mut stem = self.maker.file_name(&self.maker_name);
        let mut n = 2;
        while platform::exists(&dir.join(format!("{stem}.png"))) {
            stem = self.maker.file_name(&format!("{}{n}", self.maker_name));
            n += 1;
        }
        let path = dir.join(format!("{stem}.png"));
        let img = beadmaker::render_with(&self.maker, self.maker_photo.as_ref());
        let result = platform::create_dir_all(&dir)
            .and_then(|_| encode_png(&img))
            .and_then(|png| platform::write(&path, png))
            .map_err(|e| e.to_string());
        if let Err(e) = result {
            self.status = format!("Could not save {}: {e}", path.display());
            return;
        }
        self.reload_beads_keeping_design();
        self.list_selection = self.catalog.find_by_name(&stem);
        self.status = format!(
            "Saved {stem}.png in {}. It is selected in the bead list, ready to add to a pattern.",
            dir.display()
        );
    }

    fn maker_library(&mut self) {
        if self.maker_rx.is_some() {
            return;
        }
        let Some(root) = self.maker_root() else { return };
        let library = beadmaker::sample_library();
        self.maker_total = library.len();
        self.maker_done = 0;
        self.maker_written = 0;
        self.maker_errors.clear();
        let jobs = library
            .into_iter()
            .map(|bead| -> platform::Job<Result<bool, String>> {
                let root = root.clone();
                Box::new(move || {
                    let dir = root.join(bead.folder);
                    let path = dir.join(format!("{}.png", bead.name));
                    if platform::exists(&path) {
                        return Ok(false); // keep beads already there (they may have been edited)
                    }
                    platform::create_dir_all(&dir)
                        .and_then(|_| encode_png(&beadmaker::render(&bead.spec)))
                        .and_then(|png| platform::write(&path, png))
                        .map(|_| true)
                        .map_err(|e| format!("{}: {e}", bead.name))
                })
            })
            .collect();
        self.maker_rx = Some(Jobs::start(jobs));
        self.status = format!("Making {} sample beads…", self.maker_total);
    }

    /// Progress of the sample library (called every frame).
    fn receive_maker(&mut self, ctx: &egui::Context) {
        let Some(jobs) = &mut self.maker_rx else { return };
        for result in jobs.poll() {
            self.maker_done += 1;
            match result {
                Ok(true) => self.maker_written += 1,
                Ok(false) => {}
                Err(e) => self.maker_errors.push(e),
            }
        }
        if self.maker_done < self.maker_total {
            if platform::IS_WEB {
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            return;
        }
        self.maker_rx = None;
        self.reload_beads_keeping_design();
        let kept = self.maker_total - self.maker_written - self.maker_errors.len();
        self.status = match self.maker_errors.first() {
            Some(e) => format!(
                "Sample library: {} beads made, {} could not be saved ({e}).",
                self.maker_written,
                self.maker_errors.len()
            ),
            None if kept > 0 => format!(
                "Sample library: {} beads made, {kept} already there and kept. Look in the Generated folders.",
                self.maker_written
            ),
            None => format!(
                "Sample library: {} beads made in the Generated folders.",
                self.maker_written
            ),
        };
    }

    /// Redraws the preview picture if the bead settings changed.
    fn maker_refresh(&mut self, ctx: &egui::Context) {
        if self.maker_drawn == Some(self.maker)
            && self.maker_drawn_photo == self.maker_photo_path
            && self.maker_texture.is_some()
        {
            return;
        }
        let img = beadmaker::render_with(&self.maker, self.maker_photo.as_ref());
        let colour = egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.pixels);
        match &mut self.maker_texture {
            Some(t) => t.set(colour, egui::TextureOptions::LINEAR),
            None => self.maker_texture = Some(ctx.load_texture("bead_maker", colour, egui::TextureOptions::LINEAR)),
        }
        self.maker_drawn = Some(self.maker);
        self.maker_drawn_photo = self.maker_photo_path.clone();
    }

    /// Photo texture: pick a stone picture (best is a seamless, close-up texture).
    fn maker_choose_photo(&mut self, ctx: &egui::Context) {
        let start = if !self.settings.textures_folder.is_empty() {
            Some(PathBuf::from(&self.settings.textures_folder))
        } else {
            self.maker_photo_path
                .as_ref()
                .and_then(|p| p.parent())
                .map(Path::to_path_buf)
        };
        // On the web the picture arrives later (see `take_picked` in update).
        if let Some(path) = platform::pick_file(ctx, Pick::Texture, Filter("Pictures", PICTURE_TYPES), start.as_deref())
        {
            self.maker_load_photo(path);
        }
    }

    /// Pictures in the Textures folder and its sub-folders, sorted by name.
    fn maker_textures(&mut self) -> &[PathBuf] {
        if self.maker_texture_list.is_none() {
            fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
                for (p, is_dir) in platform::list(dir) {
                    if is_dir && depth < 3 {
                        walk(&p, out, depth + 1);
                    } else if p
                        .extension()
                        .and_then(|x| x.to_str())
                        .is_some_and(|x| PICTURE_TYPES.iter().any(|t| x.eq_ignore_ascii_case(t)))
                    {
                        out.push(p);
                    }
                }
            }
            let mut list = Vec::new();
            if !self.settings.textures_folder.is_empty() {
                walk(Path::new(&self.settings.textures_folder), &mut list, 0);
            }
            list.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
            self.maker_texture_list = Some(list);
        }
        self.maker_texture_list.as_deref().unwrap_or(&[])
    }

    fn maker_load_photo(&mut self, path: PathBuf) {
        match platform::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| image::load_from_memory(&bytes).map_err(|e| e.to_string()))
        {
            Ok(img) => {
                let img = img.to_rgba8();
                let (width, height) = img.dimensions();
                self.maker_photo = Some(Rgba {
                    width,
                    height,
                    pixels: img.into_raw(),
                });
                self.maker.material = Material::Photo;
                if let Some(stem) = path.file_stem() {
                    // "marble_green-2k" -> "MarbleGreen"
                    let name: String = stem
                        .to_string_lossy()
                        .split(|c: char| !c.is_ascii_alphabetic())
                        .filter(|w| {
                            !w.is_empty()
                                && !matches!(
                                    w.to_lowercase().as_str(),
                                    "k" | "jpg" | "color" | "albedo" | "basecolor" | "diff" | "diffuse"
                                )
                        })
                        .map(|w| {
                            let mut c = w.chars();
                            c.next()
                                .map(|f| f.to_ascii_uppercase().to_string() + &c.as_str().to_lowercase())
                                .unwrap_or_default()
                        })
                        .collect();
                    if !name.is_empty() {
                        self.maker_name = name;
                    }
                }
                self.maker_preset = None;
                self.status = format!("Using {} as the bead's stone.", path.display());
                self.maker_photo_path = Some(path);
            }
            Err(e) => self.status = format!("Could not open {}: {e}", path.display()),
        }
    }

    fn bead_maker_tab(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let busy = self.maker_rx.is_some();
        egui::SidePanel::left("maker_controls")
            .resizable(true)
            .default_width(340.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.heading("Bead Maker");
                    ui.label("Draws a bead picture at the same scale as your photos (300 dpi).");
                    ui.add_space(6.0);
                    egui::Grid::new("maker_grid")
                        .num_columns(2)
                        .spacing([8.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Start from:");
                            let chosen = self
                                .maker_preset
                                .and_then(|i| PRESETS.get(i))
                                .map(|p| p.name.to_string())
                                .unwrap_or_else(|| "Choose a colour…".into());
                            egui::ComboBox::from_id_salt("maker_preset")
                                .selected_text(chosen)
                                .height(400.0)
                                .show_ui(ui, |ui| {
                                    let mut last = None;
                                    for (i, p) in PRESETS.iter().enumerate() {
                                        if last != Some(p.material) {
                                            if last.is_some() {
                                                ui.separator();
                                            }
                                            ui.label(RichText::new(p.material.label()).small().weak());
                                            last = Some(p.material);
                                        }
                                        if ui.selectable_label(self.maker_preset == Some(i), p.name).clicked() {
                                            self.maker_preset = Some(i);
                                            self.maker.material = p.material;
                                            self.maker.colour = p.colour;
                                            self.maker.colour2 = p.colour2;
                                            self.maker_name = p.name.to_string();
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Shape:");
                            egui::ComboBox::from_id_salt("maker_shape")
                                .selected_text(self.maker.shape.label())
                                .show_ui(ui, |ui| {
                                    for shape in Shape::ALL {
                                        if ui.selectable_label(self.maker.shape == shape, shape.label()).clicked()
                                            && self.maker.shape != shape
                                        {
                                            self.maker.shape = shape;
                                            (self.maker.width_mm, self.maker.height_mm) = shape.default_size();
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label("Size:");
                            ui.vertical(|ui| {
                                if self.maker.shape.is_square() {
                                    ui.add(
                                        egui::DragValue::new(&mut self.maker.width_mm)
                                            .range(1.0..=40.0)
                                            .speed(0.1)
                                            .fixed_decimals(1)
                                            .suffix(" mm"),
                                    );
                                    self.maker.height_mm = self.maker.width_mm;
                                    ui.horizontal_wrapped(|ui| {
                                        for mm in [3.0, 4.0, 6.0, 8.0, 10.0, 12.0] {
                                            if ui.small_button(format!("{mm}")).clicked() {
                                                self.maker.width_mm = mm;
                                                self.maker.height_mm = mm;
                                            }
                                        }
                                    });
                                } else {
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::DragValue::new(&mut self.maker.width_mm)
                                                .range(1.0..=60.0)
                                                .speed(0.1)
                                                .fixed_decimals(1)
                                                .suffix(" mm"),
                                        );
                                        ui.label("along the strand");
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::DragValue::new(&mut self.maker.height_mm)
                                                .range(1.0..=60.0)
                                                .speed(0.1)
                                                .fixed_decimals(1)
                                                .suffix(" mm"),
                                        );
                                        ui.label("across");
                                    });
                                }
                                let (w, h) = self.maker.pixel_size();
                                ui.label(RichText::new(format!("{w} x {h} pixels")).small().weak());
                            });
                            ui.end_row();

                            ui.label("Material:");
                            egui::ComboBox::from_id_salt("maker_material")
                                .selected_text(self.maker.material.label())
                                .show_ui(ui, |ui| {
                                    for m in Material::ALL {
                                        ui.selectable_value(&mut self.maker.material, m, m.label());
                                    }
                                });
                            ui.end_row();

                            if self.maker.material == Material::Photo {
                                ui.label("Picture:");
                                ui.vertical(|ui| {
                                    let current = self.maker_photo_path.clone();
                                    let shown = current
                                        .as_ref()
                                        .and_then(|p| p.file_name())
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| "none yet (plain colour below)".into());
                                    let list = self.maker_textures().to_vec();
                                    if !list.is_empty() {
                                        egui::ComboBox::from_id_salt("maker_texture")
                                            .selected_text(shown.clone())
                                            .width(190.0)
                                            .height(400.0)
                                            .show_ui(ui, |ui| {
                                                for p in &list {
                                                    let name = p
                                                        .file_name()
                                                        .map(|n| n.to_string_lossy().into_owned())
                                                        .unwrap_or_default();
                                                    if ui.selectable_label(current.as_ref() == Some(p), name).clicked()
                                                    {
                                                        actions.push(Action::MakerUsePhoto(p.clone()));
                                                    }
                                                }
                                            });
                                    } else {
                                        ui.label(RichText::new(shown).small());
                                    }
                                    ui.horizontal(|ui| {
                                        if ui
                                            .button("Browse…")
                                            .on_hover_text(
                                                "A close-up photo of stone. It does not need to be seamless. \
                                                 Keep these pictures outside your Beads folder.",
                                            )
                                            .clicked()
                                        {
                                            actions.push(Action::MakerChoosePhoto);
                                        }
                                        if self.settings.textures_folder.is_empty() {
                                            if ui
                                                .button("Textures Folder…")
                                                .on_hover_text("Pick a folder of stone pictures to list here")
                                                .clicked()
                                            {
                                                actions.push(Action::ChooseFolder(FolderKind::Textures));
                                            }
                                        } else if ui
                                            .small_button("⟳")
                                            .on_hover_text("Look in the Textures folder again")
                                            .clicked()
                                        {
                                            self.maker_texture_list = None;
                                        }
                                    });
                                });
                                ui.end_row();

                                ui.label("Picture covers:");
                                ui.add(
                                    egui::DragValue::new(&mut self.maker.texture_mm)
                                        .range(2.0..=300.0)
                                        .speed(0.5)
                                        .fixed_decimals(0)
                                        .suffix(" mm"),
                                )
                                .on_hover_text(
                                    "How much stone the picture's width shows. Smaller = bigger pattern on the bead.",
                                );
                                ui.end_row();
                            }

                            ui.label("Colour:");
                            ui.color_edit_button_srgb(&mut self.maker.colour);
                            ui.end_row();

                            if self.maker.material.uses_second_colour() {
                                ui.label(format!("{}:", self.maker.material.second_colour_label()));
                                ui.color_edit_button_srgb(&mut self.maker.colour2);
                                ui.end_row();
                            }

                            ui.label("Pattern:");
                            ui.horizontal(|ui| {
                                if ui
                                    .button("New Pattern")
                                    .on_hover_text(
                                        "A different stone pattern, grain, chip outline or part of the photo",
                                    )
                                    .clicked()
                                {
                                    self.maker.seed = random_seed();
                                }
                                ui.label(RichText::new(format!("#{}", self.maker.seed % 100_000)).weak());
                            });
                            ui.end_row();

                            ui.label("Name:");
                            ui.add(egui::TextEdit::singleline(&mut self.maker_name).desired_width(170.0))
                                .on_hover_text("The colour or stone name; the size and shape are added for you");
                            ui.end_row();
                        });

                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("{}.png", self.maker.file_name(&self.maker_name))).strong());
                    let target = if self.settings.bead_folder.is_empty() {
                        "your Beads folder (you will be asked for it)".to_string()
                    } else {
                        Path::new(&self.settings.bead_folder)
                            .join("Generated")
                            .join(self.maker.material.folder())
                            .display()
                            .to_string()
                    };
                    ui.label(RichText::new(format!("Saved in {target}")).small());
                    if ui
                        .add_enabled(!busy, colour_button("Save to Beads Folder", DISPLAY_GREEN))
                        .on_hover_text("Adds this bead to your bead list (never overwrites a bead)")
                        .clicked()
                    {
                        actions.push(Action::MakerSave);
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.heading("Sample Library");
                    if platform::IS_WEB {
                        ui.label(
                            "The web version already includes the whole sample library: look in the \
                             Gemstones, Glass, Pearls, Metal and Wood bead folders.",
                        );
                    }
                    let count = beadmaker::sample_library().len();
                    ui.label(format!(
                        "Makes {count} beads: {} colours in the usual shapes and sizes, sorted into \
                         Generated\\Gemstones, Glass, Pearls, Metal and Wood. Beads already there are kept.",
                        PRESETS.len()
                    ));
                    if !platform::IS_WEB
                        && ui
                            .add_enabled(!busy, colour_button("Generate Sample Library", AUTO_GOLD))
                            .clicked()
                    {
                        actions.push(Action::MakerLibrary);
                    }
                    if busy && self.maker_total > 0 {
                        ui.add(
                            egui::ProgressBar::new(self.maker_done as f32 / self.maker_total as f32)
                                .text(format!("{} / {}", self.maker_done, self.maker_total)),
                        );
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Your own photos and generated beads work side by side. Generated beads are \
                             yours to share with the program.",
                        )
                        .small()
                        .weak(),
                    );
                });
            });

        // Preview: a large view, then the bead at its real picture size on a strand.
        self.maker_refresh(ui.ctx());
        let Some(tex) = self.maker_texture.clone() else { return };
        let (pw, ph) = self.maker.pixel_size();
        let (bw, bh) = (pw as f32, ph as f32);
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let area = response.rect;
        let bg = self.settings.background;
        paint_background(&painter, area, false, bg);
        let [tr, tg, tb] = text_colour(bg);
        let ink = Color32::from_rgb(tr, tg, tb);
        let big = Rect::from_min_size(area.min, Vec2::new(area.width(), area.height() * 0.65));
        let s = ((big.width() - 40.0) / bw)
            .min((big.height() - 50.0) / bh)
            .clamp(0.5, 6.0);
        painter.image(
            tex.id(),
            Rect::from_center_size(big.center(), Vec2::new(bw * s, bh * s)),
            full_uv(),
            Color32::WHITE,
        );
        painter.text(
            big.left_top() + Vec2::new(12.0, 10.0),
            egui::Align2::LEFT_TOP,
            format!("{} ({:.0}x magnified)", self.maker.file_name(&self.maker_name), s),
            egui::FontId::proportional(15.0),
            ink,
        );
        let y = big.bottom() + (area.bottom() - big.bottom()) * 0.55;
        painter.text(
            Pos2::new(area.left() + 12.0, big.bottom() + 6.0),
            egui::Align2::LEFT_TOP,
            "Picture size, on a strand",
            egui::FontId::proportional(13.0),
            ink,
        );
        painter.line_segment(
            [Pos2::new(area.left() + 12.0, y), Pos2::new(area.right() - 12.0, y)],
            Stroke::new(2.0_f32, Color32::from_rgb(140, 110, 80)),
        );
        let mut x = area.left() + 30.0;
        let mut n = 0;
        while x + bw < area.right() - 30.0 && n < 12 {
            painter.image(
                tex.id(),
                Rect::from_min_size(Pos2::new(x, y - bh / 2.0), Vec2::new(bw, bh)),
                full_uv(),
                Color32::WHITE,
            );
            x += bw;
            n += 1;
        }
    }

    // ----- Wire Links tab ---------------------------------------------------------

    /// What "+ Bead", "− Bead" etc. do to the link list (applied after drawing the list).
    fn wire_link_op(&mut self, op: WireOp) {
        self.wire_link_op_inner(op);
        // Links left with no beads are tidied away, except the one being filled in.
        self.wire_selected = self.wire.remove_empty_links(self.wire_selected);
    }

    fn wire_link_op_inner(&mut self, op: WireOp) {
        let links = &mut self.wire.links;
        match op {
            WireOp::Select(i) => self.wire_selected = i,
            WireOp::AddLink => {
                if links.len() < MAX_LINKS {
                    links.push(WireLink::default());
                    self.wire_selected = links.len() - 1;
                    // Start it with the bead picked in the list, if any.
                    if let Some(b) = self.list_selection {
                        links[self.wire_selected].beads.push(b);
                    }
                }
            }
            WireOp::AddBead(i) => match (self.list_selection, self.wire.beads_mut(i)) {
                (Some(b), Some(v)) if v.len() < MAX_BEADS_PER_LINK => {
                    v.push(b);
                    if i != DANGLE {
                        self.wire_selected = i;
                    }
                }
                (None, _) => self.status = "Pick a bead in the list on the left first.".into(),
                _ => self.status = format!("A link or dangle holds at most {MAX_BEADS_PER_LINK} beads."),
            },
            WireOp::MoveBead(fi, fk, ti, tk) => {
                if self.wire.move_bead(fi, fk, ti, tk) {
                    if ti != DANGLE {
                        self.wire_selected = ti;
                    }
                } else if ti != fi && self.wire.beads_of(ti).is_some_and(|v| v.len() >= MAX_BEADS_PER_LINK) {
                    self.status = if ti == DANGLE {
                        format!("The dangle is full ({MAX_BEADS_PER_LINK} beads).")
                    } else {
                        format!("Link {} is full ({MAX_BEADS_PER_LINK} beads).", link_letter(ti))
                    };
                }
            }
            WireOp::RemoveBead(i, k) => {
                if let Some(v) = self.wire.beads_mut(i) {
                    if k < v.len() {
                        v.remove(k);
                    }
                }
            }
            WireOp::Move(i, up) => {
                let j = if up {
                    i.checked_sub(1)
                } else {
                    Some(i + 1).filter(|&j| j < links.len())
                };
                if let Some(j) = j {
                    links.swap(i, j);
                    self.wire_selected = j;
                }
            }
            WireOp::Duplicate(i) => {
                if links.len() < MAX_LINKS && i < links.len() {
                    let copy = links[i].clone();
                    links.insert(i + 1, copy);
                    self.wire_selected = i + 1;
                }
            }
            WireOp::Delete(i) => {
                if i < links.len() {
                    links.remove(i);
                    self.wire_selected = self.wire_selected.min(links.len().saturating_sub(1));
                }
            }
        }
    }

    /// Automatic Pattern on the Wire Links tab: 2-3 beads from the chosen folder
    /// (in the chosen colour scheme) arranged as focal and accent links.
    fn wire_auto(&mut self) {
        let usable = |b: &beads_core::BeadInfo| {
            !b.name.to_lowercase().contains("pendant")
                && catalog::px_to_mm(b.width_px.max(b.height_px) as f64) <= wire::AUTO_MAX_BEAD_MM
        };
        let mut pool: Vec<usize> = (0..self.catalog.len())
            .filter(|&i| self.in_current_folder(i) && self.catalog.get(i).is_some_and(usable))
            .collect();
        if pool.is_empty() {
            pool = (0..self.catalog.len())
                .filter(|&i| self.catalog.get(i).is_some_and(usable))
                .collect();
        }
        if pool.is_empty() {
            self.status = "No beads to choose from: choose a Bead Folder first.".into();
            return;
        }
        let n = self.rng.between(2, 3);
        let scheme = ColourScheme::from_key(&self.settings.auto_colours).unwrap_or_default();
        let coloured: Vec<(usize, BeadColour)> = pool
            .iter()
            .filter_map(|&b| self.colours.get(b).copied().flatten().map(|c| (b, c)))
            .collect();
        let chosen = if scheme != ColourScheme::Any && coloured.len() >= 2 {
            colours::choose_beads(&coloured, n, scheme, &mut self.rng)
        } else {
            self.rng.shuffle(&mut pool);
            pool.truncate(n);
            pool
        };
        self.wire.links = wire::auto_links(&chosen, &self.catalog, self.wire.mode, &mut self.rng);
        self.wire.length_adjust = 0;
        self.wire_selected = 0;
        self.status = format!(
            "Automatic pattern: {} link(s) from {} bead(s). Change any link, or press again for another.",
            self.wire.links.len(),
            chosen.len()
        );
    }

    fn save_wire_autosave(&mut self) {
        if let Some(dir) = self.wire_path.parent() {
            let _ = platform::create_dir_all(dir);
        }
        if let Err(e) = platform::write(&self.wire_path, self.wire.to_text(&self.catalog)) {
            self.status = format!("Could not save {}: {e}", self.wire_path.display());
        }
        self.wire_unsaved = false;
    }

    fn open_wire(&mut self, path: &Path) {
        let text = match platform::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                self.status = format!("Could not open {}: {e}", path.display());
                return;
            }
        };
        if !WireDesign::is_wire_file(&text) {
            self.status = format!("{} isn't a Wire Links design.", path.display());
            return;
        }
        let (w, missing) = WireDesign::from_text(&text, &self.catalog);
        self.wire = w;
        self.wire_selected = 0;
        self.tab = Tab::Wire;
        self.save_wire_autosave();
        self.status = if missing.is_empty() {
            format!("Opened {}", path.display())
        } else {
            format!("Opened {} - beads not found: {}", path.display(), missing.join(", "))
        };
    }

    fn save_wire_as(&mut self) {
        let dir = self.bookmarks_dir(true);
        let name = match self.wire.mode {
            WireMode::Chain => "WireChain.txt",
            WireMode::Earrings => "WireEarrings.txt",
            WireMode::Hoops => "WireHoops.txt",
        };
        let Some(path) = platform::save_file(name, Filter("Wire design", &["txt"]), dir.as_deref()) else {
            return;
        };
        self.status = match platform::write(&path, self.wire.to_text(&self.catalog)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save {}: {e}", path.display()),
        };
    }

    /// The Wire Links list as text, and the lines for its PDF sheet.
    fn wire_text_and_pdf_lines(&self) -> (String, Vec<String>) {
        let report = self.wire.report(&parts!(self), self.design.clasp);
        let mut text = report.text();
        let mut pdf_lines = report.summary.clone();
        if !report.items.is_empty() {
            pdf_lines.push(String::new());
            pdf_lines.extend(report.items.iter().map(|(c, n)| format!("{c:>3}  {n}")));
            pdf_lines.push(String::new());
            pdf_lines.extend(report.cut_list.iter().cloned());
        }
        if !report.items.is_empty() && !self.inventory.is_empty() {
            let costs = self.inventory.cost(&report.items);
            let cur = &self.settings.currency;
            let total: f64 = costs.iter().map(|l| l.cost()).sum();
            text += &format!("\nCost: {cur}{total:.2}\n");
            pdf_lines.push(format!("Cost: {cur}{total:.2}"));
            for l in costs.iter().filter(|l| l.to_buy > 0) {
                text += &format!("  Buy {} x {}\n", l.to_buy, inventory::base_name(&l.name));
                pdf_lines.push(format!("Buy {} x {}", l.to_buy, inventory::base_name(&l.name)));
            }
        }
        (text, pdf_lines)
    }

    /// The Wire Links chain as the Arc or Circular Design tab shows it, when
    /// that tab is set to show the chain (and the Wire Links tab makes one).
    fn wire_on_tab(&self) -> Option<WireDrawing> {
        if !self.settings.show_wire || self.wire.mode != WireMode::Chain {
            return None;
        }
        let view = match self.tab {
            Tab::Circular => WireView::Arc(360.0),
            Tab::Arc if self.settings.arc_hanging => WireView::Held(self.settings.hand_left, self.settings.hand_right),
            Tab::Arc => WireView::Arc(self.settings.arc_angle),
            _ => return None,
        };
        Some(self.wire.layout(&parts!(self), self.design.clasp, view))
    }

    /// "Show: Strung necklace / Wire Links chain" on the Arc and Circular
    /// Design tabs. True if the choice changed.
    fn show_choice(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label("Show:");
        let mut changed = ui
            .radio_value(&mut self.settings.show_wire, false, "Strung necklace")
            .on_hover_text("The design from the Main tab")
            .changed();
        changed |= ui
            .radio_value(&mut self.settings.show_wire, true, "Wire Links chain")
            .on_hover_text("The bracelet or necklace from the Wire Links tab, with its pendant")
            .changed();
        if changed {
            self.save_settings();
        }
        changed
    }

    fn wire_view(&self) -> WireView {
        if self.wire_hanging {
            WireView::Hanging(self.wire_spread)
        } else {
            WireView::Straight
        }
    }

    /// The wire design drawn into a picture `width` pixels wide.
    fn wire_picture(&mut self, ctx: &egui::Context, dr: &WireDrawing, width: u32) -> Option<Rgba> {
        let b = dr.bounds()?;
        let margin = width as f64 / 60.0;
        let height = (((b.3 - b.1) / (b.2 - b.0)) * (width as f64 - 2.0 * margin) + 2.0 * margin)
            .ceil()
            .max(1.0) as u32;
        let parts = parts!(self);
        for p in &dr.pieces {
            if let Some(file) = parts.info(p.piece).and_then(|i| i.path) {
                self.images.get(ctx, file); // make sure pixels are loaded
            }
        }
        let fit = Fit::for_box(b, width as f64, height as f64, margin)?;
        let [r, g, bl] = self.settings.background.rgb();
        let mut canvas = Rgba::filled(width, height, [r, g, bl, 255]);
        wire::draw_strokes(&mut canvas, &dr.back, fit);
        let images = &self.images;
        render::compose_with_fit(&mut canvas, &dr.pieces, fit, |piece| {
            parts
                .info(piece)
                .and_then(|i| i.path)
                .and_then(|file| images.pixels(file))
        });
        wire::draw_strokes(&mut canvas, &dr.front, fit);
        Some(canvas)
    }

    fn wire_save_image(&mut self, ctx: &egui::Context, dr: &WireDrawing) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let Some(path) = platform::save_file("WireDesign.png", Filter("PNG image", &["png"]), start.as_deref()) else {
            return;
        };
        let Some(canvas) = self.wire_picture(ctx, dr, 2400) else {
            self.status = "Add beads to a link first.".into();
            return;
        };
        self.status = match encode_png(&canvas).and_then(|png| platform::write(&path, png)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save image: {e}"),
        };
    }

    fn wire_print(&mut self, ctx: &egui::Context, dr: &WireDrawing, lines: Vec<String>) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let name = match self.wire.mode {
            WireMode::Chain => "Wire chain",
            WireMode::Earrings => "Wire earrings",
            WireMode::Hoops => "Wire hoop earrings",
        };
        let Some(path) = platform::save_file(
            &format!("{name}.pdf"),
            Filter("PDF document", &["pdf"]),
            start.as_deref(),
        ) else {
            return;
        };
        let Some(canvas) = self.wire_picture(ctx, dr, 1800) else {
            self.status = "Add beads to a link first.".into();
            return;
        };
        let rgb: Vec<u8> = canvas.pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut jpeg = Vec::new();
        if let Err(e) = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode(
            &rgb,
            canvas.width,
            canvas.height,
            image::ExtendedColorType::Rgb8,
        ) {
            self.status = format!("Could not make the picture: {e}");
            return;
        }
        let date = chrono::Local::now().format("%d %b %Y").to_string();
        let subtitle = format!(
            "Wire Links  -  {} ga {} {}, {} loops  -  {date}",
            self.wire.gauge,
            self.wire.temper.label(),
            self.wire.metal.in_text(),
            self.wire.loop_style.label()
        );
        let pdf = beads_core::pdf::design_sheet(name, &subtitle, &jpeg, canvas.width, canvas.height, &lines);
        match platform::write(&path, pdf) {
            Ok(()) if platform::IS_WEB => self.status = format!("Downloaded {name}.pdf - open it to print."),
            Ok(()) => {
                self.status = format!("Saved {} - opening it to print", path.display());
                if let Err(e) = platform::open_with_system(&path) {
                    self.status = format!("Saved {} (couldn't open it: {e})", path.display());
                }
            }
            Err(e) => self.status = format!("Could not save {}: {e}", path.display()),
        }
    }

    /// Wire Links: beads on wire with simple or wrapped loops, as a chain
    /// (bracelet or necklace) or a pair of earrings.
    fn wire_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let before = self.wire.clone();
        // Name for the undo History when a button says what it did.
        let mut wire_label: Option<String> = None;
        let mut export: Option<bool> = None; // Some(false) = Save Image, Some(true) = PDF
        let mut copy_text = false;

        // Row 1: what is being made, its length, and the view.
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut self.wire.mode, WireMode::Chain, "Bracelet / Necklace");
            ui.radio_value(&mut self.wire.mode, WireMode::Earrings, "Earrings (pair)");
            ui.radio_value(&mut self.wire.mode, WireMode::Hoops, "Hoop earrings (pair)")
                .on_hover_text(
                    "The links' beads on a wire hoop that goes through the ear, closed with an eye and a catch",
                );
            ui.separator();
            match self.wire.mode {
                WireMode::Chain => {
                    ui.label("Length:");
                    ui.add(
                        egui::DragValue::new(&mut self.wire.target_length_inches)
                            .range(1.0..=40.0)
                            .speed(0.05)
                            .fixed_decimals(2)
                            .suffix(" in"),
                    );
                    ui.menu_button("▾", |ui| {
                        for (name, inches) in LENGTH_PRESETS {
                            if ui.button(format!("{name} ({inches} in)")).clicked() {
                                self.wire.target_length_inches = inches;
                                self.wire.length_adjust = 0;
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.add(colour_button("− Link", PATTERN_BLUE)).clicked() {
                        self.wire.length_adjust -= 1;
                    }
                    ui.label(format!("{:+}", self.wire.length_adjust));
                    if ui.add(colour_button("+ Link", PATTERN_BLUE)).clicked() {
                        self.wire.length_adjust += 1;
                    }
                    ui.separator();
                    let clasp_name = self
                        .design
                        .clasp
                        .and_then(|c| self.clasps.get(c))
                        .map_or("none chosen".to_string(), |c| c.name.clone());
                    let _ = ui.checkbox(&mut self.wire.use_clasp, "Clasp:").on_hover_text(
                        "A bought clasp (chosen on the Options tab) or a hand-made one (Wire Parts tab)",
                    );
                    egui::ComboBox::from_id_salt("wire_clasp_kind")
                        .selected_text(self.wire.clasp_kind.label())
                        .show_ui(ui, |ui| {
                            for k in ClaspKind::ALL {
                                ui.selectable_value(&mut self.wire.clasp_kind, k, k.label());
                            }
                        });
                    if self.wire.clasp_kind == ClaspKind::Bought {
                        ui.label(clasp_name);
                    }
                    if self.wire.clasp_kind.hook().is_some() {
                        egui::ComboBox::from_id_salt("wire_eye_kind")
                            .selected_text(self.wire.eye_kind.label())
                            .show_ui(ui, |ui| {
                                for e in EyeKind::ALL {
                                    ui.selectable_value(&mut self.wire.eye_kind, e, e.label());
                                }
                            });
                    }
                    ui.separator();
                    ui.label("Pendant:");
                    let shown = self.wire.pendant.clone().unwrap_or_else(|| "none".into());
                    egui::ComboBox::from_id_salt("wire_pendant")
                        .selected_text(if shown == STONE_PENDANT {
                            "the Stone Wraps piece".to_string()
                        } else {
                            shown
                        })
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.wire.pendant, None, "none");
                            for p in self.pendants.all() {
                                let label = if p.name == STONE_PENDANT {
                                    "the Stone Wraps piece"
                                } else {
                                    p.name.as_str()
                                };
                                ui.selectable_value(&mut self.wire.pendant, Some(p.name.clone()), label);
                            }
                        })
                        .response
                        .on_hover_text(
                            "A pendant hanging from the middle of the chain. To hang a Stone Wraps piece, \
                             tick \"Hang on my Wire Links chain\" on the Stone Wraps tab.",
                        );
                    if let Some(name) = self.wire.pendant.as_deref() {
                        if self.pendants.find_by_name(name).is_none() {
                            ui.label(RichText::new("(not in the pendant list)").color(Color32::from_rgb(190, 60, 30)))
                                .on_hover_text("Check the Pendants folder on the Bead & Clasp Folders tab");
                        }
                    }
                    ui.separator();
                    ui.radio_value(&mut self.wire_hanging, false, "Straight");
                    ui.radio_value(&mut self.wire_hanging, true, "Hanging");
                    if self.wire_hanging {
                        ui.add(
                            egui::Slider::new(&mut self.wire_spread, 0.2..=0.95)
                                .show_value(false)
                                .text("ends apart"),
                        );
                    }
                }
                WireMode::Hoops => {
                    ui.label("Hoop:");
                    ui.add(
                        egui::DragValue::new(&mut self.wire.hoop_mm)
                            .range(10.0..=80.0)
                            .speed(0.2)
                            .fixed_decimals(0)
                            .suffix(" mm across"),
                    )
                    .on_hover_text("Inside size: bend it round something this size (a jar, a marker, a ring mandrel)");
                    egui::ComboBox::from_id_salt("hoop_gauge")
                        .selected_text(format!("{} ga", self.wire.hoop_gauge))
                        .show_ui(ui, |ui| {
                            for g in [16, 18, 20, 21, 22] {
                                ui.selectable_value(
                                    &mut self.wire.hoop_gauge,
                                    g,
                                    format!("{g} ga ({:.2} mm)", gauge_mm(g)),
                                );
                            }
                        })
                        .response
                        .on_hover_text("The hoop wire (half hard): 20 ga suits most ears; 18 ga is sturdier");
                    ui.radio_value(&mut self.wire.hoop_style, HoopStyle::Beaded, "Beaded")
                        .on_hover_text(HoopStyle::Beaded.label());
                    ui.radio_value(&mut self.wire.hoop_style, HoopStyle::Wrapped, "Wrapped")
                        .on_hover_text(HoopStyle::Wrapped.label());
                    if self.wire.hoop_style == HoopStyle::Wrapped {
                        egui::ComboBox::from_id_salt("hoop_wrap_gauge")
                            .selected_text(format!("{} ga wrap", self.wire.wrap_gauge))
                            .show_ui(ui, |ui| {
                                for g in [24, 26, 28, 30] {
                                    ui.selectable_value(
                                        &mut self.wire.wrap_gauge,
                                        g,
                                        format!("{g} ga ({:.2} mm)", gauge_mm(g)),
                                    );
                                }
                            })
                            .response
                            .on_hover_text("The thin wire that binds the beads on (dead soft)");
                        ui.add(
                            egui::DragValue::new(&mut self.wire.wrap_turns)
                                .range(1..=12)
                                .suffix(" turns"),
                        )
                        .on_hover_text("Turns round the hoop between beads, and at each end");
                    }
                }
                WireMode::Earrings => {
                    let cluster = self.wire.cluster() > 0;
                    let _ = ui
                        .add_enabled(
                            !cluster,
                            egui::Checkbox::new(&mut self.wire.headpin, "Bottom link on a head pin"),
                        )
                        .on_hover_text("The last link has one loop, at the top, and a head pin at the bottom")
                        .on_disabled_hover_text("With a cluster of dangles, the bottom link keeps its loop for them");
                    if self.wire.headpin && !cluster {
                        ui.radio_value(&mut self.wire.headpin_kind, HeadPinKind::Bought, "bought");
                        ui.radio_value(&mut self.wire.headpin_kind, HeadPinKind::Spiral, "spiral (hand-made)");
                    }
                    ui.separator();
                    ui.label("Ear wires:");
                    ui.radio_value(&mut self.wire.ear_wires, EarWireKind::Bought, "bought");
                    ui.radio_value(&mut self.wire.ear_wires, EarWireKind::Handmade, "hand-made");
                }
            }
            // Dangles: beads on head pins (their beads are set in the Dangle box below the links).
            ui.separator();
            ui.label("Dangles:");
            if self.wire.mode == WireMode::Chain {
                ui.add(
                    egui::DragValue::new(&mut self.wire.dangle_every)
                        .range(0..=8)
                        .prefix("every "),
                )
                .on_hover_text(
                    "A dangle at every join (1), every other join (2)… counted out from the middle; 0 for none",
                );
                ui.label(match self.wire.dangle_every {
                    0 => "(none)",
                    1 => "join",
                    _ => "joins",
                });
            } else {
                ui.add(
                    egui::DragValue::new(&mut self.wire.dangle_count)
                        .range(0..=MAX_DANGLES)
                        .suffix(" each"),
                )
                .on_hover_text(if self.wire.mode == WireMode::Hoops {
                    "Dangles hanging from the bottom of each hoop, between the beads"
                } else {
                    "A cluster of dangles from the bottom loop of each earring"
                });
            }
            let wanted = if self.wire.mode == WireMode::Chain {
                self.wire.dangle_every > 0
            } else {
                self.wire.dangle_count > 0
            };
            if wanted && self.wire.dangle.beads.is_empty() {
                ui.label(RichText::new("(add beads to the Dangle box)").color(Color32::from_rgb(190, 60, 30)));
            }
            let headpin_shown = self.wire.mode == WireMode::Earrings && self.wire.headpin && self.wire.cluster() == 0;
            if wanted && !headpin_shown {
                ui.radio_value(&mut self.wire.headpin_kind, HeadPinKind::Bought, "bought head pins");
                ui.radio_value(&mut self.wire.headpin_kind, HeadPinKind::Spiral, "spiral (hand-made)");
            }
        });

        // Row 2: the wire and how the links are joined.
        ui.horizontal_wrapped(|ui| {
            ui.label("Wire:");
            egui::ComboBox::from_id_salt("wire_metal")
                .selected_text(self.wire.metal.label())
                .show_ui(ui, |ui| {
                    for m in Metal::ALL {
                        ui.selectable_value(&mut self.wire.metal, m, m.label());
                    }
                });
            gauge_box(ui, "wire_gauge", &mut self.wire.gauge);
            egui::ComboBox::from_id_salt("wire_temper")
                .selected_text(self.wire.temper.label())
                .show_ui(ui, |ui| {
                    for t in Temper::ALL {
                        ui.selectable_value(&mut self.wire.temper, t, t.label());
                    }
                });
            ui.separator();
            ui.label("Loops:");
            ui.radio_value(&mut self.wire.loop_style, LoopStyle::Wrapped, "Wrapped");
            ui.radio_value(&mut self.wire.loop_style, LoopStyle::Simple, "Simple");
            ui.add(
                egui::DragValue::new(&mut self.wire.loop_mm)
                    .range(1.0..=15.0)
                    .speed(0.1)
                    .fixed_decimals(1)
                    .suffix(" mm"),
            )
            .on_hover_text("Inside diameter of each loop");
            if self.wire.loop_style == LoopStyle::Wrapped {
                ui.add(egui::DragValue::new(&mut self.wire.wraps).range(1..=8).suffix(" wraps"));
                ui.add(
                    egui::DragValue::new(&mut self.wire.grip_mm)
                        .range(0.0..=60.0)
                        .speed(0.5)
                        .fixed_decimals(0)
                        .prefix("+")
                        .suffix(" mm to hold"),
                )
                .on_hover_text("Extra wire per wrapped loop to hold while wrapping (trimmed off afterwards)");
            }
            if ui
                .add(colour_button("Show Me How…", AUTO_GOLD))
                .on_hover_text("Watch how this loop is made, step by step")
                .clicked()
            {
                self.anim_open = true;
                self.anim_source = AnimSource::Loop(self.wire.loop_style);
                self.anim_t = 0.0;
                self.anim_playing = true;
            }
            if self.wire.mode == WireMode::Hoops {
                return;
            }
            ui.separator();
            ui.label("Join:");
            ui.radio_value(&mut self.wire.connector, Connector::Direct, "Loop to loop");
            ui.radio_value(&mut self.wire.connector, Connector::JumpRing, "Jump rings");
            let _ = ui
                .radio_value(&mut self.wire.connector, Connector::Figure8, "Figure-8 links")
                .on_hover_text("Hand-made figure-8 links between the links (size on the Wire Parts tab)");
            if self.wire.connector == Connector::JumpRing {
                ui.add(
                    egui::DragValue::new(&mut self.wire.ring_mm)
                        .range(1.0..=20.0)
                        .speed(0.1)
                        .fixed_decimals(1)
                        .suffix(" mm"),
                )
                .on_hover_text("Inside diameter of the jump rings");
                gauge_box(ui, "ring_gauge", &mut self.wire.ring_gauge);
            }
        });

        // Row 3: automatic patterns, files and output.
        let mut auto = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(colour_button("Automatic Pattern", AUTO_GOLD))
                .on_hover_text(
                    "Make a starting link pattern from the beads in the chosen bead folder, \
                     in the chosen colours. Press again for another one.",
                )
                .clicked()
            {
                auto = true;
            }
            let current = ColourScheme::from_key(&self.settings.auto_colours).unwrap_or_default();
            egui::ComboBox::from_id_salt("wire_colour_scheme")
                .selected_text(current.label())
                .show_ui(ui, |ui| {
                    for scheme in ColourScheme::ALL {
                        if ui.selectable_label(current == scheme, scheme.label()).clicked() {
                            self.settings.auto_colours = scheme.key().to_string();
                            self.save_settings();
                        }
                    }
                })
                .response
                .on_hover_text("How automatic patterns pick bead colours (shared with the Main tab)");
            ui.separator();
            if ui.add(colour_button("Open Wire Design…", FILE_TAN)).clicked() {
                let dir = self.bookmarks_dir(false);
                if let Some(path) =
                    platform::pick_file(&ctx, Pick::WireDesign, Filter("Wire design", &["txt"]), dir.as_deref())
                {
                    self.open_wire(&path);
                    wire_label = Some("Wire: opened a design".into());
                }
            }
            if ui.add(colour_button("Save Wire Design As…", FILE_TAN)).clicked() {
                self.save_wire_as();
            }
            if ui.add(colour_button("Save Image", FILE_TAN)).clicked() {
                export = Some(false);
            }
            if ui.add(colour_button("Print / PDF", FILE_TAN)).clicked() {
                export = Some(true);
            }
            if ui.button("Copy List to Clipboard").clicked() {
                copy_text = true;
            }
            if ui
                .button("New")
                .on_hover_text("Clear the links (wire settings are kept)")
                .clicked()
            {
                self.wire.links.clear();
                self.wire.length_adjust = 0;
                self.wire_selected = 0;
                wire_label = Some("Wire: new (links cleared)".into());
            }
        });
        if auto {
            self.wire_auto();
            wire_label = Some("Wire: automatic pattern".into());
        }
        ui.separator();

        // What it takes to make it, and the drawing.
        let dr = self.wire.layout(&parts!(self), self.design.clasp, self.wire_view());
        let (text, pdf_lines) = self.wire_text_and_pdf_lines();
        if copy_text {
            ctx.copy_text(text.clone());
            self.status = "Wire Links list copied.".into();
        }

        let mut ops = Vec::new();
        let full = ui.available_size();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(380.0);
                ui.set_max_height(full.y);
                egui::ScrollArea::vertical()
                    .id_salt("wire_left")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.wire_links_list(ui, &mut ops);
                        ui.separator();
                        ui.add(
                            egui::TextEdit::multiline(&mut text.as_str())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
            ui.separator();
            let size = ui.available_size();
            paint_wire(
                ui,
                size,
                &mut self.images,
                &parts!(self),
                &dr,
                self.settings.show_grid,
                self.settings.background,
            );
        });
        for op in ops {
            if matches!(op, WireOp::MoveBead(..)) {
                wire_label = Some("Wire: bead moved".into());
            }
            self.wire_link_op(op);
        }

        match export {
            Some(false) => self.wire_save_image(&ctx, &dr),
            Some(true) => self.wire_print(&ctx, &dr, pdf_lines),
            None => {}
        }
        self.wire_frame_end(&ctx, before, wire_label);
    }

    /// End of a frame on the Wire Links or Wire Parts tab: an undo step for any
    /// change to the wire design, the autosave, and the Show Me How window.
    fn wire_frame_end(&mut self, ctx: &egui::Context, before: WireDesign, wire_label: Option<String>) {
        if self.wire != before {
            self.wire_unsaved = true;
            // One undo step per change; a drag (e.g. the length) is one step.
            let label = wire_label.unwrap_or_else(|| self.wire.describe_change(&before));
            let dragging = ctx.dragged_id().is_some();
            self.push_wire_undo(before, label, dragging);
        } else if !ctx.input(|i| i.pointer.any_down()) {
            // A finished drag: the next drag of the same control is a new step.
            if self.merge_label.as_deref().is_some_and(|l| l.starts_with("Wire:")) {
                self.merge_label = None;
            }
        }
        // Written once a drag or click has finished, not on every frame of it.
        if self.wire_unsaved && !ctx.input(|i| i.pointer.any_down()) {
            self.save_wire_autosave();
        }
        if self.anim_open {
            self.wire_anim_window(ctx);
        }
        if self.turn_open {
            self.turn_window(ctx);
        }
    }

    /// Wire Parts: the hand-made components (and the two loops), each with its
    /// size, the wire to cut, a drawing, the steps, Show Me How, and a button
    /// to use it in the Wire Links design.
    fn wire_parts_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let before = self.wire.clone();
        let mut wire_label: Option<String> = None;
        let mut show_me = false;
        let list = parts_list();
        self.parts_selected = self.parts_selected.min(list.len() - 1);
        let source = list[self.parts_selected];
        ui.horizontal_top(|ui| {
            // The list.
            ui.vertical(|ui| {
                ui.set_width(230.0);
                ui.label(RichText::new("Wire Parts").strong().size(16.0));
                ui.label(
                    RichText::new("Hand-made pieces, sized for the wire chosen on the Wire Links tab.").small(),
                );
                ui.add_space(6.0);
                let mut group = "";
                for (i, src) in list.iter().enumerate() {
                    if source_group(*src) != group {
                        group = source_group(*src);
                        ui.add_space(4.0);
                        ui.label(RichText::new(group).small().strong());
                    }
                    if ui.selectable_label(self.parts_selected == i, source_name(*src)).clicked() {
                        self.parts_selected = i;
                    }
                }
            });
            ui.separator();
            // The chosen part.
            ui.vertical(|ui| {
                ui.label(RichText::new(source_name(source)).strong().size(18.0));
                let (frame, captions, info) = match source {
                    AnimSource::Part(kind) => {
                        ui.label(kind.about());
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| self.part_size_controls(ui, kind));
                        let p = self.wire.part_in(kind, &self.catalog);
                        let anim = PathAnimation::new(&p, self.wire.metal);
                        let info = match kind {
                            PartKind::SpiralHeadPin => format!(
                                "{} ga ({:.2} mm) wire. The spiral takes {:.2} in ({:.0} mm); add the beads and the loop at the top.",
                                p.gauge,
                                p.d(),
                                p.wire_mm() / 25.4,
                                p.wire_mm()
                            ),
                            _ => format!(
                                "{} ga ({:.2} mm) wire. Cut {:.2} in ({:.0} mm) for each; it is {:.0} mm long when made.",
                                p.gauge,
                                p.d(),
                                p.wire_mm() / 25.4,
                                p.wire_mm(),
                                p.extent()
                            ),
                        };
                        let caps = p.steps().into_iter().map(|s| s.caption).collect::<Vec<_>>();
                        (anim.finished(), caps, info)
                    }
                    AnimSource::Loop(style) => {
                        ui.label(
                            "Made at both ends of every link on the Wire Links tab. Its size, the wraps and the wire are set there.",
                        );
                        let anim = LoopAnimation::new(&self.wire, style);
                        let caps = anim.steps.iter().map(|s| s.caption.clone()).collect::<Vec<_>>();
                        let info = format!(
                            "Each loop takes about {:.2} in ({:.0} mm) of wire.",
                            self.wire.loop_wire_mm() / 25.4,
                            self.wire.loop_wire_mm()
                        );
                        (anim.frame(anim.duration()), caps, info)
                    }
                    AnimSource::Stone => {
                        let a = StoneAnimation::new(&self.wire.stone, self.wire.metal);
                        (self.wire.stone.drawing(self.wire.metal), a.captions, String::new())
                    }
                    AnimSource::Ring => {
                        let a = RingAnimation::new(&self.wire.ring, self.wire.metal);
                        (a.frame(self.wire.ring.duration()), a.captions, String::new())
                    }
                    AnimSource::Links => {
                        // (Not in this list; the Chain Links tab starts its own.)
                        let a = LinksAnimation::chain(&self.links);
                        (a.frame(a.duration()), a.captions.clone(), String::new())
                    }
                };
                ui.label(info);
                ui.add_space(4.0);

                // The finished piece.
                let size = Vec2::new(ui.available_width().min(560.0), 260.0);
                let (resp, painter) = ui.allocate_painter(size, Sense::hover());
                let area = resp.rect;
                painter.rect_filled(area, 6.0, Color32::WHITE);
                if let Some(fit) = anim_frame_bounds(&frame)
                    .and_then(|b| Fit::for_box(b, area.width() as f64, area.height() as f64, 18.0))
                {
                    paint_anim_frame(&painter, area, &frame, fit, None, Zoom3d::FIT);
                }
                ui.add_space(4.0);

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(colour_button("Show Me How…", AUTO_GOLD))
                        .on_hover_text("Watch it being made, step by step")
                        .clicked()
                    {
                        show_me = true;
                    }
                    if let AnimSource::Part(kind) = source {
                        let w = &self.wire;
                        let (label, used) = match kind {
                            PartKind::Figure8 => ("Use between the links", w.connector == Connector::Figure8),
                            PartKind::EarWire => ("Use for earrings", w.ear_wires == EarWireKind::Handmade),
                            PartKind::SpiralHeadPin => (
                                "Use at the bottom of earrings",
                                w.headpin && w.headpin_kind == HeadPinKind::Spiral,
                            ),
                            k => match (ClaspKind::using(k), EyeKind::of(k)) {
                                (Some(c), _) => (
                                    if c == ClaspKind::Toggle { "Use the toggle as the clasp" } else { "Use as the clasp" },
                                    w.use_clasp && w.clasp_kind == c,
                                ),
                                (None, Some(e)) => (
                                    "Use as the eye of the hook clasp",
                                    w.use_clasp && w.clasp_kind.hook().is_some() && w.eye_kind == e,
                                ),
                                _ => ("", true),
                            },
                        };
                        if used {
                            ui.label(RichText::new("In your Wire Links design").color(Color32::from_rgb(40, 130, 60)));
                        } else if ui.add(colour_button(label, PATTERN_BLUE)).clicked() {
                            let w = &mut self.wire;
                            match kind {
                                PartKind::Figure8 => w.connector = Connector::Figure8,
                                PartKind::EarWire => {
                                    w.mode = WireMode::Earrings;
                                    w.ear_wires = EarWireKind::Handmade;
                                }
                                PartKind::SpiralHeadPin => {
                                    w.mode = WireMode::Earrings;
                                    w.headpin = true;
                                    w.headpin_kind = HeadPinKind::Spiral;
                                }
                                k => {
                                    w.mode = WireMode::Chain;
                                    w.use_clasp = true;
                                    if let Some(c) = ClaspKind::using(k) {
                                        w.clasp_kind = c;
                                    }
                                    if let Some(e) = EyeKind::of(k) {
                                        w.eye_kind = e;
                                        if w.clasp_kind.hook().is_none() {
                                            w.clasp_kind = ClaspKind::HookEye;
                                        }
                                    }
                                }
                            }
                            wire_label = Some(format!("Wire: use the {}", kind.label()));
                            self.status = format!("{} is now in your Wire Links design.", kind.label());
                        }
                    }
                });

                // How to make it.
                ui.separator();
                ui.label(RichText::new("How to make it").strong());
                egui::ScrollArea::vertical().id_salt("part_steps").show(ui, |ui| {
                    for (i, c) in captions.iter().enumerate() {
                        ui.label(format!("{}. {}", i + 1, c));
                    }
                });
            });
        });
        if show_me {
            self.anim_source = source;
            self.anim_open = true;
            self.anim_t = 0.0;
            self.anim_playing = true;
        }
        self.wire_frame_end(&ctx, before, wire_label);
    }

    /// The stone picture for the Stone Wraps drawing and animation, redrawn
    /// when the stone changes (but not while a size is being dragged).
    fn stone_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let st = &self.wire.stone;
        let fresh = self.stone_tex.as_ref().is_some_and(|(drawn, _)| {
            drawn.shape == st.shape
                && drawn.width_mm == st.width_mm
                && drawn.height_mm == st.height_mm
                && drawn.thick_mm == st.thick_mm
                && drawn.look == st.look
                && drawn.seed == st.seed
        });
        let busy = ctx.input(|i| i.pointer.any_down());
        if !fresh && (!busy || self.stone_tex.is_none()) {
            let img = st.stone_picture();
            let colour =
                egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.pixels);
            match &mut self.stone_tex {
                Some((drawn, t)) => {
                    t.set(colour, egui::TextureOptions::LINEAR);
                    *drawn = st.clone();
                }
                None => {
                    let t = ctx.load_texture("stone_wrap", colour, egui::TextureOptions::LINEAR);
                    self.stone_tex = Some((st.clone(), t));
                }
            }
        }
        self.stone_tex.as_ref().map(|(_, t)| t.id())
    }

    /// Stone Wraps: a cabochon in a wire frame. The stone's size, shape and
    /// look, the frame, a drawing, what to cut and buy, the steps, and Show Me How.
    fn stone_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let before = self.wire.clone();
        let mut show_me = false;
        let mut export: Option<bool> = None;
        let mut copy_text = false;
        let mut save_copy = false;
        let mut toggle_pendant: Option<bool> = None;
        let mut toggle_chain: Option<bool> = None;
        let report = self.wire.stone.report(self.wire.metal);
        let mut text = report.text();
        if !self.inventory.is_empty() {
            let costs = self.inventory.cost(&report.items);
            let cur = &self.settings.currency;
            let total: f64 = costs.iter().map(|l| l.cost()).sum();
            text += &format!("\nCost: {cur}{total:.2}\n");
            for l in costs.iter().filter(|l| l.to_buy > 0) {
                text += &format!("  Buy {} x {}\n", l.to_buy, inventory::base_name(&l.name));
            }
        }
        let full = ui.available_size();
        ui.horizontal_top(|ui| {
            // Settings.
            ui.vertical(|ui| {
                ui.set_width(330.0);
                ui.set_max_height(full.y);
                egui::ScrollArea::vertical()
                    .id_salt("stone_left")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Stone Wraps").strong().size(16.0));
                        ui.horizontal(|ui| {
                            ui.label("Style:");
                            let old = self.wire.stone.style;
                            let style = &mut self.wire.stone.style;
                            egui::ComboBox::from_id_salt("stone_style")
                                .selected_text(style.label())
                                .show_ui(ui, |ui| {
                                    for s in WrapStyle::ALL {
                                        ui.selectable_value(style, s, s.label());
                                    }
                                });
                            if self.wire.stone.style != old {
                                self.wire.stone.suit_style(old);
                            }
                        });
                        let style = self.wire.stone.style;
                        let cage = style == WrapStyle::Cage;
                        let freeform = style == WrapStyle::Freeform;
                        let drilled = style.drilled();
                        ui.label(
                            RichText::new(match style {
                                WrapStyle::Briolette => {
                                    "A stone drilled side to side across its top. The wire goes through, both ends \
                                     come up into a triangle, and the long end makes a wrapped loop."
                                }
                                WrapStyle::Drop => {
                                    "A stone drilled front to back near its top. The ends come up over the front and \
                                     back, meet above it, and the long end makes a wrapped loop."
                                }
                                WrapStyle::Cage => {
                                    "Wires crossed into a star under the stone, their ribs brought up over the \
                                     front and back and gathered above it, with belts of thin wire round the middle."
                                }
                                WrapStyle::Freeform => {
                                    "Wires laid across the back and wrapped round the stone in loose, curving \
                                     crossings over the front and back, a different pattern each time."
                                }
                                WrapStyle::Frame => {
                                    "A flat-backed stone held by a frame of square wires, bound with half-round \
                                     wire, with prongs, a bail and spirals at the top."
                                }
                                WrapStyle::Tree => {
                                    "No stone: a ring of wire with a tree of twisted thin wires inside it, roots \
                                     at the bottom and branches wrapped round the top, with bead chips for leaves."
                                }
                            })
                            .small(),
                        );
                        ui.add_space(6.0);
                        let st = &mut self.wire.stone;
                        if style.stoneless() {
                            ui.label(RichText::new("The tree").strong());
                            egui::Grid::new("tree_grid")
                                .num_columns(2)
                                .spacing([8.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label("Ring:");
                                    ui.horizontal(|ui| {
                                        num_pick(ui, "pick_st_width_mm_1", &mut st.width_mm, &[25.0, 30.0, 35.0, 40.0, 45.0, 50.0], 1.0, (20.0, 80.0), 0, "", " mm across")
                                        .on_hover_text("Inside size: bend it round something this size");
                                        egui::ComboBox::from_id_salt("tree_ring_gauge")
                                            .selected_text(format!("{} ga", st.ring_gauge))
                                            .show_ui(ui, |ui| {
                                                for g in [14, 16, 18, 20] {
                                                    ui.selectable_value(
                                                        &mut st.ring_gauge,
                                                        g,
                                                        format!("{g} ga ({:.2} mm)", gauge_mm(g)),
                                                    );
                                                }
                                            })
                                            .response
                                            .on_hover_text("The ring wire: round, half hard");
                                    });
                                    ui.end_row();
                                    ui.label("Tree wire:");
                                    ui.horizontal(|ui| {
                                        num_pick_u(ui, "pick_st_tree_wires_2", &mut st.tree_wires, &[4, 6, 8, 10, 12], (3, 16), " wires")
                                            .on_hover_text(
                                                "Each is folded over the bottom of the ring, so makes two branch ends",
                                            );
                                        egui::ComboBox::from_id_salt("tree_gauge")
                                            .selected_text(format!("{} ga", st.tree_gauge))
                                            .show_ui(ui, |ui| {
                                                for g in [24, 26, 28, 30] {
                                                    ui.selectable_value(
                                                        &mut st.tree_gauge,
                                                        g,
                                                        format!("{g} ga ({:.2} mm)", gauge_mm(g)),
                                                    );
                                                }
                                            })
                                            .response
                                            .on_hover_text("The thin tree wire: round, dead soft");
                                    });
                                    ui.end_row();
                                    ui.label("Leaves:");
                                    ui.horizontal(|ui| {
                                        num_pick_u(ui, "pick_st_leaves_3", &mut st.leaves, &[0, 1, 2, 3], (0, 3), " chips each")
                                            .on_hover_text(
                                                "Bead chips threaded on each branch end, near the ring (0 for none)",
                                            );
                                        egui::ComboBox::from_id_salt("tree_look")
                                            .selected_text(st.look_name())
                                            .show_ui(ui, |ui| {
                                                for (i, p) in PRESETS.iter().enumerate() {
                                                    ui.selectable_value(&mut st.look, i, p.name);
                                                }
                                            });
                                        if ui
                                            .button("New pattern")
                                            .on_hover_text("Move the leaves about")
                                            .clicked()
                                        {
                                            st.wrap_seed = st.wrap_seed.wrapping_add(1);
                                        }
                                    });
                                    ui.end_row();
                                    ui.label("Bail:");
                                    ui.horizontal(|ui| {
                                        num_pick(ui, "pick_st_bail_mm_4", &mut st.bail_mm, &[3.0, 4.0, 5.0, 6.0], 0.5, (2.0, 12.0), 1, "", " mm loop");
                                        num_pick_u(ui, "pick_st_wraps_5", &mut st.wraps, &[2, 3, 4, 5, 6, 8], (2, 8), " wraps");
                                    });
                                    ui.end_row();
                                    ui.label("Metal:");
                                    egui::ComboBox::from_id_salt("stone_metal_tree")
                                        .selected_text(self.wire.metal.label())
                                        .show_ui(ui, |ui| {
                                            for m in Metal::ALL {
                                                ui.selectable_value(&mut self.wire.metal, m, m.label());
                                            }
                                        });
                                    ui.end_row();
                                });
                            ui.label(
                                RichText::new(
                                    "Ring 18 ga, tree 26 ga suits a 40 mm ring; use 28 ga for many wires. The metal \
                                     is shared with Wire Links.",
                                )
                                .small(),
                            );
                        } else {
                            ui.label(RichText::new("The stone").strong());
                            egui::Grid::new("stone_grid")
                                .num_columns(2)
                                .spacing([8.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label("Shape:");
                                    egui::ComboBox::from_id_salt("stone_shape")
                                        .selected_text(st.shape.label())
                                        .show_ui(ui, |ui| {
                                            for sh in StoneShape::ALL {
                                                ui.selectable_value(&mut st.shape, sh, sh.label());
                                            }
                                        });
                                    ui.end_row();
                                    ui.label("Size:");
                                    ui.horizontal(|ui| {
                                        num_pick(ui, "pick_st_width_mm_6", &mut st.width_mm, &[10.0, 12.0, 13.0, 15.0, 18.0, 20.0, 22.0, 25.0, 30.0, 35.0, 40.0], 1.0, (8.0, 80.0), 0, "", " mm across");
                                        num_pick(ui, "pick_st_height_mm_7", &mut st.height_mm, &[10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 25.0, 30.0, 40.0], 1.0, (8.0, 80.0), 0, "", " mm tall");
                                    });
                                    ui.end_row();
                                    ui.label("Thickness:");
                                    num_pick(ui, "pick_st_thick_mm_8", &mut st.thick_mm, &[2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0], 0.5, (1.0, 20.0), 1, "", " mm")
                                    .on_hover_text(if drilled {
                                        "Front to back"
                                    } else {
                                        "How high the dome is, back to top"
                                    });
                                    ui.end_row();
                                    ui.label("Look:");
                                    ui.horizontal(|ui| {
                                        egui::ComboBox::from_id_salt("stone_look")
                                            .selected_text(st.look_name())
                                            .show_ui(ui, |ui| {
                                                for (i, p) in PRESETS.iter().enumerate() {
                                                    ui.selectable_value(&mut st.look, i, p.name);
                                                }
                                            });
                                        if ui
                                            .button("New pattern")
                                            .on_hover_text("The same colours, a different stone")
                                            .clicked()
                                        {
                                            st.seed = st.seed.wrapping_add(1);
                                        }
                                    });
                                    ui.end_row();
                                });
                            if st.width_mm == st.height_mm && st.shape == StoneShape::Oval {
                                ui.label(RichText::new("Same width and height: a round stone.").small());
                            }

                            ui.add_space(6.0);
                            if drilled {
                                ui.label(RichText::new("The wrap").strong());
                                egui::Grid::new("drilled_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label("Wire:");
                                        gauge_box(ui, "stone_drop_gauge", &mut st.drop_gauge);
                                        ui.end_row();
                                        ui.label("Hole:");
                                        num_pick(ui, "pick_st_drill_mm_9", &mut st.drill_mm, &[1.5, 2.0, 2.5, 3.0, 4.0], 0.5, (1.0, 8.0), 1, "", " mm below the top")
                                        .on_hover_text(
                                            "Where the drill hole is: its middle, measured from the top of the stone",
                                        );
                                        ui.end_row();
                                        ui.label("Loop:");
                                        num_pick(ui, "pick_st_bail_mm_10", &mut st.bail_mm, &[2.0, 3.0, 4.0, 5.0, 6.0], 0.5, (2.0, 12.0), 1, "", " mm inside")
                                        .on_hover_text("The wrapped loop the necklace goes through");
                                        ui.end_row();
                                        ui.label("Neck wraps:");
                                        num_pick_u(ui, "pick_st_wraps_11", &mut st.wraps, &[2, 3, 4, 5, 6, 8], (2, 8), " turns")
                                            .on_hover_text("Round the neck under the loop");
                                        ui.end_row();
                                        ui.label("Cap:");
                                        ui.checkbox(&mut st.cap, "Wrapped cap").on_hover_text(
                                            "Keep wrapping down over the triangle and the top of the stone",
                                        );
                                        ui.end_row();
                                        ui.label("Stone:");
                                        ui.checkbox(&mut st.faceted, "Faceted");
                                        ui.end_row();
                                        ui.label("Metal:");
                                        egui::ComboBox::from_id_salt("stone_metal_drilled")
                                            .selected_text(self.wire.metal.label())
                                            .show_ui(ui, |ui| {
                                                for m in Metal::ALL {
                                                    ui.selectable_value(&mut self.wire.metal, m, m.label());
                                                }
                                            });
                                        ui.end_row();
                                    });
                                ui.label(
                                RichText::new(
                                    "Round wire, half hard: 24 ga suits most stones; use 26 ga if the hole is very \
                                     small. The metal is shared with Wire Links.",
                                )
                                .small(),
                            );
                            } else {
                                ui.label(
                                    RichText::new(match style {
                                        WrapStyle::Cage => "The cage",
                                        WrapStyle::Freeform => "The wrap",
                                        _ => "The frame",
                                    })
                                    .strong(),
                                );
                                egui::Grid::new("frame_grid")
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(match style {
                                            WrapStyle::Cage => "Cage wires:",
                                            WrapStyle::Freeform => "Wrapping wires:",
                                            _ => "Frame wires:",
                                        });
                                        ui.horizontal(|ui| {
                                            let range = if freeform { 1..=3 } else { 2..=4 };
                                            st.frame_wires = st.frame_wires.clamp(*range.start(), *range.end());
                                            for n in range {
                                                ui.radio_value(&mut st.frame_wires, n, n.to_string());
                                            }
                                            if cage {
                                                ui.label(format!("({} ribs)", 2 * st.frame_wires.clamp(2, 4)));
                                            }
                                        });
                                        ui.end_row();
                                        ui.label(match style {
                                            WrapStyle::Cage => "Cage wire:",
                                            WrapStyle::Freeform => "Wrapping wire:",
                                            _ => "Frame wire:",
                                        });
                                        gauge_box(ui, "stone_frame_gauge", &mut st.frame_gauge);
                                        ui.end_row();
                                        ui.label(if cage {
                                            "Binding and belt wire:"
                                        } else {
                                            "Binding wire:"
                                        });
                                        gauge_box(ui, "stone_bind_gauge", &mut st.bind_gauge);
                                        ui.end_row();
                                        if freeform {
                                            ui.label("Binding turns:");
                                            num_pick_u(ui, "pick_st_wraps_12", &mut st.wraps, &[2, 3, 4, 5, 6, 8], (2, 8), " turns")
                                                .on_hover_text("Round the ends above the stone");
                                            ui.end_row();
                                            ui.label("Crossings each way:");
                                            ui.horizontal(|ui| {
                                                for n in 1..=3 {
                                                    ui.radio_value(&mut st.loops, n, n.to_string());
                                                }
                                                ui.label(format!(
                                                    "each wire ({} crossings in all, half front, half back)",
                                                    2 * st.loops.clamp(1, 3)
                                                ));
                                            });
                                            ui.end_row();
                                            ui.label("Front spiral:");
                                            ui.checkbox(&mut st.front_spiral, "A flat spiral on the front");
                                            ui.end_row();
                                            ui.label("Pattern:");
                                            if ui
                                                .button("New wrap pattern")
                                                .on_hover_text(
                                                    "Another way round the stone: every freeform piece is different",
                                                )
                                                .clicked()
                                            {
                                                st.wrap_seed = st.wrap_seed.wrapping_add(1);
                                            }
                                            ui.end_row();
                                        } else if cage {
                                            ui.label("Binding turns:");
                                            num_pick_u(ui, "pick_st_wraps_13", &mut st.wraps, &[2, 3, 4, 5, 6, 8], (2, 8), " turns")
                                                .on_hover_text(
                                                    "At the crossing under the stone, and round the ends above it",
                                                );
                                            ui.end_row();
                                            ui.label("Belts:");
                                            ui.horizontal(|ui| {
                                                for n in 0..=2 {
                                                    ui.radio_value(&mut st.belts, n, n.to_string());
                                                }
                                            })
                                            .response
                                            .on_hover_text(
                                                "Thin wire round the stone's middle, looped once round each rib",
                                            );
                                            ui.end_row();
                                        } else {
                                            ui.label("Bindings:");
                                            ui.horizontal(|ui| {
                                                for n in [3, 5, 7] {
                                                    ui.radio_value(&mut st.bindings, n, n.to_string());
                                                }
                                                num_pick_u(ui, "pick_st_wraps_14", &mut st.wraps, &[2, 3, 4, 5, 6, 8], (2, 8), " turns each");
                                            });
                                            ui.end_row();
                                            ui.label("Prongs:");
                                            ui.horizontal(|ui| {
                                                for n in 0..=3 {
                                                    ui.radio_value(&mut st.prongs, n, n.to_string());
                                                }
                                                ui.label("each side");
                                            });
                                            ui.end_row();
                                        }
                                        ui.label("Bail:");
                                        ui.horizontal(|ui| {
                                            ui.radio_value(&mut st.bail_split, true, "Around a bead").on_hover_text(
                                            "The two wires go up apart, one each side of the necklace's centre bead",
                                        );
                                            ui.radio_value(&mut st.bail_split, false, "Together")
                                                .on_hover_text("The two wires go up side by side");
                                        });
                                        ui.end_row();
                                        if st.bail_split {
                                            ui.label("Centre bead:");
                                            num_pick(ui, "pick_st_bail_bead_mm_15", &mut st.bail_bead_mm, &[4.0, 6.0, 8.0, 10.0, 12.0], 0.5, (3.0, 20.0), 1, "", " mm")
                                            .on_hover_text("The necklace bead that sits between the two bail wires");
                                            ui.end_row();
                                        }
                                        ui.label("Bail rod:");
                                        num_pick(ui, "pick_st_bail_mm_16", &mut st.bail_mm, &[2.0, 3.0, 4.0, 5.0, 6.0], 0.5, (2.0, 12.0), 1, "", " mm")
                                    .on_hover_text(
                                        "The rod the bail wires are folded over, so the hole the necklace goes through",
                                    );
                                        ui.end_row();
                                        ui.label("Metal:");
                                        egui::ComboBox::from_id_salt("stone_metal")
                                            .selected_text(self.wire.metal.label())
                                            .show_ui(ui, |ui| {
                                                for m in Metal::ALL {
                                                    ui.selectable_value(&mut self.wire.metal, m, m.label());
                                                }
                                            });
                                        ui.end_row();
                                    });
                                ui.label(
                                RichText::new(if cage {
                                    "Cage wire is round and half hard; binding and belt wire is round and dead soft. \
                                 The metal is shared with Wire Links."
                                } else if freeform {
                                    "Wrapping wire is round and half hard; binding wire is round and dead soft. \
                                 The metal is shared with Wire Links."
                                } else {
                                    "Frame wire is square and half hard; binding wire is half-round and dead soft. \
                                 The metal is shared with Wire Links."
                                })
                                .small(),
                            );
                                if self.wire.stone.bind_gauge <= self.wire.stone.frame_gauge {
                                    ui.label(
                                RichText::new(
                                    "The binding wire is usually thinner than the frame or cage wire (a higher gauge).",
                                )
                                .color(Color32::from_rgb(190, 60, 30)),
                            );
                                }
                            }
                        }
                        if ui.button("Back to the usual settings").clicked() {
                            let keep = (self.wire.stone.look, self.wire.stone.seed, self.wire.stone.style);
                            self.wire.stone = StoneWrap::default();
                            (self.wire.stone.look, self.wire.stone.seed, self.wire.stone.style) = keep;
                            self.wire.stone.suit_style(WrapStyle::Frame);
                        }

                        // What to cut and buy, and the steps.
                        ui.separator();
                        ui.add(
                            egui::TextEdit::multiline(&mut text.as_str())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
            ui.separator();
            // The drawing and the buttons.
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(colour_button("Show Me How…", AUTO_GOLD))
                        .on_hover_text("Watch it being made, step by step")
                        .clicked()
                    {
                        show_me = true;
                    }
                    if ui
                        .add(colour_button("Turn it in 3D…", AUTO_GOLD))
                        .on_hover_text("See the finished piece from any side: drag to turn it")
                        .clicked()
                    {
                        self.turn_ring = false;
                        self.turn_open = true;
                    }
                    if ui.add(colour_button("Save Image", FILE_TAN)).clicked() {
                        export = Some(false);
                    }
                    if ui.add(colour_button("Print / PDF", FILE_TAN)).clicked() {
                        export = Some(true);
                    }
                    if ui.button("Copy List to Clipboard").clicked() {
                        copy_text = true;
                        self.status = "Stone Wraps list copied.".into();
                    }
                    if ui
                        .button("Save a Copy as Pendant")
                        .on_hover_text(
                            "Keep this piece as a pendant of its own (a new picture each time), \
                             to pick later on the Pendants tab",
                        )
                        .clicked()
                    {
                        save_copy = true;
                    }
                });
                let mut on_chain = self.wire.pendant.as_deref() == Some(STONE_PENDANT);
                let mut on = self.stone_on_necklace();
                if ui
                    .checkbox(&mut on, "Hang on my necklace")
                    .on_hover_text(
                        "Use this piece as the pendant on your strung design. It follows every change \
                         you make here.",
                    )
                    .changed()
                {
                    toggle_pendant = Some(on);
                }
                if ui
                    .checkbox(&mut on_chain, "Hang on my Wire Links chain")
                    .on_hover_text(
                        "Use this piece as the pendant in the middle of your Wire Links chain. It follows every \
                         change you make here.",
                    )
                    .changed()
                {
                    toggle_chain = Some(on_chain);
                }
                let (drop, width) = self.wire.stone.size_mm();
                ui.label(format!(
                    "{:.1} cm from the top of the bail, {:.1} cm across ({:.2} x {:.2} in).",
                    drop / 10.0,
                    width / 10.0,
                    drop / 25.4,
                    width / 25.4
                ));
                let tex = self.stone_texture(&ctx);
                let frame = self.wire.stone.drawing(self.wire.metal);
                let size = Vec2::new(ui.available_width(), ui.available_height().max(200.0));
                let (resp, painter) = ui.allocate_painter(size, Sense::hover());
                let area = resp.rect;
                painter.rect_filled(area, 6.0, Color32::WHITE);
                if let Some(fit) = anim_frame_bounds(&frame)
                    .and_then(|b| Fit::for_box(b, area.width() as f64, area.height() as f64, 24.0))
                {
                    paint_anim_frame(&painter, area, &frame, fit, tex, Zoom3d::FIT);
                }
            });
        });
        if copy_text {
            ctx.copy_text(text);
        }
        if show_me {
            self.anim_source = AnimSource::Stone;
            self.anim_open = true;
            self.anim_t = 0.0;
            self.anim_playing = true;
        }
        if save_copy {
            self.stone_save_pendant_copy();
        }
        match toggle_chain {
            Some(true) => {
                if self.stone_pendant_ready() {
                    self.wire.mode = WireMode::Chain;
                    self.wire.pendant = Some(STONE_PENDANT.to_string());
                    self.status = "The Stone Wraps piece hangs from the middle of your Wire Links chain. \
                                   It follows your changes here."
                        .into();
                }
            }
            Some(false) => {
                self.wire.pendant = None;
                self.status = "The Stone Wraps piece is off the Wire Links chain.".into();
            }
            None => {}
        }
        match toggle_pendant {
            Some(true) => self.stone_hang_on_necklace(),
            Some(false) => {
                self.push_undo();
                self.design.use_pendant = false;
                self.dirty = true;
                self.draw_design();
                self.status = "The Stone Wraps piece is off the necklace.".into();
            }
            None => {}
        }
        match export {
            Some(false) => self.stone_save_image(),
            Some(true) => self.stone_print(),
            None => {}
        }
        self.wire_frame_end(&ctx, before, None);
    }

    /// The ring's stone picture (wrapped stone ring) as a texture.
    fn ring_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let st = &self.wire.ring.stone;
        let fresh = self.ring_tex.as_ref().is_some_and(|(drawn, _)| {
            drawn.shape == st.shape
                && drawn.width_mm == st.width_mm
                && drawn.height_mm == st.height_mm
                && drawn.thick_mm == st.thick_mm
                && drawn.look == st.look
                && drawn.seed == st.seed
        });
        let busy = ctx.input(|i| i.pointer.any_down());
        if !fresh && (!busy || self.ring_tex.is_none()) {
            let img = st.stone_picture();
            let colour =
                egui::ColorImage::from_rgba_unmultiplied([img.width as usize, img.height as usize], &img.pixels);
            match &mut self.ring_tex {
                Some((drawn, t)) => {
                    t.set(colour, egui::TextureOptions::LINEAR);
                    *drawn = st.clone();
                }
                None => {
                    let t = ctx.load_texture("ring_stone", colour, egui::TextureOptions::LINEAR);
                    self.ring_tex = Some((st.clone(), t));
                }
            }
        }
        self.ring_tex.as_ref().map(|(_, t)| t.id())
    }

    /// The Rings & Bangles tab: wire rings, bangles and cuffs, drawn in 3D.
    fn rings_tab(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let before = self.wire.clone();
        let mut show_me = false;
        let mut save_image = false;
        let mut copy_text = false;
        let report = self.wire.ring.report(self.wire.metal);
        let mut text = report.text();
        if !self.inventory.is_empty() {
            let costs = self.inventory.cost(&report.items);
            let cur = &self.settings.currency;
            let total: f64 = costs.iter().map(|l| l.cost()).sum();
            text += &format!("\nCost: {cur}{total:.2}\n");
            for l in costs.iter().filter(|l| l.to_buy > 0) {
                text += &format!("  Buy {} x {}\n", l.to_buy, inventory::base_name(&l.name));
            }
        }
        let full = ui.available_size();
        ui.horizontal_top(|ui| {
            // Settings.
            ui.vertical(|ui| {
                ui.set_width(330.0);
                ui.set_max_height(full.y);
                egui::ScrollArea::vertical()
                    .id_salt("rings_left")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Rings, bangles and cuffs").strong().size(16.0));
                        let r = &mut self.wire.ring;
                        ui.horizontal(|ui| {
                            ui.label("Style:");
                            let mut pick = r.style;
                            egui::ComboBox::from_id_salt("ring_style")
                                .selected_text(r.style.label())
                                .width(200.0)
                                .show_ui(ui, |ui| {
                                    for (head, list) in [
                                        ("Rings", &RingStyle::RINGS[..]),
                                        ("Bangles", &RingStyle::BANGLES[..]),
                                        ("Cuffs", &RingStyle::CUFFS[..]),
                                    ] {
                                        ui.label(RichText::new(head).strong().small());
                                        for &s in list {
                                            ui.selectable_value(&mut pick, s, format!("   {}", s.label()));
                                        }
                                    }
                                });
                            if pick != r.style {
                                r.set_style(pick);
                            }
                        });
                        ui.label(RichText::new(r.style.about()).small());
                        ui.add_space(6.0);
                        let bracelet = r.style.is_bracelet();
                        egui::Grid::new("ring_grid")
                            .num_columns(2)
                            .spacing([8.0, 4.0])
                            .show(ui, |ui| {
                                if bracelet {
                                    ui.label("Wrist:");
                                    num_pick(ui, "pick_r_wrist_26", &mut r.wrist_in, &[5.5, 5.75, 6.0, 6.25, 6.5, 6.75, 7.0, 7.25, 7.5, 7.75, 8.0, 8.5], 0.25, (5.0, 9.0), 2, "", " in")
                                        .on_hover_text("Measure round the wrist, snugly, just above the wrist bone");
                                    r.wrist_in = (r.wrist_in * 8.0).round() / 8.0;
                                    ui.end_row();
                                    ui.label("");
                                    ui.label(RichText::new(r.size_text()).small());
                                    ui.end_row();
                                } else {
                                    ui.label("Size:");
                                    ui.horizontal(|ui| {
                                        num_pick(ui, "pick_r_size_17", &mut r.size, &[3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5, 7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0, 10.5, 11.0, 11.5, 12.0, 12.5, 13.0, 13.5, 14.0, 14.5, 15.0], 0.25, (3.0, 15.0), 2, "US ", "")
                                        .on_hover_text("US ring size, in quarter sizes");
                                        r.size = (r.size * 4.0).round() / 4.0;
                                        let inside = r.inside_mm();
                                        ui.label(format!("{:.1} mm inside, EU {:.0}", inside, inside * std::f64::consts::PI));
                                    });
                                    ui.end_row();
                                }
                                ui.label("Wire:");
                                let (gauges, tip): (&[u32], &str) = if bracelet {
                                    (&[14, 16, 18, 20], "Round, half hard. 16 ga suits most bangles; 18 ga for a cuff's frame wires.")
                                } else {
                                    (&[16, 18, 20, 21, 22], "Round, half hard. 20 ga suits most rings; 18 ga for a heavier band.")
                                };
                                egui::ComboBox::from_id_salt("ring_gauge")
                                    .selected_text(format!("{} ga", r.gauge))
                                    .show_ui(ui, |ui| {
                                        for &g in gauges {
                                            ui.selectable_value(&mut r.gauge, g, format!("{g} ga ({:.2} mm)", gauge_mm(g)));
                                        }
                                    })
                                    .response
                                    .on_hover_text(tip);
                                ui.end_row();
                                if matches!(r.style, RingStyle::Bead | RingStyle::Spiral | RingStyle::Stone | RingStyle::Coiled | RingStyle::Triquetra) {
                                    ui.label("Band:");
                                    let what = if r.style == RingStyle::Coiled { " turns" } else { " turns each way" };
                                    num_pick_u(ui, "pick_r_turns_18", &mut r.turns, &[1, 2, 3], (1, 3), what)
                                        .on_hover_text("How many times the wire goes round the mandrel");
                                    ui.end_row();
                                }
                                let wires = match r.style {
                                    RingStyle::BundledBangle => Some((&[3u32, 4, 5, 6, 7][..], (2, 7), "Heavy wires side by side")),
                                    RingStyle::WovenCuff => Some((&[3u32, 4, 5, 6][..], (3, 6), "Rows of the frame wire, side by side")),
                                    RingStyle::StoneCuff => Some((&[3u32, 4, 5][..], (3, 5), "Frame wires side by side: the outer two go round the stone")),
                                    RingStyle::ScrollCuff => Some((&[2u32, 3, 4, 5][..], (2, 5), "Heavy wires side by side, each ending in a spiral")),
                                    RingStyle::BraidedCuff => Some((&[1u32, 2, 3, 4][..], (1, 4), "Wires side by side in each of the plait's three strands (the plait always has three)")),
                                    RingStyle::BraidedRing => Some((&[1u32, 2, 3][..], (1, 3), "Wires side by side in each of the plait's three strands (the plait always has three)")),
                                    _ => None,
                                };
                                if let Some((list, range, tip)) = wires {
                                    ui.label(match r.style {
                                        RingStyle::WovenCuff => "Rows:",
                                        RingStyle::BraidedRing | RingStyle::BraidedCuff => "Wires per strand:",
                                        _ => "Wires:",
                                    });
                                    r.wires = r.wires.clamp(range.0, range.1);
                                    num_pick_u(ui, "pick_r_wires_27", &mut r.wires, list, range, "").on_hover_text(tip);
                                    ui.end_row();
                                }
                                if r.style == RingStyle::BundledBangle {
                                    ui.label("Bands:");
                                    num_pick_u(ui, "pick_r_bands_28", &mut r.bands, &[2, 3, 4, 5, 6, 8], (2, 8), "")
                                        .on_hover_text("Bands of thin wire round the bundle, evenly spaced; one covers the join");
                                    ui.end_row();
                                }
                                let coils = match r.style {
                                    RingStyle::BraidedRing => Some((&[4u32, 5, 6, 8][..], (2, 12), " turns", "Turns of thin wire round the join underneath")),
                                    RingStyle::Triquetra => Some((&[3u32, 4, 5, 6][..], (2, 12), " turns each", "Turns of each end round the band and the knot's wire, holding the knot down")),
                                    RingStyle::Bead | RingStyle::Stone | RingStyle::Twisted | RingStyle::TwistedBangle => {
                                        Some((&[3u32, 4, 5, 6, 8, 10][..], (2, 12), " turns each", "Turns of each end round the band, beside the top"))
                                    }
                                    RingStyle::BeadedBangle => Some((&[2u32, 3, 4, 5, 6][..], (2, 8), " turns", "Turns of each end round the wire, by the loop and the hook")),
                                    RingStyle::SlidingBangle => Some((&[2u32, 3, 4, 5, 6][..], (2, 8), " turns each", "Turns of each end round the other wire")),
                                    RingStyle::BundledBangle
                                    | RingStyle::StoneCuff
                                    | RingStyle::ScrollCuff
                                    | RingStyle::BraidedCuff
                                    | RingStyle::CelticCuff => {
                                        Some((&[4u32, 5, 6, 8, 10, 12][..], (2, 12), " turns", "Turns of thin wire in each band"))
                                    }
                                    _ => None,
                                };
                                if let Some((list, range, what, tip)) = coils {
                                    ui.label("Coils:");
                                    r.coil_turns = r.coil_turns.clamp(range.0, range.1);
                                    num_pick_u(ui, "pick_r_coil_turns_19", &mut r.coil_turns, list, range, what).on_hover_text(tip);
                                    ui.end_row();
                                }
                                if matches!(
                                    r.style,
                                    RingStyle::Coiled
                                        | RingStyle::BundledBangle
                                        | RingStyle::WovenCuff
                                        | RingStyle::StoneCuff
                                        | RingStyle::ScrollCuff
                                        | RingStyle::BeadedCuff
                                        | RingStyle::BraidedCuff
                                        | RingStyle::BraidedRing
                                        | RingStyle::CelticWeave
                                        | RingStyle::CelticCuff
                                ) {
                                    let celtic = matches!(r.style, RingStyle::CelticWeave | RingStyle::CelticCuff);
                                    ui.label(match r.style {
                                        RingStyle::WovenCuff => "Weaving wire:",
                                        _ if celtic => "Edge wire:",
                                        _ => "Thin wire:",
                                    });
                                    let list: &[u32] = if r.style == RingStyle::Coiled { &[24, 26, 28, 30] } else { &[20, 22, 24, 26, 28] };
                                    egui::ComboBox::from_id_salt("ring_coil_gauge")
                                        .selected_text(format!("{} ga", r.coil_gauge))
                                        .show_ui(ui, |ui| {
                                            for &g in list {
                                                ui.selectable_value(&mut r.coil_gauge, g, format!("{g} ga ({:.2} mm)", gauge_mm(g)));
                                            }
                                        })
                                        .response
                                        .on_hover_text(if celtic {
                                            "The thin wire (dead soft): twisted in pairs for the two edges, and for the bands at a cuff's ends"
                                        } else {
                                            "The thin wire (dead soft)"
                                        });
                                    ui.end_row();
                                }
                                match r.style {
                                    RingStyle::Bead | RingStyle::BeadedBangle | RingStyle::BeadedCuff => {
                                        ui.label("Beads:");
                                        ui.horizontal(|ui| {
                                            let (list, hi): (&[f64], f64) = if r.style == RingStyle::BeadedCuff {
                                                (&[4.0, 6.0, 8.0, 10.0], 12.0)
                                            } else {
                                                (&[4.0, 6.0, 8.0, 10.0, 12.0], 14.0)
                                            };
                                            num_pick(ui, "pick_r_bead_mm_20", &mut r.bead_mm, list, 1.0, (3.0, hi), 0, "", " mm");
                                            egui::ComboBox::from_id_salt("ring_bead_look")
                                                .selected_text(PRESETS.get(r.look).map_or("", |p| p.name))
                                                .show_ui(ui, |ui| {
                                                    for (i, p) in PRESETS.iter().enumerate() {
                                                        ui.selectable_value(&mut r.look, i, p.name);
                                                    }
                                                });
                                        });
                                        ui.end_row();
                                        let n = r.bracelet_bead_count();
                                        if n > 0 {
                                            ui.label("");
                                            ui.label(RichText::new(format!("{n} beads")).small());
                                            ui.end_row();
                                        }
                                    }
                                    RingStyle::Spiral | RingStyle::ScrollCuff => {
                                        ui.label("Spirals:");
                                        num_pick(ui, "pick_r_spiral_mm_21", &mut r.spiral_mm, &[5.0, 6.0, 7.0, 8.0, 10.0, 12.0], 1.0, (4.0, 14.0), 0, "", " mm across");
                                        ui.end_row();
                                    }
                                    RingStyle::Twisted | RingStyle::TwistedBangle | RingStyle::CelticWeave | RingStyle::CelticCuff => {
                                        ui.label("Twist:");
                                        num_pick(ui, "pick_r_twist_mm_22", &mut r.twist_mm, &[2.0, 2.5, 3.0, 4.0, 5.0], 0.5, (1.5, 8.0), 1, "one every ", " mm");
                                        ui.end_row();
                                    }
                                    RingStyle::Stone | RingStyle::StoneCuff => {
                                        let cuff = r.style == RingStyle::StoneCuff;
                                        let st = &mut r.stone;
                                        ui.label("Stone:");
                                        egui::ComboBox::from_id_salt("ring_stone_shape")
                                            .selected_text(st.shape.label())
                                            .show_ui(ui, |ui| {
                                                for sh in [StoneShape::Oval, StoneShape::Rectangle, StoneShape::Marquise, StoneShape::Teardrop] {
                                                    ui.selectable_value(&mut st.shape, sh, sh.label());
                                                }
                                            });
                                        ui.end_row();
                                        ui.label("");
                                        ui.horizontal(|ui| {
                                            num_pick(ui, "pick_st_width_mm_23", &mut st.width_mm, &[8.0, 10.0, 12.0, 13.0, 15.0, 18.0, 20.0], 1.0, (6.0, 25.0), 0, "", " mm across")
                                            .on_hover_text(if cuff { "Along the cuff" } else { "Across the finger" });
                                            num_pick(ui, "pick_st_height_mm_24", &mut st.height_mm, &[10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 25.0], 1.0, (6.0, 30.0), 0, "", " mm long")
                                            .on_hover_text(if cuff { "Across the wrist" } else { "Along the finger" });
                                        });
                                        ui.end_row();
                                        ui.label("");
                                        ui.horizontal(|ui| {
                                            num_pick(ui, "pick_st_thick_mm_25", &mut st.thick_mm, &[3.0, 4.0, 5.0, 6.0, 8.0], 0.5, (1.0, 12.0), 1, "", " mm thick");
                                            egui::ComboBox::from_id_salt("ring_stone_look")
                                                .selected_text(st.look_name())
                                                .show_ui(ui, |ui| {
                                                    for (i, p) in PRESETS.iter().enumerate() {
                                                        ui.selectable_value(&mut st.look, i, p.name);
                                                    }
                                                });
                                        });
                                        ui.end_row();
                                    }
                                    _ => {}
                                }
                                if r.style == RingStyle::Triquetra {
                                    ui.label("Knot:");
                                    num_pick(ui, "pick_r_knot_mm_29", &mut r.knot_mm, &[9.0, 10.0, 11.0, 12.0, 13.0, 14.0, 16.0], 1.0, (8.0, 22.0), 0, "", " mm across")
                                        .on_hover_text("The trinity knot's size; it's wider than the band and lies across the finger");
                                    ui.end_row();
                                }
                                if matches!(r.style, RingStyle::CelticWeave | RingStyle::CelticCuff) {
                                    ui.label("Width:");
                                    let (list, range): (&[f64], (f64, f64)) = if r.style == RingStyle::CelticWeave {
                                        (&[5.0, 6.0, 7.0, 8.0, 10.0], (4.0, 12.0))
                                    } else {
                                        (&[15.0, 18.0, 20.0, 22.0, 25.0, 30.0], (12.0, 40.0))
                                    };
                                    num_pick(ui, "pick_r_weave_mm_30", &mut r.weave_mm, list, 1.0, range, 0, "", " mm")
                                        .on_hover_text("How far apart the twisted edges are: the band's width");
                                    ui.end_row();
                                    ui.label("Loops:");
                                    let ring = r.style == RingStyle::CelticWeave;
                                    ui.horizontal(|ui| {
                                        let mut auto = r.loops == 0;
                                        if ui
                                            .checkbox(&mut auto, "Auto")
                                            .on_hover_text("Loops a little longer than the band is wide")
                                            .changed()
                                        {
                                            // Start from the number it had.
                                            r.loops = if auto { 0 } else { r.celtic_loops() };
                                        }
                                        if auto {
                                            ui.label(format!("{}", r.celtic_loops()));
                                        } else {
                                            let before = r.loops;
                                            let list: &[u32] = if ring { &[4, 6, 8, 10, 12, 14, 16] } else { &[3, 4, 5, 6, 7, 8, 9, 10, 12] };
                                            num_pick_u(ui, "pick_r_loops_31", &mut r.loops, list, if ring { (4, 30) } else { (2, 40) }, "")
                                                .on_hover_text(if ring {
                                                    "How many loops round the ring (times the wires cross in the middle): an even number, so each wire meets itself underneath"
                                                } else {
                                                    "How many loops along the cuff (times the wires cross in the middle)"
                                                });
                                            // A ring's loops go up and down by two.
                                            if ring && r.loops % 2 == 1 {
                                                r.loops = (if r.loops < before { r.loops - 1 } else { r.loops + 1 }).max(4);
                                            }
                                        }
                                    });
                                    ui.end_row();
                                }
                                ui.label("Metal:");
                                egui::ComboBox::from_id_salt("ring_metal")
                                    .selected_text(self.wire.metal.label())
                                    .show_ui(ui, |ui| {
                                        for m in Metal::ALL {
                                            ui.selectable_value(&mut self.wire.metal, m, m.label());
                                        }
                                    });
                                ui.end_row();
                                // Braids and Celtic weaves: each part can be its own metal.
                                if r.style.can_mix() {
                                    let parts = r.style.mix_parts();
                                    ui.label("");
                                    ui.checkbox(&mut r.mixed, "Mix metals").on_hover_text(format!(
                                        "{} in the metal above, and the others in metals of their own (copper and silver, say). The list gives each metal's wire.",
                                        parts[0]
                                    ));
                                    ui.end_row();
                                    if r.mixed {
                                        for (k, name) in parts.iter().enumerate().skip(1) {
                                            ui.label(format!("{name}:"));
                                            let m = if k == 1 { &mut r.metal2 } else { &mut r.metal3 };
                                            egui::ComboBox::from_id_salt(("ring_metal", k))
                                                .selected_text(m.label())
                                                .show_ui(ui, |ui| {
                                                    for x in Metal::ALL {
                                                        ui.selectable_value(&mut *m, x, x.label());
                                                    }
                                                });
                                            ui.end_row();
                                        }
                                    }
                                }
                            });
                        let tool = match self.wire.ring.style {
                            s if s.is_cuff() => "You need an oval bracelet mandrel",
                            s if s.is_bangle() => "You need a bangle mandrel (or a round jar the right size)",
                            _ => "You need a ring mandrel (a tapered steel rod marked with sizes)",
                        };
                        ui.label(RichText::new(format!("{tool}. The metal is shared with Wire Links.")).small());
                        if ui.button("Back to the usual settings").clicked() {
                            let style = self.wire.ring.style;
                            let mut fresh = WireRing::default();
                            fresh.set_style(style);
                            self.wire.ring = fresh;
                        }
                        ui.separator();
                        ui.add(
                            egui::TextEdit::multiline(&mut text.as_str())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
            });
            ui.separator();
            // The picture and the buttons.
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(colour_button("Show Me How…", AUTO_GOLD))
                        .on_hover_text("Watch it being made on the mandrel, step by step")
                        .clicked()
                    {
                        show_me = true;
                    }
                    if ui.add(colour_button("Save Image", FILE_TAN)).clicked() {
                        save_image = true;
                    }
                    if ui.button("Copy List to Clipboard").clicked() {
                        copy_text = true;
                        self.status = "List copied.".into();
                    }
                    if ui
                        .add(colour_button("Turn it in 3D…", AUTO_GOLD))
                        .on_hover_text("A bigger window to turn it round in, with Front, Side and Back views and Spin")
                        .clicked()
                    {
                        self.turn_ring = true;
                        self.turn_view = self.ring_view;
                        self.turn_zoom = self.ring_zoom;
                        self.turn_open = true;
                    }
                    if ui.button("Reset View").clicked() {
                        self.ring_view = RING_VIEW;
                        self.ring_zoom = Zoom3d::FIT;
                    }
                    zoom_row(ui, &mut self.ring_zoom);
                });
                ui.label(
                    RichText::new(format!(
                        "{}. Drag the picture to turn it round; the mouse wheel zooms, right-drag moves it.",
                        self.wire.ring.size_text()
                    ))
                    .small(),
                );
                let key = format!("{:?} {:?}", self.wire.ring, self.wire.metal);
                if self.ring_cache.as_ref().map(|c| &c.0) != Some(&key) {
                    self.ring_cache = Some((key, self.wire.ring.finished(self.wire.metal)));
                }
                let tex = self.ring_texture(&ctx);
                let size = Vec2::new(ui.available_width(), ui.available_height().max(200.0));
                let (resp, painter) = ui.allocate_painter(size, Sense::drag());
                let area = resp.rect;
                painter.rect_filled(area, 6.0, Color32::WHITE);
                let panned = self.ring_zoom.handle(ui, &resp);
                if resp.dragged() && !panned {
                    let d = resp.drag_delta();
                    self.ring_view.yaw = (self.ring_view.yaw + d.x as f64 * 0.01) % TAU;
                    self.ring_view.pitch = (self.ring_view.pitch + d.y as f64 * 0.01).clamp(-1.5, 1.5);
                }
                if let Some((_, scene)) = &self.ring_cache {
                    paint_scene(&painter, area, scene, self.ring_view, tex, self.ring_zoom);
                }
            });
        });
        if copy_text {
            ctx.copy_text(text);
        }
        if show_me {
            self.anim_source = AnimSource::Ring;
            self.anim_zoom = Zoom3d::FIT;
            self.anim_open = true;
            self.anim_t = 0.0;
            self.anim_playing = true;
        }
        if save_image {
            self.ring_save_image();
        }
        self.wire_frame_end(&ctx, before, None);
    }

    /// Saves the ring as a picture, as it's turned now.
    fn ring_save_image(&mut self) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let name = format!("{}.png", self.wire.ring.style.label().replace(' ', ""));
        let Some(path) = platform::save_file(&name, Filter("PNG image", &["png"]), start.as_deref()) else {
            return;
        };
        let scene = self.wire.ring.finished(self.wire.metal);
        let img = render3d(
            &scene,
            self.ring_view,
            &self.wire.ring.stone_picture(),
            1600,
            [255, 255, 255],
        );
        self.status = match encode_png(&img).and_then(|png| platform::write(&path, png)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save image: {e}"),
        };
    }

    /// Is the Stone Wraps piece the pendant on the strung design?
    fn stone_on_necklace(&self) -> bool {
        self.design.use_pendant
            && self
                .design
                .pendant
                .and_then(|i| self.pendants.get(i))
                .is_some_and(|p| p.name == STONE_PENDANT)
    }

    /// Where Stone Wraps pendant pictures go: the Pendants folder, or, with none
    /// set, Beads/Generated/Pendants (pendants are then the beads with "Pendant"
    /// in their name). `ask` asks for the Beads folder if there isn't one.
    fn stone_pendant_dir(&mut self, ask: bool) -> Option<(PathBuf, bool)> {
        let pendant_dir = Path::new(&self.settings.pendant_folder);
        if !self.settings.pendant_folder.is_empty() && platform::is_dir(pendant_dir) {
            return Some((pendant_dir.to_path_buf(), false));
        }
        let root = if ask {
            self.maker_root()?
        } else {
            let beads = PathBuf::from(&self.settings.bead_folder);
            if self.settings.bead_folder.is_empty() || !platform::is_dir(&beads) {
                return None;
            }
            beads.join("Generated")
        };
        Some((root.join("Pendants"), true))
    }

    /// Writes the piece as a life-size pendant picture `<stem>.png` (see-through,
    /// without the necklace) and its BeadGuide `.txt`, with the hang point where
    /// the necklace goes through the bail. Returns the picture's path, size and
    /// adjustments.
    fn stone_write_pendant(&mut self, dir: &Path, stem: &str) -> Option<(PathBuf, u32, u32, beads_core::BeadAdjust)> {
        let path = dir.join(format!("{stem}.png"));
        let (img, hang) = self.wire.stone.pendant_picture(self.wire.metal);
        let drop = (img.height as f64 / 2.0 - hang).round() as i32;
        let adjust = beads_core::BeadAdjust {
            string_width_px: 0,
            x_shift_px: -((img.width as i32 + 1) / 2),
            y_offset_px: if drop == 0 { 1 } else { drop },
        };
        let txt = adjust.to_text("", &format!("{stem}.png"), img.height);
        let result = platform::create_dir_all(dir)
            .and_then(|_| encode_png(&img))
            .and_then(|png| platform::write(&path, png))
            .and_then(|_| platform::write(&path.with_extension("txt"), txt));
        match result {
            Ok(()) => {
                self.images.forget(&path);
                Some((path, img.width, img.height, adjust))
            }
            Err(e) => {
                self.status = format!("Could not save {}: {e}", path.display());
                None
            }
        }
    }

    /// After a pendant picture was rewritten: its new size and hang point in
    /// the pendant list (and the bead list, when pendants come from there).
    /// Returns false if it isn't listed yet.
    fn stone_update_pendant_entry(&mut self, stem: &str, w: u32, h: u32, adjust: beads_core::BeadAdjust) -> bool {
        if let Some(b) = self.catalog.find_by_name(stem).and_then(|i| self.catalog.get_mut(i)) {
            (b.width_px, b.height_px, b.adjust) = (w, h, adjust);
        }
        match self.pendants.find_by_name(stem).and_then(|i| self.pendants.get_mut(i)) {
            Some(p) => {
                (p.width_px, p.height_px, p.adjust) = (w, h, adjust);
                true
            }
            None => false,
        }
    }

    /// Writes the linked pendant picture for the piece as it is now and makes
    /// sure it is in the pendant list. False (with a message) if it couldn't.
    fn stone_pendant_ready(&mut self) -> bool {
        let Some((dir, in_beads)) = self.stone_pendant_dir(true) else {
            return false;
        };
        let Some((_, w, h, adjust)) = self.stone_write_pendant(&dir, STONE_PENDANT) else {
            return false;
        };
        if !self.stone_update_pendant_entry(STONE_PENDANT, w, h, adjust) {
            // New: read the folder again so it is listed.
            if in_beads {
                self.reload_beads_keeping_design();
            }
            self.load_pendants();
        }
        self.stone_pendant_drawn = Some((self.wire.stone.clone(), self.wire.metal));
        if self.pendants.find_by_name(STONE_PENDANT).is_none() {
            self.status = format!(
                "Saved {STONE_PENDANT}.png in {}, but it isn't in the pendant list: check the Pendants folder \
                 on the Bead & Clasp Folders tab.",
                dir.display()
            );
            return false;
        }
        true
    }

    /// "Hang on my necklace" ticked: the piece becomes the design's pendant.
    fn stone_hang_on_necklace(&mut self) {
        if !self.stone_pendant_ready() {
            return;
        }
        let Some(i) = self.pendants.find_by_name(STONE_PENDANT) else {
            return;
        };
        self.push_undo();
        self.design.pendant = Some(i);
        self.design.use_pendant = true;
        self.dirty = true;
        self.stone_pendant_drawn = Some((self.wire.stone.clone(), self.wire.metal));
        self.draw_design();
        self.status = "The Stone Wraps piece hangs on your necklace (Main and Circular Design tabs). \
                       It follows your changes here."
            .into();
    }

    /// While the piece hangs on the necklace: redraw its pendant picture when
    /// the wrap changes (once a drag has finished). Called every frame.
    fn stone_pendant_follow(&mut self, ctx: &egui::Context) {
        let on_chain = self.wire.pendant.as_deref() == Some(STONE_PENDANT);
        if !(self.stone_on_necklace() || on_chain) || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let now = (self.wire.stone.clone(), self.wire.metal);
        if self.stone_pendant_drawn.as_ref() == Some(&now) {
            return;
        }
        self.stone_pendant_drawn = Some(now);
        let Some((dir, _)) = self.stone_pendant_dir(false) else {
            return;
        };
        if let Some((_, w, h, adjust)) = self.stone_write_pendant(&dir, STONE_PENDANT) {
            self.stone_update_pendant_entry(STONE_PENDANT, w, h, adjust);
            self.draw_design();
        }
    }

    /// "Save a Copy as Pendant": a pendant of its own, never overwritten
    /// (...Pendant, ...2Pendant, ...), to pick on the Pendants tab.
    fn stone_save_pendant_copy(&mut self) {
        let Some((dir, in_beads)) = self.stone_pendant_dir(true) else {
            return;
        };
        let base = self.wire.stone.pendant_name();
        let mut stem = base.clone();
        let mut n = 2;
        while platform::exists(&dir.join(format!("{stem}.png"))) {
            stem = format!("{}{n}Pendant", base.trim_end_matches("Pendant"));
            n += 1;
        }
        if self.stone_write_pendant(&dir, &stem).is_none() {
            return;
        }
        if in_beads {
            self.reload_beads_keeping_design();
        }
        self.load_pendants();
        self.status = format!(
            "Saved {stem}.png in {}. Pick it on the Pendants tab to hang it on a design.",
            dir.display()
        );
    }

    fn stone_save_image(&mut self) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let Some(path) = platform::save_file("StoneWrap.png", Filter("PNG image", &["png"]), start.as_deref()) else {
            return;
        };
        let Some(canvas) = self.wire.stone.picture(self.wire.metal, 2000, [255, 255, 255]) else {
            return;
        };
        self.status = match encode_png(&canvas).and_then(|png| platform::write(&path, png)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save image: {e}"),
        };
    }

    fn stone_print(&mut self) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let name = match self.wire.stone.style {
            WrapStyle::Cage => "Stone cage",
            WrapStyle::Freeform => "Freeform stone wrap",
            WrapStyle::Frame => "Stone wrap",
            WrapStyle::Briolette => "Briolette wrap",
            WrapStyle::Drop => "Top-drilled drop wrap",
            WrapStyle::Tree => "Tree of life",
        };
        let Some(path) = platform::save_file(
            &format!("{name}.pdf"),
            Filter("PDF document", &["pdf"]),
            start.as_deref(),
        ) else {
            return;
        };
        let st = &self.wire.stone;
        let Some(canvas) = st.picture(self.wire.metal, 1500, [255, 255, 255]) else {
            return;
        };
        let report = st.report(self.wire.metal);
        let mut lines = report.summary.clone();
        lines.push(String::new());
        lines.extend(report.items.iter().map(|(c, n)| format!("{c:>3}  {n}")));
        lines.push(String::new());
        lines.extend(report.cut_list.iter().cloned());
        lines.push(String::new());
        lines.extend(report.steps.iter().cloned());
        let rgb: Vec<u8> = canvas.pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut jpeg = Vec::new();
        if let Err(e) = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode(
            &rgb,
            canvas.width,
            canvas.height,
            image::ExtendedColorType::Rgb8,
        ) {
            self.status = format!("Could not make the picture: {e}");
            return;
        }
        let date = chrono::Local::now().format("%d %b %Y").to_string();
        let subtitle = if st.style.stoneless() {
            format!(
                "Stone Wraps  -  tree of life, {} ga ring, {} ga tree {}  -  {date}",
                st.ring_gauge,
                st.tree_gauge,
                self.wire.metal.in_text()
            )
        } else if st.style.drilled() {
            format!(
                "Stone Wraps  -  {}, {} ga round {}  -  {date}",
                st.style.label().to_lowercase(),
                st.drop_gauge,
                self.wire.metal.in_text()
            )
        } else if st.style != WrapStyle::Frame {
            format!(
                "Stone Wraps  -  {}, {} x {} ga and {} ga round {}  -  {date}",
                st.style.label().to_lowercase(),
                st.frame_wires,
                st.frame_gauge,
                st.bind_gauge,
                self.wire.metal.in_text()
            )
        } else {
            format!(
                "Stone Wraps  -  frame wrap, {} x {} ga square and {} ga half-round {}  -  {date}",
                st.frame_wires,
                st.frame_gauge,
                st.bind_gauge,
                self.wire.metal.in_text()
            )
        };
        let pdf = beads_core::pdf::design_sheet(name, &subtitle, &jpeg, canvas.width, canvas.height, &lines);
        match platform::write(&path, pdf) {
            Ok(()) if platform::IS_WEB => self.status = format!("Downloaded {name}.pdf - open it to print."),
            Ok(()) => {
                self.status = format!("Saved {} - opening it to print", path.display());
                if let Err(e) = platform::open_with_system(&path) {
                    self.status = format!("Saved {} (couldn't open it: {e})", path.display());
                }
            }
            Err(e) => self.status = format!("Could not save {}: {e}", path.display()),
        }
    }

    /// The size settings for one Wire Parts component.
    fn part_size_controls(&mut self, ui: &mut egui::Ui, kind: PartKind) {
        let w = &mut self.wire;
        match kind {
            PartKind::Figure8 => {
                ui.label("Loops:");
                ui.add(
                    egui::DragValue::new(&mut w.figure8_mm)
                        .range(1.5..=12.0)
                        .speed(0.1)
                        .fixed_decimals(1)
                        .suffix(" mm inside"),
                );
            }
            PartKind::SHook => {
                ui.label("Length:");
                ui.add(
                    egui::DragValue::new(&mut w.shook_mm)
                        .range(8.0..=40.0)
                        .speed(0.2)
                        .fixed_decimals(0)
                        .suffix(" mm"),
                );
                ui.label(
                    RichText::new(format!(
                        "Made from {} ga wire, two sizes thicker than the links.",
                        w.clasp_gauge()
                    ))
                    .small(),
                );
            }
            PartKind::Hook => {
                ui.label("Length:");
                ui.add(
                    egui::DragValue::new(&mut w.hook_mm)
                        .range(10.0..=40.0)
                        .speed(0.2)
                        .fixed_decimals(0)
                        .suffix(" mm"),
                );
                ui.label(
                    RichText::new(format!(
                        "Made from {} ga wire. It catches the eye chosen on the Wire Links tab ({}, {:.1} mm inside).",
                        w.clasp_gauge(),
                        w.eye_kind.label().to_lowercase(),
                        w.eye_mm
                    ))
                    .small(),
                );
            }
            PartKind::SpiralHook | PartKind::BeadHook | PartKind::DoubleHook => {
                ui.label("Length:");
                ui.add(
                    egui::DragValue::new(&mut w.hook_mm)
                        .range(10.0..=40.0)
                        .speed(0.2)
                        .fixed_decimals(0)
                        .suffix(" mm"),
                );
                let note = match kind {
                    PartKind::BeadHook => "The bead is the first bead of Link A; the hook grows to fit it.".to_string(),
                    PartKind::DoubleHook => "Folded double, so it takes about twice the wire.".to_string(),
                    _ => String::new(),
                };
                ui.label(
                    RichText::new(format!(
                        "Made from {} ga wire. Shares its length with the other hooks. {note}",
                        w.clasp_gauge()
                    ))
                    .small(),
                );
            }
            PartKind::ToggleBar | PartKind::ToggleRing => {
                ui.label("Ring:");
                ui.add(
                    egui::DragValue::new(&mut w.toggle_mm)
                        .range(6.0..=30.0)
                        .speed(0.1)
                        .fixed_decimals(1)
                        .suffix(" mm inside"),
                );
                let bar = w.part(PartKind::ToggleBar);
                ui.label(
                    RichText::new(format!(
                        "The bar is {:.0} mm long, so it can't slip through. {} ga wire.",
                        bar.size,
                        w.clasp_gauge()
                    ))
                    .small(),
                );
            }
            PartKind::RingEye | PartKind::SpiralEye => {
                ui.label("Eye:");
                ui.add(
                    egui::DragValue::new(&mut w.eye_mm)
                        .range(3.0..=15.0)
                        .speed(0.1)
                        .fixed_decimals(1)
                        .suffix(" mm inside"),
                );
                ui.label(RichText::new(format!("All eyes share this size. {} ga wire.", w.clasp_gauge())).small());
            }
            PartKind::EarWire => {
                ui.label(
                    RichText::new(format!(
                        "A set shape, about 22 mm tall, in {} ga wire.",
                        beads_core::wire::EAR_WIRE_GAUGE
                    ))
                    .small(),
                );
            }
            PartKind::SpiralHeadPin => {
                ui.label("Spiral:");
                ui.add(
                    egui::DragValue::new(&mut w.spiral_mm)
                        .range(3.0..=20.0)
                        .speed(0.1)
                        .fixed_decimals(1)
                        .suffix(" mm across"),
                );
                ui.add(
                    egui::DragValue::new(&mut w.spiral_turns)
                        .range(1.0..=6.0)
                        .speed(0.05)
                        .fixed_decimals(1)
                        .suffix(" turns"),
                );
            }
        }
    }

    /// "Turn it in 3D": the finished Stone Wraps piece as a model. Drag to turn
    /// it round and tip it; Spin turns it by itself.
    fn turn_window(&mut self, ctx: &egui::Context) {
        let ring = self.turn_ring;
        let key = if ring {
            format!("ring {:?} {:?}", self.wire.ring, self.wire.metal)
        } else {
            format!("{:?} {:?}", self.wire.stone, self.wire.metal)
        };
        if !matches!(&self.turn_cache, Some(c) if c.0 == key) {
            let scene = if ring {
                self.wire.ring.finished(self.wire.metal)
            } else {
                self.wire.stone.scene3d(self.wire.metal)
            };
            self.turn_cache = Some((key.clone(), scene));
        }
        let tex = if ring {
            self.ring_texture(ctx)
        } else {
            self.stone_texture(ctx)
        };
        let Some((_, scene)) = self.turn_cache.take() else {
            return;
        };
        if self.turn_spin {
            let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
            self.turn_view.yaw = (self.turn_view.yaw + dt * 0.7) % TAU;
            ctx.request_repaint();
        }
        let mut open = true;
        let mut save = false;
        egui::Window::new(format!(
            "Turn it in 3D: {}",
            if ring {
                self.wire.ring.style.label().to_lowercase()
            } else {
                self.wire.stone.style.label().to_lowercase()
            }
        ))
        .id(egui::Id::new("turn_window"))
        .open(&mut open)
        .default_size([560.0, 720.0])
        .resizable(true)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let v = &mut self.turn_view;
                for (label, yaw) in [("Front", 0.0), ("Side", PI / 2.0), ("Back", PI)] {
                    if ui.button(label).clicked() {
                        *v = View3d { yaw, pitch: 0.0 };
                        self.turn_spin = false;
                    }
                }
                if ui.button("Three-quarter").clicked() {
                    *v = if ring {
                        RING_VIEW
                    } else {
                        View3d { yaw: 0.5, pitch: 0.2 }
                    };
                    self.turn_spin = false;
                }
                ui.checkbox(&mut self.turn_spin, "Spin");
                zoom_row(ui, &mut self.turn_zoom);
                if ui
                    .button("Save Picture")
                    .on_hover_text("Save this view as a PNG picture")
                    .clicked()
                {
                    save = true;
                }
            });
            ui.label(
                RichText::new("Drag left and right to turn it, up and down to tip it. The mouse wheel zooms; right-drag moves it.")
                    .small(),
            );
            let size = Vec2::new(ui.available_width(), ui.available_height().max(200.0));
            let (resp, painter) = ui.allocate_painter(size, Sense::drag());
            let area = resp.rect;
            painter.rect_filled(area, 6.0, Color32::WHITE);
            let panned = self.turn_zoom.handle(ui, &resp);
            if resp.dragged() && !panned {
                let d = resp.drag_delta();
                self.turn_view.yaw = (self.turn_view.yaw + d.x as f64 * 0.01) % TAU;
                self.turn_view.pitch = (self.turn_view.pitch + d.y as f64 * 0.01).clamp(-1.3, 1.3);
                self.turn_spin = false;
            }
            paint_scene(&painter, area, &scene, self.turn_view, tex, self.turn_zoom);
        });
        if save {
            self.turn_save_picture(&scene);
        }
        self.turn_cache = Some((key, scene));
        if !open {
            self.turn_open = false;
            self.turn_spin = false;
        }
    }

    /// Saves the 3D view as a picture.
    fn turn_save_picture(&mut self, scene: &Scene3d) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let name = if self.turn_ring {
            "WireRing3D.png"
        } else {
            "StoneWrap3D.png"
        };
        let Some(path) = platform::save_file(name, Filter("PNG image", &["png"]), start.as_deref()) else {
            return;
        };
        let pic = if self.turn_ring {
            self.wire.ring.stone_picture()
        } else {
            self.wire.stone.stone_picture()
        };
        let img = render3d(scene, self.turn_view, &pic, 1600, [255, 255, 255]);
        self.status = match encode_png(&img).and_then(|png| platform::write(&path, png)) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save image: {e}"),
        };
    }

    /// The "Show Me How" window: the loop being made, with Play / Pause, steps
    /// back and forward, a slider to any moment, and the speed.
    fn wire_anim_window(&mut self, ctx: &egui::Context) {
        // Rebuild the animation only when the wire settings it uses change.
        let w = &self.wire;
        let key = format!(
            "{:?} {} {} {} {:?} {} {} {} {} {} {} {} {:?} {:?}",
            self.anim_source,
            w.gauge,
            w.loop_mm,
            w.wraps,
            w.metal,
            w.figure8_mm,
            w.shook_mm,
            w.hook_mm,
            w.spiral_mm,
            w.spiral_turns,
            w.eye_mm,
            w.toggle_mm,
            w.hook_bead(),
            w.stone
        ) + &format!(" {:?}", w.ring)
            + &format!(" {:?} {:?} {:?} {:?}", self.links_mode, self.links, self.strap, self.layered);
        let stale = match &self.anim_cache {
            Some(c) => c.0 != key,
            None => true,
        };
        if stale {
            let anim = match self.anim_source {
                AnimSource::Loop(style) => Anim::Loop(LoopAnimation::new(w, style)),
                AnimSource::Part(kind) => Anim::Part(PathAnimation::new(&w.part_in(kind, &self.catalog), w.metal)),
                AnimSource::Stone => Anim::Stone(StoneAnimation::new(&w.stone, w.metal)),
                AnimSource::Ring => Anim::Ring(RingAnimation::new(&w.ring, w.metal)),
                AnimSource::Links => Anim::Links(match self.links_mode {
                    links_tab::LinksMode::Chain => LinksAnimation::chain(&self.links),
                    links_tab::LinksMode::Strap => LinksAnimation::strap(&self.strap),
                    links_tab::LinksMode::Layers => LinksAnimation::layers(&self.layered),
                }),
            };
            let bounds = anim.bounds();
            self.anim_cache = Some((key, anim, bounds));
        }
        let Some((_, anim, bounds)) = self.anim_cache.clone() else {
            return;
        };
        let total = anim.duration();
        if self.anim_playing {
            let dt = ctx.input(|i| i.stable_dt).min(0.1) as f64;
            self.anim_t += dt * self.anim_speed;
            if self.anim_t >= total {
                self.anim_t = total;
                self.anim_playing = false;
            }
            ctx.request_repaint();
        }
        self.anim_t = self.anim_t.clamp(0.0, total);

        let title = match self.anim_source {
            AnimSource::Loop(LoopStyle::Wrapped) => "Show Me How: a wrapped loop".to_string(),
            AnimSource::Loop(LoopStyle::Simple) => "Show Me How: a simple loop".to_string(),
            AnimSource::Part(kind) => format!("Show Me How: {}", kind.label()),
            AnimSource::Stone => format!("Show Me How: {}", self.wire.stone.style.label().to_lowercase()),
            AnimSource::Ring => format!("Show Me How: {}", self.wire.ring.style.label().to_lowercase()),
            AnimSource::Links => "Show Me How: chain links".to_string(),
        };
        let captions = anim.captions();
        let stone_tex = match self.anim_source {
            AnimSource::Stone => self.stone_texture(ctx),
            AnimSource::Ring => self.ring_texture(ctx),
            _ => None,
        };
        let mut open = true;
        let mut save_gif = false;
        egui::Window::new(title.clone())
            .id(egui::Id::new("wire_anim_window"))
            .open(&mut open)
            .default_size([560.0, 760.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                let src = self.anim_source;
                ui.horizontal(|ui| match src {
                    AnimSource::Loop(style) => {
                        let mut chosen = style;
                        ui.radio_value(&mut chosen, LoopStyle::Wrapped, "Wrapped loop");
                        ui.radio_value(&mut chosen, LoopStyle::Simple, "Simple loop");
                        if chosen != style {
                            self.anim_source = AnimSource::Loop(chosen);
                            self.anim_t = 0.0;
                            self.anim_playing = true;
                        }
                        ui.label(
                            RichText::new("Uses the wire, loop size and wraps set on the Wire Links tab.").small(),
                        );
                    }
                    AnimSource::Part(_) => {
                        ui.label(RichText::new("Uses the sizes set on the Wire Parts tab.").small());
                    }
                    AnimSource::Ring => {
                        ui.label(
                            RichText::new("Uses the ring, bangle or cuff set on the Rings & Bangles tab. It turns round at the end.")
                                .small(),
                        );
                    }
                    AnimSource::Links => {
                        ui.label(
                            RichText::new("Uses the chain, watch strap or layers set on the Chain Links tab.").small(),
                        );
                    }
                    AnimSource::Stone => {
                        let behind = !matches!(self.wire.stone.style, WrapStyle::Frame | WrapStyle::Tree);
                        ui.label(
                            RichText::new(if behind {
                                "Uses the stone and wrap set on the Stone Wraps tab. Dashed lines: wire behind the stone."
                            } else {
                                "Uses the stone and frame set on the Stone Wraps tab."
                            })
                            .small(),
                        );
                    }
                });

                let frame = anim.frame(self.anim_t);
                let step = frame.step.min(captions.len().saturating_sub(1));

                // The caption, controls and every step, in a bottom section with
                // a drag handle: it starts tall enough to show all the steps.
                let row = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
                egui::TopBottomPanel::bottom("anim_bottom")
                    .resizable(true)
                    .min_height(120.0)
                    .default_height(150.0 + row * 1.25 * captions.len() as f32)
                    .show_inside(ui, |ui| {
                        // What is happening now.
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Step {} of {}: {}",
                                step + 1,
                                captions.len(),
                                captions.get(step).map_or("", |s| s.as_str())
                            ))
                            .size(15.0)
                            .strong(),
                        );
                        ui.add_space(4.0);

                        // Controls.
                        ui.horizontal(|ui| {
                            if ui.button("Restart").clicked() {
                                self.anim_t = 0.0;
                                self.anim_playing = true;
                            }
                            if ui
                                .button("< Step")
                                .on_hover_text("Back to the start of this step, or the one before")
                                .clicked()
                            {
                                self.anim_t = anim.prev_step_time(self.anim_t);
                                self.anim_playing = false;
                            }
                            let play = if self.anim_playing { "Pause" } else { "Play" };
                            if ui.add(colour_button(play, AUTO_GOLD)).clicked() {
                                if !self.anim_playing && self.anim_t >= total {
                                    self.anim_t = 0.0; // play again from the start
                                }
                                self.anim_playing = !self.anim_playing;
                            }
                            if ui
                                .button("Step >")
                                .on_hover_text("On to the start of the next step")
                                .clicked()
                            {
                                self.anim_t = anim.next_step_time(self.anim_t);
                                self.anim_playing = false;
                            }
                            ui.separator();
                            ui.label("Speed:");
                            for (label, v) in [("0.5×", 0.5), ("1×", 1.0), ("2×", 2.0)] {
                                ui.radio_value(&mut self.anim_speed, v, label);
                            }
                            ui.separator();
                            if ui
                                .button("Save GIF…")
                                .on_hover_text(
                                    "Save the whole animation, with its captions, as an animated GIF picture (at the speed chosen)",
                                )
                                .clicked()
                            {
                                save_gif = true;
                            }
                            if matches!(self.anim_source, AnimSource::Stone | AnimSource::Ring) {
                                ui.separator();
                                if ui
                                    .add_enabled(
                                        self.anim_t >= total,
                                        egui::Button::new("Turn it in 3D…"),
                                    )
                                    .on_hover_text("When it's finished: see it from any side")
                                    .on_disabled_hover_text("Play it to the end first")
                                    .clicked()
                                {
                                    self.turn_ring = matches!(self.anim_source, AnimSource::Ring);
                                    if self.turn_ring {
                                        self.turn_view = self.ring_view;
                                    }
                                    self.turn_open = true;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.spacing_mut().slider_width = (ui.available_width() - 70.0).max(120.0);
                            let r = ui.add(egui::Slider::new(&mut self.anim_t, 0.0..=total).show_value(false));
                            if r.dragged() || r.changed() {
                                self.anim_playing = false;
                            }
                            ui.label(format!("{:.0} / {:.0} s", self.anim_t, total));
                        });

                        // Every step, to jump straight to one.
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .id_salt("anim_steps")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for (i, c) in captions.iter().enumerate() {
                                    if ui.selectable_label(i == step, format!("{}. {}", i + 1, c)).clicked() {
                                        self.anim_t = anim.step_start(i);
                                        self.anim_playing = false;
                                    }
                                }
                            });
                    });

                // The picture fills the rest.
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    let three_d = frame.scene.is_some();
                    if three_d {
                        ui.horizontal(|ui| {
                            zoom_row(ui, &mut self.anim_zoom);
                            ui.label(RichText::new("The mouse wheel zooms; drag to move it.").small());
                        });
                    }
                    let size = Vec2::new(ui.available_width(), ui.available_height().max(120.0));
                    let (resp, painter) = ui.allocate_painter(size, if three_d { Sense::drag() } else { Sense::hover() });
                    let area = resp.rect;
                    painter.rect_filled(area, 6.0, Color32::WHITE);
                    if three_d {
                        self.anim_zoom.handle(ui, &resp);
                        if resp.dragged() && !resp.dragged_by(egui::PointerButton::Secondary) && !resp.dragged_by(egui::PointerButton::Middle) && !ui.input(|i| i.modifiers.shift) {
                            // Nothing to turn here: any drag moves the picture.
                            self.anim_zoom.pan += resp.drag_delta();
                        }
                    }
                    if let Some(fit) = Fit::for_box(bounds, area.width() as f64, area.height() as f64, 14.0) {
                        paint_anim_frame(&painter, area, &frame, fit, stone_tex, self.anim_zoom);
                    }
                });
            });
        if save_gif {
            self.anim_save_gif(&anim, &captions, &title);
        }
        if !open {
            self.anim_open = false;
            self.anim_playing = false;
        }
    }

    /// Saves the Show Me How animation as an animated GIF, each frame with
    /// its step's caption underneath.
    fn anim_save_gif(&mut self, anim: &Anim, captions: &[String], title: &str) {
        let start = (!self.settings.images_folder.is_empty()).then(|| PathBuf::from(&self.settings.images_folder));
        let name: String = title
            .trim_start_matches("Show Me How: ")
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut c = w.chars();
                c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
            })
            .collect();
        let Some(path) = platform::save_file(
            &format!("ShowMeHow-{name}.gif"),
            Filter("GIF animation", &["gif"]),
            start.as_deref(),
        ) else {
            return;
        };
        let Some(font) = TextPainter::new() else {
            self.status = "Could not load the font for the captions.".into();
            return;
        };
        const WIDTH: u32 = 480;
        const PX: f32 = 15.0;
        const LINE: f32 = 19.0;
        // Each caption wrapped to the picture's width, at most four lines.
        let wrap = |text: &str| -> Vec<String> {
            let mut lines: Vec<String> = Vec::new();
            let mut cur = String::new();
            for word in text.split_whitespace() {
                let next = if cur.is_empty() {
                    word.to_string()
                } else {
                    format!("{cur} {word}")
                };
                if font.width(&next, PX) > WIDTH as f32 - 16.0 && !cur.is_empty() {
                    lines.push(std::mem::replace(&mut cur, word.to_string()));
                } else {
                    cur = next;
                }
            }
            if !cur.is_empty() {
                lines.push(cur);
            }
            if lines.len() > 4 {
                lines.truncate(4);
                if let Some(l) = lines.last_mut() {
                    l.push('…');
                }
            }
            lines
        };
        let wrapped: Vec<Vec<String>> = captions
            .iter()
            .enumerate()
            .map(|(i, c)| wrap(&format!("Step {} of {}: {}", i + 1, captions.len(), c)))
            .collect();
        let most = wrapped.iter().map(|l| l.len()).max().unwrap_or(1) as f32;
        let band = (most * LINE + 14.0).ceil() as u32;
        let stone = match anim {
            Anim::Stone(_) => Some(self.wire.stone.stone_picture()),
            Anim::Ring(_) => Some(self.wire.ring.stone_picture()),
            _ => None,
        };
        let o = GifOptions {
            width: WIDTH,
            fps: 10.0,
            speed: self.anim_speed,
            band,
            background: [255, 255, 255],
            hold_end: 3.0,
        };
        let gif = anim.gif(&o, stone.as_ref(), |canvas, step| {
            let Some(lines) = wrapped.get(step) else { return };
            let top = canvas.height as f32 - band as f32 + 7.0;
            for (k, l) in lines.iter().enumerate() {
                font.draw(canvas, 8.0, top + k as f32 * LINE, l, PX, [40, 40, 40]);
            }
        });
        self.status = match platform::write(&path, gif) {
            Ok(()) => format!("Saved {}", path.display()),
            Err(e) => format!("Could not save the GIF: {e}"),
        };
    }

    /// The link pattern: one row per link with its beads and buttons.
    fn wire_links_list(&mut self, ui: &mut egui::Ui, ops: &mut Vec<WireOp>) {
        egui::CollapsingHeader::new(RichText::new("How Wire Links works").strong())
            .id_salt("wire_help")
            .default_open(self.wire.links.is_empty())
            .show(ui, |ui| {
                ui.label(
                    "• A link is one piece of wire with a loop at each end and beads between the loops.\n\
                     • Several beads on one link sit touching on the same wire: press + Bead more than once.\n\
                     • Links are joined loop through loop (or with jump rings), in order A, B, C…, and the \
                     pattern repeats to the length you set.\n\
                     • New to this style? Press Automatic Pattern to see a starting design, then change it.",
                );
            });
        ui.add_space(4.0);
        ui.label(
            RichText::new(if self.wire.mode == WireMode::Hoops {
                "Beads on the hoop (the links' beads, A first)"
            } else {
                "Link pattern"
            })
            .strong(),
        );
        // Which bead + Bead will add.
        match self.list_selection.and_then(|b| self.catalog.get(b)) {
            Some(info) => {
                ui.label(format!("+ Bead adds: {}", info.name));
            }
            None => {
                ui.label(
                    RichText::new("Pick a bead in the list on the left first, then press + Bead on a link.")
                        .color(Color32::from_rgb(190, 60, 30)),
                );
            }
        }
        ui.label(RichText::new("Click a bead on a link to take it off.").small());
        let n = self.wire.links.len();
        // Dragging a bead: where each bead and each link box is, which bead is
        // being dragged (link, position, picture), and which one was let go.
        let mut bead_rects: Vec<(usize, usize, Rect)> = Vec::new();
        let mut link_rects: Vec<(usize, Rect)> = Vec::new();
        let mut dragging: Option<(usize, usize, Option<(egui::TextureId, u32, u32)>)> = None;
        let mut dropped: Option<(usize, usize)> = None;
        for i in (0..n).chain(std::iter::once(DANGLE)) {
            let dangle = i == DANGLE;
            let selected = !dangle && self.wire_selected == i;
            let fill = if selected {
                SELECTED_GOLD.gamma_multiply(0.35)
            } else {
                Color32::TRANSPARENT
            };
            let frame = egui::Frame::group(ui.style()).fill(fill).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if dangle {
                        ui.label(RichText::new("Dangle").strong()).on_hover_text(
                            "Beads on a head pin with a loop at the top, top bead first. Set how many under Dangles above.",
                        );
                        if ui.add(colour_button("+ Bead", PATTERN_BLUE)).clicked() {
                            ops.push(WireOp::AddBead(i));
                        }
                        return;
                    }
                    if ui
                        .selectable_label(selected, RichText::new(format!("Link {}", link_letter(i))).strong())
                        .clicked()
                    {
                        ops.push(WireOp::Select(i));
                    }
                    if ui.add(colour_button("+ Bead", PATTERN_BLUE)).clicked() {
                        ops.push(WireOp::AddBead(i));
                    }
                    if ui.small_button("Up").on_hover_text("Move this link up").clicked() {
                        ops.push(WireOp::Move(i, true));
                    }
                    if ui.small_button("Down").on_hover_text("Move this link down").clicked() {
                        ops.push(WireOp::Move(i, false));
                    }
                    if ui.small_button("Copy").on_hover_text("Duplicate this link").clicked() {
                        ops.push(WireOp::Duplicate(i));
                    }
                    if ui.small_button("Delete").on_hover_text("Delete this link").clicked() {
                        ops.push(WireOp::Delete(i));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let beads = self.wire.beads_of(i).cloned().unwrap_or_default();
                    if beads.is_empty() {
                        ui.label(
                            RichText::new(if dangle {
                                "(no beads - no dangles)"
                            } else {
                                "(no beads yet - this link is skipped)"
                            })
                            .italics(),
                        );
                    }
                    for (k, b) in beads.into_iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click_and_drag());
                        bead_rects.push((i, k, rect));
                        ui.painter().rect_filled(rect, 3.0, Color32::WHITE);
                        let Some(info) = self.catalog.get(b) else { continue };
                        let mut picture = None;
                        if let Some(img) = info.image_path.as_deref().and_then(|p| self.images.get(ui.ctx(), p)) {
                            picture = Some((img.texture.id(), info.width_px, info.height_px));
                            if !resp.dragged() {
                                paint_thumb(
                                    ui.painter(),
                                    img.texture.id(),
                                    info.width_px,
                                    info.height_px,
                                    rect,
                                    false,
                                );
                            }
                        }
                        if resp.dragged() {
                            dragging = Some((i, k, picture));
                        }
                        if resp.drag_stopped() {
                            dropped = Some((i, k));
                        }
                        if resp
                            .on_hover_text(format!(
                                "{}\nDrag to move it (also to another link or the dangle); click to take it off",
                                info.name
                            ))
                            .clicked()
                        {
                            ops.push(WireOp::RemoveBead(i, k));
                        }
                    }
                });
            });
            link_rects.push((i, frame.response.rect));
        }

        // Where a bead let go at `p` goes: before or after the bead under the
        // pointer, or at the end of the link box it's over.
        let target = |p: Pos2| -> Option<(usize, usize, f32, Rect)> {
            if let Some(&(i, k, r)) = bead_rects.iter().find(|(_, _, r)| r.expand(3.0).contains(p)) {
                return Some(if p.x > r.center().x {
                    (i, k + 1, r.right() + 2.0, r)
                } else {
                    (i, k, r.left() - 2.0, r)
                });
            }
            let &(i, frame) = link_rects.iter().find(|(_, r)| r.contains(p))?;
            let last = bead_rects.iter().filter(|b| b.0 == i).last().map(|b| b.2);
            let count = bead_rects.iter().filter(|b| b.0 == i).count();
            Some(match last {
                Some(r) => (i, count, r.right() + 2.0, r),
                None => (i, 0, frame.left() + 8.0, frame.shrink(8.0)),
            })
        };
        let pointer = ui.ctx().pointer_latest_pos();
        if let Some((_, _, picture)) = dragging {
            if let Some((_, _, x, r)) = pointer.and_then(target) {
                ui.painter().line_segment(
                    [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
                    Stroke::new(3.0_f32, Color32::from_rgb(200, 120, 0)),
                );
            }
            if let (Some(p), Some((tex, w, h))) = (pointer, picture) {
                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("wire_bead_drag"));
                paint_thumb(
                    &ui.ctx().layer_painter(layer),
                    tex,
                    w,
                    h,
                    Rect::from_center_size(p, Vec2::splat(34.0)),
                    false,
                );
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        if let (Some((fi, fk)), Some((ti, tk, _, _))) = (dropped, pointer.and_then(target)) {
            ops.push(WireOp::MoveBead(fi, fk, ti, tk));
        }
        if n < MAX_LINKS && ui.add(colour_button("Add Link", AUTO_GOLD)).clicked() {
            ops.push(WireOp::AddLink);
        }
    }

    fn shortcuts(&self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        if ctx.wants_keyboard_input() {
            return; // typing in the Find box
        }
        if !lab_tab::global_shortcuts_active(self.tab) {
            return; // the Wire Lab has its own keys
        }
        use egui::{Key, KeyboardShortcut as K, Modifiers as M};
        let table: [(K, fn() -> Action); 12] = [
            (K::new(M::COMMAND, Key::P), || Action::PrintPdf),
            (K::new(M::COMMAND, Key::H), || Action::ToggleHistory),
            (K::new(M::COMMAND, Key::N), || Action::New),
            (K::new(M::COMMAND, Key::O), || Action::Open),
            (K::new(M::COMMAND, Key::S), || Action::Save),
            (K::new(M::COMMAND, Key::B), || Action::QuickBookmark),
            (K::new(M::COMMAND, Key::Z), || Action::Undo),
            (K::new(M::COMMAND, Key::Y), || Action::Redo),
            (K::new(M::COMMAND, Key::A), || Action::SelectAll),
            (K::new(M::COMMAND, Key::D), || Action::DeselectAll),
            (K::new(M::COMMAND, Key::ArrowLeft), || Action::ShiftLeft),
            (K::new(M::COMMAND, Key::ArrowRight), || Action::ShiftRight),
        ];
        for (shortcut, make) in table {
            if ctx.input_mut(|i| i.consume_shortcut(&shortcut)) {
                actions.push(make());
            }
        }
    }
}

impl eframe::App for BeadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut actions = Vec::new();
        self.receive_colours(ctx);
        self.receive_maker(ctx);
        self.stone_pendant_follow(ctx);
        // Web: the sample photos have arrived, so show them and work out their colours.
        if let Some((downloaded, failed)) = platform::take_samples_ready() {
            self.images.clear();
            self.start_colour_analysis();
            self.status = if failed == 0 {
                format!("Ready: {downloaded} sample photos loaded.")
            } else {
                format!("{downloaded} sample photos loaded; {failed} could not be downloaded.")
            };
        }
        // Files picked in the browser arrive a moment after the picker closes.
        while let Some((purpose, path)) = platform::take_picked() {
            match purpose {
                Pick::Design => self.ask_then(AfterConfirm::Open(path), ctx),
                Pick::Texture => {
                    self.maker_texture_list = None;
                    self.maker_load_photo(path);
                }
                Pick::WireDesign => self.open_wire(&path),
                Pick::LinkDesign => self.open_links(&path),
                Pick::LabDesign => self.open_lab(&path),
            }
        }
        self.frame_start = self.design.clone();
        self.fit_to_screen(ctx);
        self.shortcuts(ctx, &mut actions);

        // Window close button: ask to save first if the design has unsaved changes.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.dirty && self.has_design() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = Some(AfterConfirm::Quit);
        }

        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            self.menu_bar(ui, &mut actions);
            ui.horizontal_wrapped(|ui| {
                for (tab, label) in TABS {
                    if ui.selectable_value(&mut self.tab, tab, label).clicked() && tab != Tab::Main {
                        self.came_from_edit_tab = false;
                    }
                }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label(&self.status);
        });

        if matches!(self.tab, Tab::Main | Tab::Wire) {
            egui::SidePanel::left("beads")
                .resizable(true)
                .default_width(240.0)
                .show(ctx, |ui| {
                    self.bead_list_panel(ui, &mut actions);
                });
        }
        if self.tab == Tab::Main {
            // On a narrow screen the material list stays on its own tab, to leave room for the design.
            let wide = ctx.screen_rect().width() >= NARROW_SCREEN;
            egui::SidePanel::right("materials")
                .resizable(true)
                .default_width(230.0)
                .show_animated(ctx, wide, |ui| {
                    ui.label(RichText::new("Material List").strong());
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.materials.as_str())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY),
                        );
                    });
                });
        }

        let tab = self.tab;
        let (grid, bg) = (self.settings.show_grid, self.settings.background);
        let mut contents = |ui: &mut egui::Ui| match tab {
            Tab::Main => self.main_tab(ui, &mut actions),
            Tab::Circular => {
                ui.horizontal(|ui| {
                    self.show_choice(ui);
                    ui.separator();
                    if ui.add(colour_button("Save Image", FILE_TAN)).clicked() {
                        actions.push(Action::SaveImage);
                    }
                    if ui
                        .add(colour_button("Print / PDF", FILE_TAN))
                        .on_hover_text("Ctrl+P")
                        .clicked()
                    {
                        actions.push(Action::PrintPdf);
                    }
                    if !self.settings.show_wire {
                        ui.checkbox(&mut self.settings.materials_on_picture, "Material List on Picture");
                    }
                });
                if self.settings.show_wire {
                    match self.wire_on_tab() {
                        Some(dr) => {
                            let size = ui.available_size();
                            paint_wire(ui, size, &mut self.images, &parts!(self), &dr, grid, bg);
                        }
                        None => {
                            ui.label("The Wire Links tab is set to earrings or hoops: pick Bracelet / Necklace there to see a chain here.");
                        }
                    }
                    return;
                }
                let list = self
                    .settings
                    .materials_on_picture
                    .then_some(self.material_lines.as_slice());
                design_canvas_listed(ui, &mut self.images, &parts!(self), &self.circular, grid, bg, list);
            }
            Tab::Linear => self.linear_tab(ui, &mut actions),
            Tab::Materials => {
                if ui.button("Copy Material List to Clipboard").clicked() {
                    ui.ctx().copy_text(self.materials.clone());
                }
                ui.add(
                    egui::TextEdit::multiline(&mut self.materials.as_str())
                        .font(egui::TextStyle::Monospace)
                        .desired_width(f32::INFINITY),
                );
            }
            Tab::Options => self.options_tab(ui, &mut actions),
            Tab::Inventory => self.inventory_tab(ui),
            Tab::Folders => self.folders_tab(ui, &mut actions),
            Tab::Bookmarks => self.bookmarks_tab(ui, &mut actions),
            Tab::Pendants => self.pendants_tab(ui, &mut actions),
            Tab::EditPatterns => self.edit_patterns_tab(ui, &mut actions),
            Tab::Arc => self.arc_tab(ui, &mut actions),
            Tab::BeadMaker => self.bead_maker_tab(ui, &mut actions),
            Tab::Wire => self.wire_tab(ui),
            Tab::WireParts => self.wire_parts_tab(ui),
            Tab::Stone => self.stone_tab(ui),
            Tab::Rings => self.rings_tab(ui),
            Tab::Links => self.links_tab(ui),
            Tab::WireLab => self.lab_tab(ui),
        };
        // Very small screens (phones): scroll around the page instead of squeezing it.
        let screen = ctx.screen_rect().size();
        egui::CentralPanel::default().show(ctx, |ui| {
            if screen.x < SCROLL_BELOW.x || screen.y < SCROLL_BELOW.y {
                egui::ScrollArea::both()
                    .id_salt("small_screen")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_min_size(SMALL_SCREEN_PAGE);
                        contents(ui);
                    });
            } else {
                contents(ui);
            }
        });

        for a in actions {
            self.apply(a, ctx);
        }

        if self.show_about {
            let mut open = true;
            egui::Window::new("About Bunch-a-Beads")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.heading("Bunch-a-Beads Pattern Designer");
                    ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(6.0);
                    ui.label("Design bead necklaces and bracelets without getting your beads out.");
                    ui.label("Rust rewrite of Bunch-a-Beads Pattern Design Pro (2013) by David Bunch.");
                    ui.add_space(6.0);
                    ui.label("Built with Rust and egui. Runs on Windows, Linux and macOS.");
                    ui.label(format!("Settings file: {}", self.settings_path.display()));
                });
            if !open {
                self.show_about = false;
            }
        }

        // History window: every change since the program started (up to 100), click one to go back to it.
        if self.show_history {
            let mut open = true;
            let mut go: Option<Action> = None;
            egui::Window::new("History")
                .open(&mut open)
                .default_width(320.0)
                .default_pos([ctx.screen_rect().right() - 360.0, 90.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.undo.is_empty(), egui::Button::new("⟲ Undo"))
                            .clicked()
                        {
                            go = Some(Action::Undo);
                        }
                        if ui
                            .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo ⟳"))
                            .clicked()
                        {
                            go = Some(Action::Redo);
                        }
                    });
                    ui.label(RichText::new("Click a step to go back to just after it.").small());
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .max_height(420.0)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            let n = self.undo.len();
                            if ui.selectable_label(n == 0, "Start").clicked() && n > 0 {
                                go = Some(Action::UndoSteps(n));
                            }
                            for (k, entry) in self.undo.iter().enumerate() {
                                let now = k + 1 == n;
                                let text = if now {
                                    format!("{}. {}   ◀ now", k + 1, entry.label)
                                } else {
                                    format!("{}. {}", k + 1, entry.label)
                                };
                                if ui.selectable_label(now, text).clicked() && !now {
                                    go = Some(Action::UndoSteps(n - 1 - k));
                                }
                            }
                            // Steps that were undone and can be redone, in order.
                            for (j, entry) in self.redo.iter().rev().enumerate() {
                                let text = RichText::new(format!("   {}", entry.label))
                                    .color(Color32::GRAY)
                                    .italics();
                                if ui
                                    .selectable_label(false, text)
                                    .on_hover_text("Undone: click to redo up to here")
                                    .clicked()
                                {
                                    go = Some(Action::RedoSteps(j + 1));
                                }
                            }
                        });
                });
            if !open {
                self.show_history = false;
            }
            if let Some(a) = go {
                self.apply(a, ctx);
            }
        }

        // "Save changes?" question.
        if let Some(next) = self.confirm.clone() {
            let mut choice = None;
            egui::Window::new("Save changes?")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("The current design has changes that haven't been saved.");
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(colour_button("Save", DISPLAY_GREEN)).clicked() {
                            choice = Some(0);
                        }
                        if ui.button("Don't Save").clicked() {
                            choice = Some(1);
                        }
                        if ui.button("Cancel").clicked() {
                            choice = Some(2);
                        }
                    });
                });
            match choice {
                Some(0) => {
                    self.confirm = None;
                    self.save_design();
                    if !self.dirty {
                        self.do_after(next, ctx);
                    }
                }
                Some(1) => {
                    self.confirm = None;
                    self.dirty = false;
                    self.do_after(next, ctx);
                }
                Some(_) => self.confirm = None,
                None => {}
            }
        }

        // Window title: file name, and * when there are unsaved changes.
        let name = match (&self.current_file, &self.imported_name) {
            (Some(p), _) => p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            (None, Some(n)) => format!("{n} (2013 import)"),
            (None, None) => "Untitled".into(),
        };
        let title = format!(
            "Bunch-a-Beads Pattern Designer - {name}{}",
            if self.dirty && self.has_design() { " *" } else { "" }
        );
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }

        if self.slide_show {
            let now = ctx.input(|i| i.time);
            if now >= self.next_slide_at {
                self.auto_pattern();
                self.next_slide_at = now + SLIDE_SECONDS;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    /// Called by eframe every 30 seconds and when the window closes.
    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        self.save_settings();
    }
}

/// A different starting point for the random generator every time the program
/// starts: the clock mixed with random keys that the operating system gives each
/// program (std's `RandomState`), so two starts can never line up.
fn random_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(platform::now_nanos());
    h.write_u32(platform::process_id());
    h.finish()
}

/// Names a change made directly by a control (for the History list).
fn describe_change(before: &Design, after: &Design) -> String {
    if before.mode != after.mode {
        let m = match after.mode {
            DesignMode::OnePatternLinear => "1 pattern linear",
            DesignMode::OnePatternMirrored => "1 pattern mirrored",
            DesignMode::TwoPattern => "2 patterns",
            DesignMode::Manual => "manual edit design",
        };
        format!("Design: {m}")
    } else if before.target_length_inches != after.target_length_inches {
        "Length".into()
    } else if before.use_clasp != after.use_clasp || before.clasp != after.clasp {
        "Clasp".into()
    } else if before.crimp != after.crimp || before.crimps_per_end != after.crimps_per_end {
        "Crimps".into()
    } else if before.pendant != after.pendant || before.use_pendant != after.use_pendant {
        "Pendant".into()
    } else {
        "Change".into()
    }
}

/// Local date and time for automatic file names, like 2013: "261116_1405".
fn timestamp() -> String {
    chrono::Local::now().format("%y%m%d_%H%M").to_string()
}

// ----- drawing helpers -------------------------------------------------------------

/// A number picked from a list of the usual values, with "Other…" to type
/// any value in `range`, and − / + buttons that step it by `step`.
#[allow(clippy::too_many_arguments)]
fn num_pick(
    ui: &mut egui::Ui,
    id: &str,
    v: &mut f64,
    choices: &[f64],
    step: f64,
    range: (f64, f64),
    decimals: usize,
    prefix: &str,
    suffix: &str,
) -> egui::Response {
    let show = |x: f64| {
        let t = format!("{x:.decimals$}");
        let t = if t.contains('.') {
            t.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            t
        };
        format!("{prefix}{t}{suffix}")
    };
    let other_id = egui::Id::new(id).with("other");
    let mut other = ui.data(|d| d.get_temp::<bool>(other_id)).unwrap_or(false);
    let snap = |x: f64| {
        let x = if step > 0.0 { (x / step).round() * step } else { x };
        x.clamp(range.0, range.1)
    };
    let resp = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if step > 0.0
            && ui
                .add_enabled(*v > range.0 + 1e-9, egui::Button::new("−").small())
                .on_hover_text("Less")
                .clicked()
        {
            *v = snap(*v - step);
        }
        if !choices.is_empty() {
            egui::ComboBox::from_id_salt(id)
                .selected_text(show(*v))
                .show_ui(ui, |ui| {
                    for &c in choices {
                        if ui.selectable_label((*v - c).abs() < 1e-9 && !other, show(c)).clicked() {
                            *v = c;
                            other = false;
                        }
                    }
                    if ui
                        .selectable_label(other, "Other…")
                        .on_hover_text("Type any value")
                        .clicked()
                    {
                        other = true;
                    }
                });
        }
        // Typing a value: always when there's no list, else after "Other…"
        // (or when the value isn't one of the usual ones). With a list, the
        // box goes after +, so + stays put when it comes and goes.
        let unusual = !choices.iter().any(|&c| (*v - c).abs() < 1e-9);
        let typing = |ui: &mut egui::Ui, v: &mut f64| {
            ui.add(
                egui::DragValue::new(v)
                    .range(range.0..=range.1)
                    .speed(if step > 0.0 { step / 4.0 } else { 0.1 })
                    .max_decimals(decimals)
                    .prefix(if choices.is_empty() { prefix } else { "" })
                    .suffix(if choices.is_empty() { suffix } else { "" }),
            );
        };
        if choices.is_empty() {
            typing(ui, &mut *v);
        }
        if step > 0.0
            && ui
                .add_enabled(*v < range.1 - 1e-9, egui::Button::new("+").small())
                .on_hover_text("More")
                .clicked()
        {
            *v = snap(*v + step);
        }
        if !choices.is_empty() && (other || unusual) {
            ui.add_space(4.0);
            typing(ui, &mut *v);
        }
    });
    ui.data_mut(|d| d.insert_temp(other_id, other));
    resp.response
}

/// `num_pick` for a count (steps of one).
fn num_pick_u(
    ui: &mut egui::Ui,
    id: &str,
    v: &mut u32,
    choices: &[u32],
    range: (u32, u32),
    suffix: &str,
) -> egui::Response {
    let mut f = *v as f64;
    let ch: Vec<f64> = choices.iter().map(|&c| c as f64).collect();
    let r = num_pick(
        ui,
        id,
        &mut f,
        &ch,
        1.0,
        (range.0 as f64, range.1 as f64),
        0,
        "",
        suffix,
    );
    *v = f.round().clamp(range.0 as f64, range.1 as f64) as u32;
    r
}

fn colour_button(label: &str, fill: Color32) -> egui::Button<'static> {
    egui::Button::new(RichText::new(label.to_owned()).color(Color32::BLACK)).fill(fill)
}

fn full_uv() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))
}

/// Draws a picture inside `rect`, centred. With `keep_scale`, a 12 mm bead
/// fills the box and smaller beads stay proportionally smaller.
fn paint_thumb(painter: &egui::Painter, tex: egui::TextureId, w: u32, h: u32, rect: Rect, keep_scale: bool) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let s = if keep_scale {
        rect.width().min(rect.height()) / 142f32.max(w).max(h)
    } else {
        (rect.width() / w).min(rect.height() / h) // fill the box
    };
    let r = Rect::from_center_size(rect.center(), Vec2::new(w * s, h * s));
    painter.image(tex, r, full_uv(), Color32::WHITE);
}

/// Fills the rest of `ui` with the design: each piece rotated and scaled to fit.
fn design_canvas(
    ui: &mut egui::Ui,
    images: &mut Images,
    parts: &Parts,
    placed: &[Placed],
    show_grid: bool,
    background: Background,
) {
    let size = ui.available_size();
    let _ = design_canvas_sized(ui, size, images, parts, placed, show_grid, background, None);
}

/// Like `design_canvas`, with the material list written inside the circle.
fn design_canvas_listed(
    ui: &mut egui::Ui,
    images: &mut Images,
    parts: &Parts,
    placed: &[Placed],
    show_grid: bool,
    background: Background,
    list: Option<&[String]>,
) {
    let size = ui.available_size();
    let _ = design_canvas_sized(ui, size, images, parts, placed, show_grid, background, list);
}

/// Radius of the ring of beads in a circular layout (beads sit on a circle round (0, 0)).
fn ring_radius(placed: &[Placed]) -> Option<f64> {
    placed
        .iter()
        .find(|p| matches!(p.piece, beads_core::Piece::Bead(_)))
        .map(|p| p.cx.hypot(p.cy))
}

/// Black text on light backgrounds, white on dark ones.
fn text_colour(background: Background) -> [u8; 3] {
    let [r, g, b] = background.rgb();
    if (r as u32 + g as u32 + b as u32) > 384 {
        [20, 20, 20]
    } else {
        [240, 240, 240]
    }
}

/// A picture as PNG file bytes.
fn encode_png(img: &Rgba) -> std::io::Result<Vec<u8>> {
    let mut png = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut png),
        &img.pixels,
        img.width,
        img.height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(std::io::Error::other)?;
    Ok(png)
}

/// Draws the design into an area of exactly `size`, scaled to fit it.
fn design_canvas_sized(
    ui: &mut egui::Ui,
    size: Vec2,
    images: &mut Images,
    parts: &Parts,
    placed: &[Placed],
    show_grid: bool,
    background: Background,
    list: Option<&[String]>,
) -> egui::Response {
    let ctx = ui.ctx().clone();
    let (resp, painter) = ui.allocate_painter(size, Sense::hover());
    let area = resp.rect;
    paint_background(&painter, area, show_grid, background);
    match Fit::compute(placed, area.width() as f64, area.height() as f64, 10.0) {
        Some(fit) => {
            paint_pieces(&painter, area, images, parts, placed, fit, &ctx);
            if let (Some(lines), Some(radius)) = (list.filter(|l| !l.is_empty()), ring_radius(placed)) {
                // The material list inside the circle, as large as fits.
                let half = radius * 0.62;
                let (x0, y0) = fit.apply(-half, -half);
                let (x1, y1) = fit.apply(half, half);
                let (bw, bh) = ((x1 - x0) as f32, (y1 - y0) as f32);
                let widest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1).max(1) as f32;
                let size = (bh / (lines.len() as f32 * 1.3))
                    .min(bw / (widest * 0.55))
                    .clamp(6.0, 20.0);
                let top = y0 as f32 + (bh - lines.len() as f32 * size * 1.3).max(0.0) / 2.0;
                let [r, g, b] = text_colour(background);
                for (i, line) in lines.iter().enumerate() {
                    painter.text(
                        area.min + Vec2::new(x0 as f32, top + i as f32 * size * 1.3),
                        egui::Align2::LEFT_TOP,
                        line,
                        egui::FontId::proportional(size),
                        Color32::from_rgb(r, g, b),
                    );
                }
            }
        }
        None => {
            painter.text(
                area.left_top() + Vec2::splat(10.0),
                egui::Align2::LEFT_TOP,
                "Add beads to Pattern 1, then click Draw Design",
                egui::FontId::proportional(14.0),
                Color32::GRAY,
            );
        }
    }
    resp
}

/// Fills `area` with the background colour and, optionally, the grid.
fn paint_background(painter: &egui::Painter, area: Rect, show_grid: bool, background: Background) {
    let [r, g, b] = background.rgb();
    painter.rect_filled(area, 0.0, Color32::from_rgb(r, g, b));
    if show_grid {
        // Grid lines that show up on light and dark backgrounds.
        let line = if (r as u32 + g as u32 + b as u32) > 384 {
            Color32::from_gray(205)
        } else {
            Color32::from_gray(70)
        };
        let stroke = Stroke::new(1.0_f32, line);
        let mut x = area.left();
        while x < area.right() {
            painter.line_segment([Pos2::new(x, area.top()), Pos2::new(x, area.bottom())], stroke);
            x += 24.0;
        }
        let mut y = area.top();
        while y < area.bottom() {
            painter.line_segment([Pos2::new(area.left(), y), Pos2::new(area.right(), y)], stroke);
            y += 24.0;
        }
    }
}

/// Draws each piece rotated and scaled by `fit` inside `area`.
fn paint_pieces(
    painter: &egui::Painter,
    area: Rect,
    images: &mut Images,
    parts: &Parts,
    placed: &[Placed],
    fit: Fit,
    ctx: &egui::Context,
) {
    let s = fit.scale as f32;
    for p in placed {
        let Some(file) = parts.info(p.piece).and_then(|i| i.path) else {
            continue;
        };
        let Some(img) = images.get(ctx, file) else { continue };
        let (x, y) = fit.apply(p.cx, p.cy);
        let centre = area.min + Vec2::new(x as f32, y as f32);
        let piece_size = Vec2::new(p.width as f32 * s, p.height as f32 * s);
        let shift = Vec2::new(p.x_shift as f32 * s, p.y_offset as f32 * s);
        let mut mesh = egui::Mesh::with_texture(img.texture.id());
        mesh.add_rect_with_uv(
            Rect::from_center_size(centre + shift, piece_size),
            full_uv(),
            Color32::WHITE,
        );
        mesh.rotate(egui::emath::Rot2::from_angle((p.angle_deg as f32).to_radians()), centre);
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// A change to the Wire Links link list.
#[derive(Clone, Copy)]
enum WireOp {
    Select(usize),
    AddLink,
    AddBead(usize),
    RemoveBead(usize, usize),
    /// Drag a bead: (from link, from position, to link, to position).
    MoveBead(usize, usize, usize, usize),
    Move(usize, bool),
    Duplicate(usize),
    Delete(usize),
}

/// A wire gauge drop-down ("20 ga (0.81 mm)").
fn gauge_box(ui: &mut egui::Ui, id: &str, gauge: &mut u32) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(format!("{} ga ({:.2} mm)", gauge, gauge_mm(*gauge)))
        .show_ui(ui, |ui| {
            for g in GAUGE_CHOICES {
                ui.selectable_value(gauge, g, format!("{g} ga ({:.2} mm)", gauge_mm(g)));
            }
        });
}

/// Draws a Wire Links design into an area of `size`.
fn paint_wire(
    ui: &mut egui::Ui,
    size: Vec2,
    images: &mut Images,
    parts: &Parts,
    dr: &WireDrawing,
    show_grid: bool,
    background: Background,
) {
    let ctx = ui.ctx().clone();
    let (resp, painter) = ui.allocate_painter(size, Sense::hover());
    let area = resp.rect;
    paint_background(&painter, area, show_grid, background);
    let fit = dr
        .bounds()
        .and_then(|b| Fit::for_box(b, area.width() as f64, area.height() as f64, 12.0));
    let Some(fit) = fit else {
        painter.text(
            area.left_top() + Vec2::splat(10.0),
            egui::Align2::LEFT_TOP,
            "Press Add Link, pick a bead in the list on the left, then + Bead.",
            egui::FontId::proportional(14.0),
            Color32::GRAY,
        );
        return;
    };
    paint_drawing(&painter, area, images, parts, dr, fit, &ctx);
}

/// A wire drawing scaled by `fit` into `area`: wire behind, the pieces, wire in front.
fn paint_drawing(
    painter: &egui::Painter,
    area: Rect,
    images: &mut Images,
    parts: &Parts,
    dr: &WireDrawing,
    fit: Fit,
    ctx: &egui::Context,
) {
    paint_strokes(painter, area, &dr.back, fit);
    paint_pieces(painter, area, images, parts, &dr.pieces, fit, ctx);
    paint_strokes(painter, area, &dr.front, fit);
}

/// Wire strokes (300-dpi pixel polylines) scaled by `fit` into `area`.
fn paint_strokes(painter: &egui::Painter, area: Rect, strokes: &[WireStroke], fit: Fit) {
    for st in strokes {
        let width = (st.width * fit.scale) as f32;
        if width < 0.3 || st.points.len() < 2 {
            continue; // too thin to see (e.g. highlights when zoomed far out)
        }
        let pts: Vec<Pos2> = st
            .points
            .iter()
            .map(|&(x, y)| {
                let (x, y) = fit.apply(x, y);
                area.min + Vec2::new(x as f32, y as f32)
            })
            .collect();
        let stroke = Stroke::new(width.max(0.6), Color32::from_rgb(st.rgb[0], st.rgb[1], st.rgb[2]));
        if st.closed {
            painter.add(egui::Shape::closed_line(pts, stroke));
        } else {
            painter.add(egui::Shape::line(pts, stroke));
        }
    }
}

/// One frame of a "Show Me How" animation: wire behind, the bead, the
/// see-through pliers, then the wire in front.
fn paint_anim_frame(
    painter: &egui::Painter,
    area: Rect,
    f: &AnimFrame,
    fit: Fit,
    stone: Option<egui::TextureId>,
    zoom: Zoom3d,
) {
    if let Some(sc) = &f.scene {
        paint_scene(painter, area, &sc.0, sc.1, stone, zoom);
        return;
    }
    let at = |x: f64, y: f64| {
        let (x, y) = fit.apply(x, y);
        area.min + Vec2::new(x as f32, y as f32)
    };
    paint_strokes(painter, area, &f.back, fit);
    if let (Some(r), Some(tex)) = (f.stone, stone) {
        painter.image(
            tex,
            Rect::from_two_pos(at(r.0, r.1), at(r.2, r.3)),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    if let Some(b) = f.bead {
        let c = at(b.x, b.y);
        let r = (b.r * fit.scale) as f32;
        painter.circle_filled(c, r, Color32::from_rgb(b.rgb[0], b.rgb[1], b.rgb[2]));
        painter.circle_filled(
            c + Vec2::new(-0.35 * r, -0.45 * r),
            0.22 * r,
            Color32::from_rgba_unmultiplied(255, 255, 255, 120),
        );
    }
    for t in &f.tools {
        let pts: Vec<Pos2> = t.points.iter().map(|&(x, y)| at(x, y)).collect();
        painter.add(egui::Shape::convex_polygon(
            pts,
            Color32::from_rgba_unmultiplied(t.fill[0], t.fill[1], t.fill[2], t.fill[3]),
            Stroke::new(1.0_f32, Color32::from_rgb(t.stroke[0], t.stroke[1], t.stroke[2])),
        ));
    }
    paint_strokes(painter, area, &f.front, fit);
}

/// Draws a 3D view of a Stone Wraps piece (farthest first), fitted to `area`.
/// How a 3D picture is zoomed and moved: `k` 1 fits the piece in its box.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Zoom3d {
    k: f32,
    pan: Vec2,
}

impl Zoom3d {
    const FIT: Zoom3d = Zoom3d { k: 1.0, pan: Vec2::ZERO };

    /// The mouse wheel (or a pinch) over the picture zooms about the
    /// pointer; right-drag, middle-drag or Shift-drag moves it. True when the
    /// drag moved it (so it doesn't turn it as well).
    fn handle(&mut self, ui: &egui::Ui, resp: &egui::Response) -> bool {
        if resp.hovered() {
            let (scroll, pinch, pos) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta(), i.pointer.hover_pos()));
            let f = (scroll * 0.0015).exp() * pinch;
            if (f - 1.0).abs() > 1e-4 {
                self.zoom_by(f, pos.map(|p| p - resp.rect.center()));
            }
        }
        let pan = resp.dragged_by(egui::PointerButton::Secondary)
            || resp.dragged_by(egui::PointerButton::Middle)
            || (resp.dragged() && ui.input(|i| i.modifiers.shift));
        if pan {
            self.pan += resp.drag_delta();
        }
        pan
    }

    /// Zoom by `f`, keeping the point `about` (from the box's middle) still.
    fn zoom_by(&mut self, f: f32, about: Option<Vec2>) {
        let k2 = (self.k * f).clamp(0.5, 10.0);
        let f = k2 / self.k;
        let p = about.unwrap_or(Vec2::ZERO);
        self.pan = p - (p - self.pan) * f;
        self.k = k2;
    }
}

/// Zoom buttons for a 3D picture: smaller, bigger, and back to fit.
fn zoom_row(ui: &mut egui::Ui, z: &mut Zoom3d) {
    ui.spacing_mut().item_spacing.x = 2.0;
    if ui.button("−").on_hover_text("Zoom out").clicked() {
        z.zoom_by(1.0 / 1.25, None);
    }
    if ui.button("+").on_hover_text("Zoom in (or use the mouse wheel over the picture)").clicked() {
        z.zoom_by(1.25, None);
    }
    if ui
        .add_enabled(*z != Zoom3d::FIT, egui::Button::new("Fit"))
        .on_hover_text("The whole piece in the picture")
        .clicked()
    {
        *z = Zoom3d::FIT;
    }
    ui.spacing_mut().item_spacing.x = 8.0;
}

fn paint_scene(
    painter: &egui::Painter,
    area: Rect,
    scene: &Scene3d,
    view: View3d,
    stone: Option<egui::TextureId>,
    zoom: Zoom3d,
) {
    // Zoomed in, the picture stays inside its box.
    let painter = &painter.with_clip_rect(area);
    let scale = (area.width().min(area.height()) as f64 - 20.0).max(10.0) / (2.0 * scene.radius()) * zoom.k as f64;
    let c = area.center() + zoom.pan;
    let at = |p: (f64, f64)| Pos2::new(c.x + (p.0 * scale) as f32, c.y + (p.1 * scale) as f32);
    let col = |rgb: [u8; 3]| Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    // Stone triangles are gathered into one mesh until something else comes.
    let mut mesh: Option<(bool, egui::Mesh)> = None;
    let flush = |mesh: &mut Option<(bool, egui::Mesh)>| {
        if let Some((_, m)) = mesh.take() {
            painter.add(egui::Shape::mesh(m));
        }
    };
    for item in scene.items(view) {
        match item {
            Item3d::Tri {
                pts,
                uv,
                shade,
                textured,
                rgb,
            } => {
                let textured = textured && stone.is_some();
                if mesh.as_ref().is_some_and(|m| m.0 != textured) {
                    flush(&mut mesh);
                }
                let (_, m) = mesh.get_or_insert_with(|| {
                    let mut m = egui::Mesh::default();
                    if textured {
                        if let Some(t) = stone {
                            m.texture_id = t;
                        }
                    }
                    (textured, m)
                });
                let base = m.vertices.len() as u32;
                for k in 0..3 {
                    let sh = shade[k].clamp(0.0, 1.0);
                    let (uvp, color) = if textured {
                        (Pos2::new(uv[k][0], uv[k][1]), Color32::from_gray((sh * 255.0) as u8))
                    } else {
                        (egui::epaint::WHITE_UV, col(rgb.map(|v| (v as f32 * sh) as u8)))
                    };
                    m.vertices.push(egui::epaint::Vertex {
                        pos: at(pts[k]),
                        uv: uvp,
                        color,
                    });
                }
                m.indices.extend([base, base + 1, base + 2]);
            }
            Item3d::Seg {
                pts,
                d,
                edge,
                body,
                light,
                ext,
            } => {
                flush(&mut mesh);
                let w = (d * scale) as f32;
                let line = |p: &[(f64, f64)], width: f32, rgb: [u8; 3], dy: f64| {
                    let pts: Vec<Pos2> = p.iter().map(|q| at((q.0, q.1 + dy))).collect();
                    painter.add(egui::Shape::line(pts, Stroke::new(width, col(rgb))));
                };
                // Rounded ends (egui's lines are square), the edge half a wire
                // short; or (with `ext`) the whole edge, and the body reaching
                // over the joins.
                let (trimmed, along) = if ext.is_empty() {
                    (seg_edge(&pts, d), &pts)
                } else {
                    (pts.clone(), &ext)
                };
                if trimmed.len() > 1 {
                    line(&trimmed, w, edge, 0.0);
                    for q in [trimmed[0], trimmed[trimmed.len() - 1]] {
                        painter.circle_filled(at(q), w / 2.0, col(edge));
                    }
                }
                line(along, w * 0.72, body, 0.0);
                for q in [along[0], along[along.len() - 1]] {
                    painter.circle_filled(at(q), w * 0.36, col(body));
                }
                if w > 2.0 {
                    line(along, w * 0.24, light, -d * 0.16);
                }
            }
            Item3d::Ball { c: bc, r, rgb } => {
                flush(&mut mesh);
                let r = (r * scale) as f32;
                let p = at(bc);
                painter.circle_filled(p, r, col(rgb));
                painter.circle_filled(
                    p + Vec2::new(-0.35 * r, -0.45 * r),
                    0.22 * r,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 120),
                );
            }
        }
    }
    flush(&mut mesh);
}

/// The name of an entry on the Wire Parts tab.
fn source_name(src: AnimSource) -> String {
    match src {
        AnimSource::Part(k) => k.label().to_string(),
        AnimSource::Loop(LoopStyle::Wrapped) => "Wrapped loop".into(),
        AnimSource::Loop(LoopStyle::Simple) => "Simple loop".into(),
        AnimSource::Stone => "Frame wrap".into(),
        AnimSource::Ring => "Ring, bangle or cuff".into(),
        AnimSource::Links => "Chain links".into(),
    }
}

/// What one animation frame covers, px (to fit a drawing of it).
fn anim_frame_bounds(f: &AnimFrame) -> Option<(f64, f64, f64, f64)> {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for st in f.back.iter().chain(&f.front) {
        let r = st.width / 2.0;
        for &(x, y) in &st.points {
            b = (b.0.min(x - r), b.1.min(y - r), b.2.max(x + r), b.3.max(y + r));
        }
    }
    if let Some(bd) = f.bead {
        b = (
            b.0.min(bd.x - bd.r),
            b.1.min(bd.y - bd.r),
            b.2.max(bd.x + bd.r),
            b.3.max(bd.y + bd.r),
        );
    }
    if let Some(r) = f.stone {
        b = (b.0.min(r.0), b.1.min(r.1), b.2.max(r.2), b.3.max(r.3));
    }
    (b.2 > b.0 && b.3 > b.1).then_some(b)
}
