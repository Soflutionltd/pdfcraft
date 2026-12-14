//! Soflution: the menu bar laid out as Slate's, which follows Adobe Acrobat's: the same menus, in the
//! same order, with the same entries. Every entry runs a real command: the registry's where PdfCraft
//! has one, else one of [`COMMANDS`], handled here. PdfCraft's other menu commands follow Slate's
//! entries in each menu, after a separator, so none is lost.
//!
//! Labels are translated under the [`CONTEXT`] context, so a language can word an entry as Slate
//! does; a language without that row shows the plain translation of the same English.

use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use craft::menu::{CommandRef, Item, ItemRole, Menu, MenuBar, MenuRole, Node, Platforms};

use super::{
    ACTUAL_SIZE, CUT, DELETE, DISPLAY, EXPORT, FILL, FIT_HEIGHT, FIT_WIDTH, PAGE_LEVEL, PANELS, PASTE, PROTECT, QUIT, ROTATE_CCW, ROTATE_CW,
    SELECT_ALL, SEP, ZOOM_IN, ZOOM_OUT,
};
use crate::PdfCraftApp;

/// The translation context of the menu labels.
pub(crate) const CONTEXT: &str = "slate menu";

pub(crate) const ABOUT_PLUGINS: &str = "soflution.about_plugins";
pub(crate) const ACCESSIBILITY_SETUP: &str = "soflution.accessibility_setup";
pub(crate) const ALL_RECENT: &str = "soflution.all_recent";
pub(crate) const SAVE_COPY: &str = "soflution.save_copy";
pub(crate) const EXPORT_NOTES: &str = "soflution.export_notes";
pub(crate) const SHARE: &str = "soflution.share";
pub(crate) const SPECIAL_CHARACTERS: &str = "soflution.special_characters";
pub(crate) const PREPRESS_PANEL: &str = "soflution.prepress_panel";
pub(crate) const RIGHT_TOOLBAR: &str = "soflution.right_toolbar";
pub(crate) const CLASSIC_INTERFACE: &str = "soflution.classic_interface";
pub(crate) const READ_ALOUD: &str = "soflution.read_aloud";
pub(crate) const WINDOW_FILL: &str = "soflution.window.fill";
pub(crate) const WINDOW_CENTER: &str = "soflution.window.center";
pub(crate) const WINDOW_LEFT: &str = "soflution.window.left";
pub(crate) const WINDOW_RIGHT: &str = "soflution.window.right";
pub(crate) const WINDOW_MAIN_DISPLAY: &str = "soflution.window.main_display";
pub(crate) const NEW_WINDOW: &str = "soflution.window.new";
pub(crate) const CASCADE: &str = "soflution.window.cascade";
pub(crate) const TILE_HORIZONTAL: &str = "soflution.window.tile_horizontal";
pub(crate) const TILE_VERTICAL: &str = "soflution.window.tile_vertical";
pub(crate) const MINIMIZE: &str = "soflution.window.minimize";
pub(crate) const HELP_AI: &str = "soflution.help.ai";
pub(crate) const HELP_TUTORIALS: &str = "soflution.help.tutorials";
pub(crate) const WHATS_NEW: &str = "soflution.help.whats_new";

/// The commands this module adds: id, English label (the palette's and the shortcuts window's) and icon.
pub(crate) const COMMANDS: &[(&str, &str, &str)] = &[
    (ABOUT_PLUGINS, "About PdfCraft Plug-ins…", "info"),
    (ACCESSIBILITY_SETUP, "Accessibility Setup Assistant…", "accessibility"),
    (ALL_RECENT, "All Recent Files…", "clock"),
    (SAVE_COPY, "Save a Copy…", "copy"),
    (EXPORT_NOTES, "Export notes as JSON…", "file-code"),
    (SHARE, "Share File by Email", "send"),
    (SPECIAL_CHARACTERS, "Special Characters…", "type"),
    (PREPRESS_PANEL, "Open Print Production Panel", "printer"),
    (RIGHT_TOOLBAR, "Right Toolbar", "panel-right"),
    (CLASSIC_INTERFACE, "Disable the New Interface", "layout_grid"),
    (READ_ALOUD, "Read Out Loud", "book-open"),
    (WINDOW_FILL, "Fill", "maximize"),
    (WINDOW_CENTER, "Center", "target"),
    (WINDOW_LEFT, "Move window to the left", "panel-left"),
    (WINDOW_RIGHT, "Move window to the right", "panel-right"),
    (WINDOW_MAIN_DISPLAY, "Move to Main Display", "move-right"),
    (NEW_WINDOW, "New Window", "copy-plus"),
    (CASCADE, "Cascade", "layers"),
    (TILE_HORIZONTAL, "Tile horizontally", "rows-3"),
    (TILE_VERTICAL, "Tile vertically", "columns-2"),
    (MINIMIZE, "Minimize", "minimize-2"),
    (HELP_AI, "How to Use the AI Assistant", "sparkles"),
    (HELP_TUTORIALS, "PdfCraft Tutorials", "book-open"),
    (WHATS_NEW, "What’s New in PdfCraft", "sparkles"),
];

/// Where the AI assistant's guide, the tutorials and the release notes live.
const AI_GUIDE: &str = "https://github.com/Soflutionltd/pdfcraft#built-for-agents-too";
const TUTORIALS: &str = "https://github.com/Soflutionltd/pdfcraft#get-started";
const RELEASES: &str = "https://github.com/Soflutionltd/pdfcraft/releases";

/// The entries Slate lists twice, or that PdfCraft's own items also list: the same command, told
/// apart by a `menu` parameter, as the menus key their items by command.
const ALIASES: &[(&str, &str)] = &[
    ("file.save_as", "other"),
    ("file.save_as", "export"),
    ("protect.password", "protection"),
    ("redact.mark", "protection"),
    ("view.tools_pane", "show_hide"),
    ("edit.edit_text", "help"),
    ("app.preferences", "account"),
    ("view.palette", "help"),
    ("form.add.signature", "request"),
    ("comment.list", "tracker"),
    ("sign.fill.signature", "edit"),
];

/// The alias of `id` in menu `menu`.
fn alias(id: &str, menu: &str) -> CommandRef {
    debug_assert!(ALIASES.contains(&(id, menu)), "{id} in {menu} is a listed alias");
    CommandRef::with_params(id, serde_json::json!({ "menu": menu }))
}

/// Every alias, for the command states the menus read.
pub(crate) fn aliases() -> impl Iterator<Item = CommandRef> {
    ALIASES.iter().map(|(id, menu)| alias(id, menu))
}

/// Whether `id` is one of this module's commands.
pub(crate) fn owns(id: &str) -> bool {
    COMMANDS.iter().any(|(own, ..)| *own == id)
}

/// The English label of this module's command `id`.
pub(crate) fn english(id: &str) -> Option<&'static str> {
    COMMANDS.iter().find(|(own, ..)| *own == id).map(|(_, label, _)| *label)
}

/// A label in the menus' context.
fn t(english: &str) -> String {
    tl_ctx!(CONTEXT, english).to_string()
}

/// A submenu labelled in the menus' context.
fn sub(english: &'static str, children: Vec<Node>) -> Node {
    Node::submenu(t(english), children).english(english)
}

const MAC: Platforms = Platforms::MAC;
const NOT_MAC: Platforms = Platforms::ALL.without(Platforms::MAC);

/// The menus' place of a command, for the shortcuts window: English titles, top menu first.
pub(crate) fn path(id: &str) -> Option<&'static [&'static str]> {
    const PLACES: &[(&[&str], &[&str])] = &[
        (
            &[
                "file.open",
                "page.combine",
                "file.save",
                "file.save_as",
                SAVE_COPY,
                "optimize.reduce",
                "protect.password",
                SHARE,
                "print.dialog",
                "edit.find",
                "edit.advanced_search",
                "file.properties",
                "file.close",
                "file.close_all",
                "file.revert",
                "file.pin_folder",
                "optimize.advanced",
                "file.word_count",
            ],
            &["File"],
        ),
        (&["create.file", "create.blank", "create.multiple", "create.multiple_separate", "create.images", "create.clipboard"], &["File", "Create"]),
        (&[EXPORT_NOTES], &["File", "Save As Other"]),
        (&["export.docx", "export.image", "export.pptx", "export.rtf", "export.html", "export.text", "export.all_images"], &["File", "Export a PDF"]),
        (&["protect.remove", "protect.unlock", "protect.properties"], &["File", "Protect"]),
        (&["edit.undo", "edit.redo", "comment.copy", "comment.paste"], &["Edit", "Undo, Redo & More"]),
        (
            &[
                "edit.copy",
                "edit.edit_text",
                "edit.text",
                "page.delete",
                "page.rotate",
                "page.rotate_ccw",
                "page.organize",
                "redact.mark",
                "ocr.recognize",
                "form.prepare",
                SPECIAL_CHARACTERS,
                "edit.replace",
                "edit.column_select",
                "edit.snapshot",
                "edit.attach",
                "form.clear",
            ],
            &["Edit"],
        ),
        (&["edit.image"], &["Edit", "Add Image"]),
        (
            &[
                "page.insert_blank",
                "page.insert",
                "page.replace",
                "page.extract",
                "page.split",
                "page.duplicate",
                "page.rotate_dialog",
                "page.reverse",
                "page.crop",
                "page.boxes",
                "page.number",
                "page.properties",
                "bookmark.add",
                "bookmark.from_structure",
                "bookmark.from_text_styles",
            ],
            &["Edit", "Pages"],
        ),
        (
            &[
                "sign.fill.signature.change",
                "sign.fill.initials.change",
                "sign.fill.signature.remove",
                "sign.fill.initials.remove",
                "sign.digital",
                "sign.certify",
                "sign.certify_invisible",
                "form.add.signature",
                "sign.validate",
                "sign.panel",
            ],
            &["Edit", "Sign"],
        ),
        (&[ROTATE_CW, ROTATE_CCW], &["View", "Rotate View"]),
        (
            &[
                "view.previous_page",
                "view.next_page",
                "view.first_page",
                "view.last_page",
                "view.focus_page_input",
                "view.previous_view",
                "view.next_view",
            ],
            &["View", "Page Navigation"],
        ),
        (&["view.tools_pane", "view.side_panel"], &["View", "Display"]),
        (DISPLAY, &["View", "Display"]),
        (&[FIT_WIDTH, ZOOM_IN, ZOOM_OUT, ACTUAL_SIZE, PAGE_LEVEL, FIT_HEIGHT, "view.fit_visible", "view.marquee_zoom"], &["View", "Zoom"]),
        (&["prepress.convert_colors", PREPRESS_PANEL], &["View", "Use Print Production"]),
        (&[RIGHT_TOOLBAR, "view.rulers", crate::viewer_prefs::TOGGLE], &["View", "Show/Hide"]),
        (&["view.theme.system", "view.theme.light", "view.theme.dark"], &["View", "Display Theme"]),
        (&[READ_ALOUD], &["View", "Read Out Loud"]),
        (
            &[
                "view.read_mode",
                "view.full_screen",
                CLASSIC_INTERFACE,
                "view.split",
                "view.full_screen_with_menu_bar",
                "comment.list",
                "form.fields",
                "ui.dock.reset",
                "view.palette",
            ],
            &["View"],
        ),
        (&[WINDOW_LEFT, WINDOW_RIGHT], &["Window", "Move & Resize"]),
        (&[TILE_HORIZONTAL, TILE_VERTICAL], &["Window", "Tile"]),
        (&[WINDOW_FILL, WINDOW_CENTER, WINDOW_MAIN_DISPLAY, NEW_WINDOW, CASCADE, MINIMIZE, "view.next_tab", "view.previous_tab"], &["Window"]),
        (
            &[
                HELP_AI,
                "help.app_page",
                HELP_TUTORIALS,
                WHATS_NEW,
                "help.check_updates",
                "help.shortcuts",
                "help.github",
                "help.website",
                "help.discord",
            ],
            &["Help"],
        ),
        (&["help.about", ABOUT_PLUGINS, "app.preferences", ACCESSIBILITY_SETUP], &["PdfCraft"]),
    ];
    if id == SEP {
        return None;
    }
    if FILL.iter().any(|(fill, _)| *fill == id) {
        return Some(&["Edit", "Sign", "Fill & Sign"]);
    }
    PLACES.iter().find(|(ids, _)| ids.contains(&id)).map(|(_, path)| *path)
}

impl PdfCraftApp {
    /// A registry or module command under a label of the menus' context, with its shortcut.
    fn slate_item(&self, id: &'static str, english: &'static str, mac: bool) -> Node {
        match self.menu_item(id, Some(&t(english)), mac) {
            Node::Item(item) => Node::Item(item.english(english)),
            other => other,
        }
    }

    /// An alias of a command (no shortcut: the command's own item shows it).
    fn slate_alias(id: &'static str, menu: &'static str, english: &'static str) -> Node {
        Item::new(alias(id, menu), t(english)).english(english).into()
    }

    /// The menus, Slate's entries first. See the module docs.
    pub(crate) fn slate_menu_bar(&self, ctx: &egui::Context) -> MenuBar {
        let mac = crate::commands::mac_shortcuts(ctx);
        let item = |id: &'static str, english: &'static str| self.slate_item(id, english, mac);
        let own = |id: &'static str| self.menu_item(id, None, mac);
        let list = |ids: &[&'static str]| -> Vec<Node> { ids.iter().map(|&id| if id == SEP { Node::Separator } else { own(id) }).collect() };
        let only = |node: Node, platforms: Platforms| -> Node {
            match node {
                Node::Item(it) => Node::Item(it.platforms(platforms)),
                other => other.platforms(platforms),
            }
        };

        // The app menu (macOS): About, About Plug-ins, Preferences, the Accessibility Setup Assistant;
        // the layout adds Services, Hide, Show All and Quit.
        let app_menu = vec![
            item("help.about", "About PdfCraft"),
            item(ABOUT_PLUGINS, "About PdfCraft Plug-ins…"),
            Node::Separator,
            item("app.preferences", "Preferences…"),
            item(ACCESSIBILITY_SETUP, "Accessibility Setup Assistant…"),
            Node::Separator,
            Node::Item(match own(QUIT) {
                Node::Item(it) => it.role(ItemRole::Quit),
                _ => Item::new(QUIT, t("Quit")).role(ItemRole::Quit),
            }),
        ];

        let mut recent = match self.recent_menu(mac) {
            Node::Submenu { children, .. } => children,
            _ => Vec::new(),
        };
        if !recent.is_empty() {
            recent.push(Node::Separator);
        }
        recent.push(item(ALL_RECENT, "All Recent Files…"));
        let file = {
            let mut nodes = vec![
                item("file.open", "Open…"),
                sub("Open Recent Files", recent),
                sub(
                    "Create",
                    [item("create.file", "Create PDF"), item("create.blank", "Create Blank Page"), Node::Separator]
                        .into_iter()
                        .chain(list(&["create.multiple", "create.multiple_separate", "create.images", "create.clipboard"]))
                        .collect(),
                ),
                item("page.combine", "Combine Files"),
                Node::Separator,
                item("file.save", "Save"),
                item("file.save_as", "Save As…"),
                item(SAVE_COPY, "Save a Copy…"),
                sub("Save As Other", vec![Self::slate_alias("file.save_as", "other", "Edited PDF"), item(EXPORT_NOTES, "Notes JSON")]),
                item("optimize.reduce", "Compress a PDF File"),
                sub(
                    "Export a PDF",
                    [
                        Self::slate_alias("file.save_as", "export", "Edited PDF…"),
                        item("export.docx", "Microsoft Word"),
                        item("export.image", "Image"),
                        Node::Separator,
                    ]
                    .into_iter()
                    .chain(list(&EXPORT[1..].iter().copied().filter(|id| !matches!(*id, "export.docx" | "export.image")).collect::<Vec<_>>()))
                    .collect(),
                ),
                item("protect.password", "Protect Using Password"),
                Node::Separator,
                Self::slate_alias("form.add.signature", "request", "Request E-signatures"),
                only(item(SHARE, "Share File"), MAC),
                Node::Separator,
                item("print.dialog", "Print…"),
                item("edit.find", "Search"),
                item("edit.advanced_search", "Advanced Search"),
                Node::Separator,
                item("file.properties", "Document Properties…"),
                Node::Separator,
                item("file.close", "Close File"),
                Node::Separator,
            ];
            nodes.extend(list(&["file.close_all", "file.revert", "file.pin_folder", SEP, "optimize.advanced", "file.word_count"]));
            nodes.push(sub("Protect", list(&PROTECT[1..])));
            nodes
        };

        let pages: Vec<&'static str> =
            super::PAGES.iter().copied().filter(|id| !matches!(*id, "page.organize" | "page.delete" | "page.rotate" | "page.rotate_ccw")).collect();
        let mut fill_sign: Vec<Node> = FILL.iter().map(|&(id, label)| self.menu_item(id, Some(tl!(label)), mac)).collect();
        fill_sign.retain(|n| !matches!(n, Node::Item(it) if it.command.id == "sign.fill.signature"));
        let mut sign = vec![sub("Fill & Sign", fill_sign)];
        sign.extend(list(super::SIGN).into_iter().filter(|n| !matches!(n, Node::Item(it) if it.command.id == "form.add.signature")));
        let edit = {
            let mut nodes = vec![
                item(CUT, "Cut"),
                item("edit.copy", "Copy"),
                item(PASTE, "Paste"),
                item(SELECT_ALL, "Select All"),
                sub(
                    "Undo, Redo & More",
                    vec![
                        item("edit.undo", "Undo"),
                        item("edit.redo", "Redo"),
                        Node::Separator,
                        own(DELETE),
                        Node::Separator,
                        own("comment.copy"),
                        own("comment.paste"),
                    ],
                ),
                Node::Separator,
                item("edit.edit_text", "Edit PDF"),
                item("edit.text", "Add Text"),
                sub("Add Image", vec![item("edit.image", "From File…")]),
                Self::slate_alias("sign.fill.signature", "edit", "Add Signature"),
                Node::Separator,
                item("page.delete", "Delete Page"),
                item("page.rotate", "Rotate Page (Clockwise)"),
                item("page.rotate_ccw", "Rotate Page (Counterclockwise)"),
                item("page.organize", "Organize Pages"),
                Node::Separator,
                item("redact.mark", "Redact a PDF"),
                item("ocr.recognize", "Scan & OCR"),
                item("form.prepare", "Prepare Form"),
                sub(
                    "Protection",
                    vec![
                        Self::slate_alias("protect.password", "protection", "Add Password"),
                        Self::slate_alias("redact.mark", "protection", "Redact a PDF"),
                    ],
                ),
                Node::Separator,
                only(item(SPECIAL_CHARACTERS, "Special Characters…"), MAC),
                Node::Separator,
            ];
            nodes.extend(list(&["edit.replace", SEP, "edit.column_select", "edit.snapshot", SEP, "edit.attach", "form.clear", SEP]));
            nodes.push(sub("Pages", list(&pages)));
            nodes.push(sub("Sign", sign));
            if !cfg!(target_os = "macos") {
                nodes.push(Node::Separator);
                nodes.push(Node::Item(match own("app.preferences") {
                    Node::Item(it) => it.role(ItemRole::Settings),
                    _ => Item::new("app.preferences", t("Preferences…")).role(ItemRole::Settings),
                }));
            }
            nodes
        };

        let view = {
            let mut display = vec![item("view.tools_pane", "All Tools"), item("view.side_panel", "Side Panels"), Node::Separator];
            display.extend(list(DISPLAY));
            display.push(Node::Separator);
            display.push(Node::submenu(
                tl!("Side panels"),
                PANELS
                    .iter()
                    .map(|(_, name, label)| {
                        Item::new(CommandRef::with_params(super::PANEL, serde_json::json!({ "panel": name })), tl!(label)).radio(false).into()
                    })
                    .collect(),
            ));
            let mut nodes = vec![
                sub("Rotate View", vec![item(ROTATE_CW, "Clockwise"), item(ROTATE_CCW, "Counterclockwise")]),
                sub(
                    "Page Navigation",
                    [item("view.previous_page", "Previous Page"), item("view.next_page", "Next Page"), Node::Separator]
                        .into_iter()
                        .chain(list(&[
                            "view.first_page",
                            "view.last_page",
                            SEP,
                            "view.focus_page_input",
                            SEP,
                            "view.previous_view",
                            "view.next_view",
                        ]))
                        .collect(),
                ),
                sub("Display", display),
                sub(
                    "Zoom",
                    [item(FIT_WIDTH, "Page Width"), item(ZOOM_IN, "Zoom In"), item(ZOOM_OUT, "Zoom Out"), Node::Separator]
                        .into_iter()
                        .chain(list(&[ACTUAL_SIZE, PAGE_LEVEL, FIT_HEIGHT, "view.fit_visible", SEP, "view.marquee_zoom"]))
                        .collect(),
                ),
                Node::Separator,
                sub(
                    "Use Print Production",
                    vec![item("prepress.convert_colors", "Convert Colors…"), item(PREPRESS_PANEL, "Open Print Production Panel")],
                ),
                Node::Separator,
                item("view.read_mode", "Reading Mode"),
                item("view.full_screen", "Full Screen Mode"),
                Node::Separator,
                sub(
                    "Show/Hide",
                    vec![
                        Self::slate_alias("view.tools_pane", "show_hide", "All Tools"),
                        item(RIGHT_TOOLBAR, "Right Toolbar"),
                        Node::Separator,
                        own("view.rulers"),
                        own(crate::viewer_prefs::TOGGLE),
                    ],
                ),
                sub("Display Theme", vec![item("view.theme.system", "System"), item("view.theme.light", "Light"), item("view.theme.dark", "Dark")]),
                item(CLASSIC_INTERFACE, "Disable the New Interface"),
                Node::Separator,
                sub("Read Out Loud", vec![item(READ_ALOUD, "Read Aloud")]),
                Self::slate_alias("comment.list", "tracker", "Tracker…"),
                Node::Separator,
            ];
            nodes.extend(list(&["view.split", "view.full_screen_with_menu_bar", SEP, "comment.list", "form.fields", "ui.dock.reset", SEP]));
            nodes.push(own("view.palette"));
            nodes
        };

        let window = {
            let mut nodes = vec![
                only(item(WINDOW_FILL, "Fill"), MAC),
                only(item(WINDOW_CENTER, "Center"), MAC),
                only(sub("Move & Resize", vec![item(WINDOW_LEFT, "Left"), item(WINDOW_RIGHT, "Right")]), MAC),
                Node::Separator,
                only(item(WINDOW_MAIN_DISPLAY, "Move to Main Display"), MAC),
                item(NEW_WINDOW, "New Window"),
                Node::Separator,
                item(CASCADE, "Cascade"),
                sub("Tile", vec![item(TILE_HORIZONTAL, "Horizontal"), item(TILE_VERTICAL, "Vertical")]),
                // macOS's layout adds the system's Minimize at the top of this menu.
                only(item(MINIMIZE, "Minimize"), NOT_MAC),
                Node::Separator,
            ];
            nodes.extend(list(super::WINDOW));
            nodes
        };

        let help = {
            let mut nodes = vec![
                Self::slate_alias("view.palette", "help", "Search"),
                item(HELP_AI, "How to Use the AI Assistant"),
                Node::Separator,
                Self::slate_alias("edit.edit_text", "help", "“Edit a PDF” Help"),
                item("help.app_page", "PdfCraft Help"),
                item(HELP_TUTORIALS, "PdfCraft Tutorials"),
                item(WHATS_NEW, "What’s New in PdfCraft"),
                Node::Separator,
                Self::slate_alias("app.preferences", "account", "Manage My Account…"),
                item("help.check_updates", "Check for Updates"),
                Node::Separator,
            ];
            nodes.extend(list(&["help.shortcuts", SEP, "help.github", "help.website", "help.discord"]));
            if !cfg!(target_os = "macos") {
                nodes.push(Node::Separator);
                nodes.push(Node::Item(match own("help.about") {
                    Node::Item(it) => it.role(ItemRole::About),
                    _ => Item::new("help.about", t("About PdfCraft")).role(ItemRole::About),
                }));
            }
            nodes
        };

        let mut menus = Vec::new();
        let titled = |english: &'static str, nodes: Vec<Node>| Menu::new(t(english), nodes).english(english);
        let mut file = file;
        let mut edit = edit;
        let mut view = view;
        let mut help = help;
        // View ▸ Tools lists only what no other menu already holds.
        let mut used = Vec::new();
        for nodes in [&file, &edit, &view, &window, &help] {
            ids(nodes, &mut used);
        }
        let palette = view.len() - 1;
        view.insert(palette, Node::submenu(tl!("Tools"), self.tools_menu(&used, mac)));
        for nodes in [&mut file, &mut edit, &mut view, &mut help] {
            craft::menu::tidy(nodes);
        }
        if cfg!(target_os = "macos") {
            menus.push(Menu::new(super::APP_NAME, app_menu).role(MenuRole::App));
        } else {
            // The layout puts the tagged Quit last in File.
            file.push(Node::Item(match own(QUIT) {
                Node::Item(it) => it.role(ItemRole::Quit),
                _ => Item::new(QUIT, t("Quit")).role(ItemRole::Quit),
            }));
        }
        menus.extend([
            titled("File", file).role(MenuRole::File),
            titled("Edit", edit).role(MenuRole::Edit),
            titled("View", view).role(MenuRole::View),
            titled("Window", window).role(MenuRole::Window),
            titled("Help", help).role(MenuRole::Help),
        ]);
        MenuBar::new(menus).documents(self.menu_documents())
    }
}

/// Whether this module's command `id` can run now.
pub(crate) fn enabled(app: &PdfCraftApp, id: &str) -> bool {
    let has_doc = app.active.is_some_and(|i| i < app.views.len());
    match id {
        SAVE_COPY | EXPORT_NOTES | PREPRESS_PANEL => has_doc,
        SHARE => has_doc && cfg!(target_os = "macos"),
        // Reading aloud runs a system voice on a thread of its own: not in the browser.
        READ_ALOUD => app.read_aloud.active() || (has_doc && !cfg!(target_arch = "wasm32")),
        CASCADE => app.panes.split.is_some(),
        TILE_HORIZONTAL | TILE_VERTICAL => has_doc,
        SPECIAL_CHARACTERS | WINDOW_FILL | WINDOW_CENTER | WINDOW_LEFT | WINDOW_RIGHT | WINDOW_MAIN_DISPLAY => cfg!(target_os = "macos"),
        NEW_WINDOW => !cfg!(target_arch = "wasm32"),
        _ => owns(id),
    }
}

/// The checked state of this module's toggles; `None` for its other commands.
pub(crate) fn checked(app: &PdfCraftApp, id: &str) -> Option<bool> {
    Some(match id {
        RIGHT_TOOLBAR => crate::side_panels::toolbar_visible(app),
        CLASSIC_INTERFACE => app.classic_interface,
        READ_ALOUD => app.read_aloud.active(),
        _ => return None,
    })
}

impl PdfCraftApp {
    /// Runs this module's command `id`. `false` when `id` is not one of them.
    pub(crate) fn run_slate_command(&mut self, ctx: &egui::Context, id: &str) -> bool {
        if !owns(id) {
            return false;
        }
        match id {
            ABOUT_PLUGINS => self.open_about(craft::ui::patterns::form_dialogs::AboutTab::Models),
            ACCESSIBILITY_SETUP => self.open_preferences_at("appearance"),
            ALL_RECENT => {
                self.active = None;
                self.combine_tab.focused = false;
            }
            SAVE_COPY => {
                self.save_active(ctx, crate::SaveTarget::Copy);
            }
            EXPORT_NOTES => self.export_notes_json(),
            SHARE => self.share_active(),
            SPECIAL_CHARACTERS => macos::character_palette(),
            PREPRESS_PANEL => {
                if let Some(group) = pdfcraft_engine::catalog::group("print_production") {
                    self.select_tool(ctx, group.id);
                }
            }
            RIGHT_TOOLBAR => {
                let shown = crate::side_panels::toolbar_visible(self);
                crate::side_panels::set_panel_visible(self, crate::side_panels::PanelId::Toolbar, !shown);
            }
            CLASSIC_INTERFACE => {
                self.classic_interface = !self.classic_interface;
                ctx.request_repaint();
            }
            READ_ALOUD => self.toggle_read_aloud(),
            WINDOW_FILL => macos::arrange(macos::Place::Fill),
            WINDOW_CENTER => macos::arrange(macos::Place::Center),
            WINDOW_LEFT => macos::arrange(macos::Place::Left),
            WINDOW_RIGHT => macos::arrange(macos::Place::Right),
            WINDOW_MAIN_DISPLAY => macos::arrange(macos::Place::MainDisplay),
            NEW_WINDOW => {
                if let Err(e) = open_new_window() {
                    self.notify_fmt("Couldn't open a new window: {e}", &[("e", &e.to_string())]);
                }
            }
            CASCADE => self.unsplit(),
            TILE_HORIZONTAL | TILE_VERTICAL => {
                if let Some(i) = self.active {
                    self.split_tab(ctx, i, id == TILE_HORIZONTAL);
                }
            }
            MINIMIZE => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            HELP_AI => self.open_url(AI_GUIDE),
            HELP_TUTORIALS => self.open_url(TUTORIALS),
            WHATS_NEW => self.open_url(RELEASES),
            _ => return false,
        }
        true
    }

    /// File ▸ Save As Other ▸ Notes JSON: the active document's comments, one object each, as Slate wrote them.
    fn export_notes_json(&mut self) {
        let Some((_, id)) = self.active_ids() else { return };
        let Some(doc) = self.session.get(id) else { return };
        let notes: Vec<serde_json::Value> = doc
            .info
            .annotations
            .iter()
            .filter(|a| !matches!(a.subtype.as_str(), "Link" | "Widget" | "Popup"))
            .map(|a| {
                serde_json::json!({
                    "page": a.page + 1,
                    "type": a.subtype,
                    "author": a.author,
                    "contents": a.contents,
                    "modified": a.modified_pdf,
                    "name": a.name,
                    "inReplyTo": a.in_reply_to,
                    "rect": a.rect,
                    "color": a.color,
                })
            })
            .collect();
        let json = match serde_json::to_vec_pretty(&serde_json::json!({ "document": doc.name, "notes": notes })) {
            Ok(json) => json,
            Err(e) => {
                self.notify_error(e);
                return;
            }
        };
        let stem = doc.name.trim_end_matches(".pdf").trim_end_matches(".PDF").to_string();
        let folder = doc.path.as_deref().and_then(|p| std::path::Path::new(p).parent()).map(std::path::Path::to_path_buf);
        let mut request =
            craft::host::PickRequest::save("export.notes").title(tl!("Export notes")).file_name(format!("{stem}.json")).filter("JSON", &["json"]);
        if let Some(folder) = folder {
            request = request.default_directory(folder);
        }
        self.pick_file(request, None, move |app, _ctx, picked| {
            let Some(path) = picked.first_path() else { return };
            match app.host.files().write(&path, &json, craft::host::WriteIntent::SaveAs) {
                Ok(_) => app.notify_fmt("Exported to {path}", &[("path", &path.display().to_string())]),
                Err(e) => app.notify_fmt("Couldn't write {name}: {e}", &[("name", &path.display().to_string()), ("e", &e.to_string())]),
            }
        });
    }

    /// File ▸ Share File: a new Mail message with the document as it is now, unsaved changes included.
    fn share_active(&mut self) {
        let Some((view, id)) = self.active_ids() else { return };
        let Some(doc) = self.session.get(id) else { return };
        let modified = self.views.get(view).is_some_and(|v| v.id == id) && doc.dirty;
        let (name, saved) = (doc.name.clone(), doc.path.clone());
        let path = match (saved, modified) {
            (Some(path), false) => std::path::PathBuf::from(path),
            _ => {
                let bytes = match self.session.save_full_bytes(id) {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        self.notify_error(e);
                        return;
                    }
                };
                match share_copy(&name, &bytes) {
                    Ok(path) => path,
                    Err(e) => {
                        self.notify_fmt("Couldn't share {name}: {e}", &[("name", &name), ("e", &e.to_string())]);
                        return;
                    }
                }
            }
        };
        if let Err(e) = macos::share(&path) {
            self.notify_fmt("Couldn't share {name}: {e}", &[("name", &path.display().to_string()), ("e", &e)]);
        }
    }

    /// View ▸ Read Out Loud: reads the document from the current page to the end, or stops reading.
    fn toggle_read_aloud(&mut self) {
        if self.read_aloud.active() {
            self.read_aloud.stop();
            return;
        }
        let Some((view, id)) = self.active_ids() else { return };
        let Some(doc) = self.session.get(id) else { return };
        if let Err(e) = doc.check_copying() {
            let e = e.to_string();
            self.notify_error(e);
            return;
        }
        let first = self.views.get(view).map_or(0, |v| v.current());
        let pages: Vec<usize> = (first..doc.info.pages.len()).collect();
        let source = doc.export_source();
        let voice = Arc::clone(&self.read_aloud.voice);
        let turn = self.read_aloud.start();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let outcome = pdfcraft_engine::export::Exporter::from_source(source)
                .text_of(&pages)
                .map_err(|e| e.to_string())
                .and_then(|text| if text.trim().is_empty() { Err(String::new()) } else { Ok(text) });
            let mut voice = voice.lock().unwrap_or_else(PoisonError::into_inner);
            // Stopped, or started again, while the text was being read: this turn is over.
            if voice.turn != turn || !voice.preparing {
                return;
            }
            voice.preparing = false;
            match outcome.and_then(|text| speak(&text).map_err(|e| e.to_string())) {
                Ok(child) => voice.child = Some(child),
                Err(e) => voice.failed = Some(e),
            }
            drop(voice);
            wake.wake();
        });
    }

    /// Shows why the voice could not read, once.
    pub(crate) fn poll_read_aloud(&mut self) {
        match self.read_aloud.take_failure() {
            // An empty failure: the pages hold no text (scanned pages want OCR first).
            Some(e) if e.is_empty() => self.notify(tl!("There is no text to read aloud on these pages.").to_string()),
            Some(e) => self.notify_fmt("Couldn't read aloud: {e}", &[("e", &e)]),
            None => {}
        }
    }
}

/// The voice reading the document aloud: getting its text ready, then speaking.
#[derive(Default)]
pub(crate) struct ReadAloud {
    voice: Arc<Mutex<Voice>>,
}

#[derive(Default)]
struct Voice {
    /// Counts the readings started, so a stopped one never speaks.
    turn: u64,
    preparing: bool,
    child: Option<Child>,
    failed: Option<String>,
}

impl ReadAloud {
    fn lock(&self) -> std::sync::MutexGuard<'_, Voice> {
        self.voice.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a reading is getting ready or speaking.
    pub(crate) fn active(&self) -> bool {
        let mut voice = self.lock();
        if voice.preparing {
            return true;
        }
        match voice.child.as_mut().map(Child::try_wait) {
            Some(Ok(None)) => true,
            Some(_) => {
                voice.child = None;
                false
            }
            None => false,
        }
    }

    /// Starts a new reading turn; returns its number.
    fn start(&self) -> u64 {
        let mut voice = self.lock();
        voice.turn += 1;
        voice.preparing = true;
        voice.turn
    }

    /// Stops the voice, or the reading getting ready.
    pub(crate) fn stop(&self) {
        let mut voice = self.lock();
        voice.turn += 1;
        voice.preparing = false;
        if let Some(mut child) = voice.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn take_failure(&self) -> Option<String> {
        self.lock().failed.take()
    }
}

impl Drop for ReadAloud {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Starts the system voice reading `text`, fed through its standard input.
fn speak(text: &str) -> std::io::Result<Child> {
    use std::io::Write;
    let mut command = if cfg!(target_os = "macos") {
        let mut c = Command::new("say");
        c.args(["-f", "-"]);
        c
    } else if cfg!(windows) {
        let mut c = Command::new("powershell");
        c.args([
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak([Console]::In.ReadToEnd())",
        ]);
        c
    } else {
        let mut c = Command::new("spd-say");
        c.args(["--wait", "-e"]);
        c
    };
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    if let Some(mut stdin) = child.stdin.take()
        && let Err(e) = stdin.write_all(text.as_bytes())
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    Ok(child)
}

/// A copy of the document's current bytes in a folder of its own, under its own name, to share.
fn share_copy(name: &str, bytes: &[u8]) -> std::io::Result<std::path::PathBuf> {
    let dir = std::env::temp_dir().join("pdfcraft-share");
    std::fs::create_dir_all(&dir)?;
    let stem = craft::docpath::names::safe_file_stem(name, "pdf");
    let file = if stem.is_empty() { "document".to_owned() } else { stem };
    let path = dir.join(format!("{file}.pdf"));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Window ▸ New Window: another PdfCraft window, in a process of its own.
fn open_new_window() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
    match bundle {
        Some(app) if cfg!(target_os = "macos") => Command::new("open").arg("-n").arg(app).args(["--args", "--new-window"]).spawn()?,
        _ => Command::new(exe).arg("--new-window").spawn()?,
    };
    Ok(())
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSScreen, NSWindow};
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    /// Where Window ▸ Fill, Center, Move & Resize and Move to Main Display put the window.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) enum Place {
        Fill,
        Center,
        Left,
        Right,
        MainDisplay,
    }

    fn window(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
        let app = NSApplication::sharedApplication(mtm);
        app.keyWindow().or_else(|| app.mainWindow())
    }

    /// Moves and sizes the app's window on its screen's visible area, as macOS's own Window items do.
    pub(super) fn arrange(place: Place) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(window) = window(mtm) else { return };
        let screen = match place {
            Place::MainDisplay => NSScreen::screens(mtm).firstObject(),
            _ => window.screen(),
        };
        let Some(screen) = screen else { return };
        let area = screen.visibleFrame();
        let frame = window.frame();
        let size = NSSize::new(frame.size.width.min(area.size.width), frame.size.height.min(area.size.height));
        let centered = NSPoint::new(area.origin.x + (area.size.width - size.width) / 2.0, area.origin.y + (area.size.height - size.height) / 2.0);
        let half = area.size.width / 2.0;
        let target = match place {
            Place::Fill => area,
            Place::Center | Place::MainDisplay => NSRect::new(centered, size),
            Place::Left => NSRect::new(area.origin, NSSize::new(half, area.size.height)),
            Place::Right => NSRect::new(NSPoint::new(area.origin.x + half, area.origin.y), NSSize::new(half, area.size.height)),
        };
        window.setFrame_display_animate(target, true, true);
    }

    /// Edit ▸ Special Characters: the system's character viewer.
    pub(super) fn character_palette() {
        if let Some(mtm) = MainThreadMarker::new() {
            NSApplication::sharedApplication(mtm).orderFrontCharacterPalette(None);
        }
    }

    /// File ▸ Share File: a new Mail message with `path` attached.
    pub(super) fn share(path: &std::path::Path) -> Result<(), String> {
        let status = std::process::Command::new("open").args(["-a", "Mail"]).arg(path).status().map_err(|e| e.to_string())?;
        if status.success() { Ok(()) } else { Err(format!("Mail did not open ({status})")) }
    }
}

#[cfg(not(target_os = "macos"))]
mod macos {
    //! The macOS-only entries are left out of the other platforms' menus.

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) enum Place {
        Fill,
        Center,
        Left,
        Right,
        MainDisplay,
    }

    pub(super) fn arrange(_place: Place) {}

    pub(super) fn character_palette() {}

    pub(super) fn share(_path: &std::path::Path) -> Result<(), String> {
        Err("sharing is only offered on macOS".to_owned())
    }
}

/// The command ids of `nodes` and their submenus, added to `out`.
fn ids(nodes: &[Node], out: &mut Vec<&'static str>) {
    for node in nodes {
        match node {
            Node::Item(it) => {
                if let Some(spec) = pdfcraft_engine::commands::command(it.command.id.as_str()) {
                    out.push(spec.id);
                }
            }
            Node::Submenu { children, .. } => ids(children, out),
            _ => {}
        }
    }
}
