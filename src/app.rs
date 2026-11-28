mod catalog_view;
mod desktop;
mod diagnostics;
mod input;
mod jobs;
mod settings;

use crate::{
    catalog::{AppResult, Catalog, Language, Tool},
    operations::{Operation, Phase, Queue},
    packages::{Inventory, Scan, WinGet},
    search::{self, Target},
    selfupdate::{ReleaseUpdate, State},
};
use catalog_view::Highlight;
use desktop::{copy_to_clipboard, open_download};
use settings::Preferences;
pub use settings::Setting;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
};

pub type Node = Option<usize>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Catalog,
    Diagnostics,
    Settings,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Categories,
    Tools,
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Empty,
    Partial,
    Full,
}

#[derive(Default)]
pub struct UiOptions {
    pub language: Option<Language>,
    pub no_color: bool,
    pub no_mouse: bool,
}

#[derive(Clone, Copy)]
pub enum Action {
    Page(Page),
    Category(Node),
    ToggleBranch(Node),
    Expand(usize),
    Tool(usize),
    ToggleTool(usize),
    Details(usize),
    CloseDetails,
    CopyWinGet,
    OpenPublisher,
    Search,
    CancelSearch,
    SearchJump(Target),
    SelectedOnly,
    Reload,
    FocusSetting(Setting),
    ChangeSetting(Setting),
    HelpScroll(isize),
    Diagnose,
    Review(Operation),
    QueueConfirm,
    QueueClose,
    QueueScroll(isize),
    ReviewSelfUpdate,
    ApplySelfUpdate,
    CloseSelfUpdate,
    Exit,
}

pub struct App {
    pub catalog: Catalog,
    pub directory: PathBuf,
    pub language: Language,
    pub settings_cursor: usize,
    pub help_offset: usize,
    pub page: Page,
    pub focus: Focus,
    pub category: Node,
    pub tool: Option<usize>,
    pub details_open: bool,
    pub detail_scroll: u16,
    pub query: String,
    pub editing: bool,
    pub search_matches: Vec<search::Match>,
    pub search_cursor: usize,
    pub selected_only: bool,
    pub selected: HashSet<usize>,
    pub collapsed: HashSet<usize>,
    pub category_offset: usize,
    pub tool_offset: usize,
    pub notice: Option<String>,
    pub winget: Option<WinGet>,
    pub inventory: Inventory,
    pub diagnostic_offset: usize,
    pub queue: Option<Queue>,
    pub release_update: Option<ReleaseUpdate>,
    pub release_dialog: bool,
    pub quit: bool,
    preferences: Preferences,
    options: UiOptions,
    previous_query: String,
    previous_focus: Focus,
    previous_tool: Option<usize>,
    highlight: Option<Highlight>,
    probe: Option<Scan>,
    en: HashMap<String, String>,
    es: HashMap<String, String>,
}

impl App {
    pub fn new(directory: PathBuf, options: UiOptions) -> AppResult<Self> {
        let load_locale = |locale: &str| -> AppResult<HashMap<String, String>> {
            let path = directory.join("locales").join(format!("{locale}.json"));
            let contents = fs::read_to_string(&path)?;
            Ok(
                serde_json::from_str(contents.trim_start_matches('\u{feff}'))
                    .map_err(|e| format!("{}: {e}", path.display()))?,
            )
        };
        let preferences = Preferences::load(&directory);
        let language = options.language.unwrap_or(preferences.language);
        let catalog = Catalog::load(&directory)?;
        let collapsed = if preferences.collapse_on_startup {
            catalog.collapsed_branches()
        } else {
            HashSet::new()
        };
        let mut app = Self {
            catalog,
            en: load_locale("en")?,
            es: load_locale("es")?,
            language,
            settings_cursor: 0,
            help_offset: 0,
            directory,
            page: Page::Catalog,
            focus: Focus::Categories,
            category: None,
            tool: None,
            details_open: false,
            detail_scroll: 0,
            query: String::new(),
            editing: false,
            search_matches: Vec::new(),
            search_cursor: 0,
            selected_only: false,
            selected: HashSet::new(),
            collapsed,
            category_offset: 0,
            tool_offset: 0,
            notice: None,
            winget: None,
            inventory: Inventory::default(),
            diagnostic_offset: 0,
            queue: None,
            release_update: None,
            release_dialog: false,
            quit: false,
            preferences,
            options,
            previous_query: String::new(),
            previous_focus: Focus::Categories,
            previous_tool: None,
            highlight: None,
            probe: None,
        };
        app.reconcile_tool();
        Ok(app)
    }

    pub fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.t_in(self.language, key)
    }

    pub fn t_in<'a>(&'a self, language: Language, key: &'a str) -> &'a str {
        if language == Language::Es
            && let Some(value) = self.es.get(key)
        {
            return value;
        }
        self.en.get(key).map_or(key, String::as_str)
    }

    pub fn publisher_label(&self, tool: &Tool) -> Option<&str> {
        if tool.publisher_download.is_some() {
            Some(self.t("OfficialDownload"))
        } else {
            tool.publisher_project
                .as_ref()
                .map(|_| self.t("OfficialProject"))
        }
    }

    pub fn apply(&mut self, action: Action) {
        self.notice = None;
        self.highlight = None;
        match action {
            Action::Page(page) => {
                if self.editing {
                    self.finish_search(false);
                }
                self.page = page;
                if page == Page::Diagnostics && self.winget.is_none() {
                    self.start_probe();
                }
            }
            Action::Category(node) => {
                self.finish_search(false);
                self.focus = Focus::Categories;
                if self.category != node {
                    self.category = node;
                    self.tool_offset = 0;
                    self.reconcile_tool();
                }
            }
            Action::ToggleBranch(node) => {
                self.apply(Action::Category(node));
                if self.check(node) == Check::Full {
                    for index in self.catalog.branch(node) {
                        self.selected.remove(index);
                    }
                } else {
                    self.selected.extend(self.catalog.branch(node));
                }
                self.reconcile_tool();
            }
            Action::Expand(index) => {
                self.apply(Action::Category(Some(index)));
                if !self.catalog.categories[index].children.is_empty()
                    && !self.collapsed.remove(&index)
                {
                    self.collapsed.insert(index);
                }
            }
            Action::Tool(index) => {
                self.finish_search(false);
                self.focus = Focus::Tools;
                self.tool = Some(index);
            }
            Action::ToggleTool(index) => {
                self.apply(Action::Tool(index));
                if !self.selected.remove(&index) {
                    self.selected.insert(index);
                }
                self.reconcile_tool();
            }
            Action::Details(index) => {
                self.apply(Action::Tool(index));
                self.detail_scroll = 0;
                self.details_open = true;
            }
            Action::CloseDetails => self.details_open = false,
            Action::CopyWinGet | Action::OpenPublisher => {
                if self.details_open
                    && let Some(tool) = self.tool.map(|index| &self.catalog.tools[index])
                    && let Some(url) = tool.publisher_url()
                {
                    let (result, confirmation) = match action {
                        Action::CopyWinGet => {
                            let Some(command) = tool.winget_install_command() else {
                                return;
                            };
                            (copy_to_clipboard(&command), "WinGetCopied")
                        }
                        Action::OpenPublisher => (open_download(url), "PublisherOpened"),
                        _ => unreachable!(),
                    };
                    self.notice = Some(
                        match result {
                            Ok(()) => self.t(confirmation),
                            Err(_) => self.t("SourceActionFailed"),
                        }
                        .to_owned(),
                    );
                }
            }
            Action::Search => {
                if !self.editing {
                    self.previous_query.clone_from(&self.query);
                    self.previous_focus = self.focus;
                    self.previous_tool = self.tool;
                    self.focus = Focus::Search;
                    self.editing = true;
                    self.refresh_matches();
                }
            }
            Action::CancelSearch => self.finish_search(true),
            Action::SearchJump(target) if self.editing => self.jump_to(target),
            Action::SearchJump(_) => {}
            Action::SelectedOnly => {
                self.finish_search(false);
                self.selected_only = !self.selected_only;
                self.tool_offset = 0;
                self.reconcile_tool();
            }
            Action::Reload => self.reload(),
            Action::FocusSetting(setting) => self.focus_setting(setting),
            Action::ChangeSetting(setting) => self.change_setting(setting),
            Action::HelpScroll(delta) => {
                self.help_offset = self.help_offset.saturating_add_signed(delta);
            }
            Action::Diagnose => self.start_probe(),
            Action::Review(operation) => self.review(operation),
            Action::QueueConfirm => {
                if let Some(queue) = &mut self.queue {
                    queue.start();
                }
            }
            Action::QueueClose => {
                if let Some(queue) = &self.queue
                    && queue.phase == Phase::Running
                {
                    queue.stop();
                } else {
                    self.queue = None;
                }
            }
            Action::QueueScroll(delta) => {
                if let Some(queue) = &mut self.queue {
                    queue.offset = queue
                        .offset
                        .saturating_add_signed(delta)
                        .min(queue.entries.len());
                }
            }
            Action::ReviewSelfUpdate => {
                if let Some(update) = &mut self.release_update
                    && matches!(update.state, State::Available(_))
                {
                    update.confirm = false;
                    self.release_dialog = true;
                }
            }
            Action::ApplySelfUpdate => {
                if let Some(update) = &self.release_update
                    && matches!(update.state, State::Available(_))
                {
                    if update.apply().is_ok() {
                        self.quit = true;
                    } else {
                        self.release_dialog = false;
                        self.notice = Some(self.t("SelfUpdateStartFailed").to_owned());
                    }
                }
            }
            Action::CloseSelfUpdate => self.release_dialog = false,
            Action::Exit => self.quit = true,
        }
    }
}
