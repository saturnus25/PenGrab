mod catalog;
mod diagnostics;
mod dialogs;
mod help;
mod session;
mod settings;

pub use diagnostics::winget_status;
pub use session::run;

use crate::{
    app::{Action, App, Check, Focus, Page},
    catalog::Tool,
    operations::Operation,
    packages::Package,
    terminal::clean_text as clean,
};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

const INK: Color = Color::Rgb(243, 238, 235);
const MUTED: Color = Color::Rgb(168, 166, 165);
const BORDER: Color = Color::Rgb(82, 79, 79);
const BACKGROUND: Color = Color::Rgb(17, 17, 17);
const BAR: Color = Color::Rgb(29, 28, 28);
const SIDEBAR: Color = Color::Rgb(25, 25, 25);
const RESULTS: Color = Color::Rgb(21, 21, 21);
const PANEL: Color = Color::Rgb(30, 29, 29);
const FIELD: Color = Color::Rgb(36, 34, 34);
const RED: Color = Color::Rgb(255, 106, 108);
const FOCUS: Color = Color::Rgb(135, 47, 54);
const CURRENT: Color = Color::Rgb(69, 41, 44);
const TRACK: Color = Color::Rgb(111, 73, 78);
const THUMB: Color = Color::Rgb(255, 151, 156);
const AMBER: Color = Color::Rgb(236, 185, 111);
const YELLOW: Color = Color::Rgb(255, 218, 113);
const HIGHLIGHT: Color = Color::Rgb(66, 49, 24);
const PANEL_BORDER: Color = Color::Rgb(145, 61, 67);
const ICON_TEAL: Color = Color::Rgb(105, 225, 205);
const ICON_BLUE: Color = Color::Rgb(150, 184, 255);
const ICON_GOLD: Color = Color::Rgb(252, 214, 145);

#[derive(Clone, Copy)]
struct Palette {
    mono: bool,
}

impl Palette {
    fn colors(self, foreground: Color, background: Color) -> Style {
        if self.mono {
            Style::default()
        } else {
            Style::default().fg(foreground).bg(background)
        }
    }

    fn panel(self, name: impl Into<Line<'static>>, focus: bool, surface: Color) -> Block<'static> {
        Block::default()
            .title(name)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(self.colors(if focus { RED } else { PANEL_BORDER }, surface))
            .style(self.colors(INK, surface))
    }

    fn row(self, focused: bool) -> Style {
        self.row_on(focused, PANEL)
    }

    fn row_on(self, focused: bool, surface: Color) -> Style {
        if focused {
            let mut style = self.colors(INK, FOCUS).add_modifier(Modifier::BOLD);
            if self.mono {
                style = style.add_modifier(Modifier::REVERSED);
            }
            style
        } else {
            self.colors(INK, surface)
        }
    }

    fn foreground(self, foreground: Color) -> Style {
        if self.mono {
            Style::default()
        } else {
            Style::default().fg(foreground)
        }
    }

    fn cursor(self, current: bool, focused: bool, surface: Color) -> Style {
        if current && !focused {
            let style = self.colors(INK, CURRENT).add_modifier(Modifier::BOLD);
            return if self.mono {
                style.add_modifier(Modifier::UNDERLINED)
            } else {
                style
            };
        }
        self.row_on(focused, surface)
    }

    fn search_match(self) -> Style {
        let style = self.foreground(YELLOW).add_modifier(Modifier::BOLD);
        if self.mono {
            style.add_modifier(Modifier::UNDERLINED)
        } else {
            style
        }
    }

    fn jump(self) -> Style {
        self.colors(INK, HIGHLIGHT)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    }
}

#[derive(Default)]
pub struct HitMap {
    buttons: Vec<(Rect, Action)>,
    categories: Rect,
    tools: Rect,
    search_field: Rect,
    search_results: Rect,
    diagnostics: Rect,
    help: Rect,
    settings: Rect,
    jobs: Rect,
}

impl HitMap {
    fn button(&mut self, area: Rect, action: Action) {
        if !area.is_empty() {
            self.buttons.push((area, action));
        }
    }

    pub fn event(&self, app: &mut App, event: MouseEvent) -> bool {
        let position = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some((_, action)) = self
                    .buttons
                    .iter()
                    .find(|(area, _)| area.contains(position))
                {
                    app.apply(*action);
                    return true;
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let delta = if event.kind == MouseEventKind::ScrollUp {
                    -1
                } else {
                    1
                };
                if self.jobs.contains(position) {
                    app.apply(Action::QueueScroll(delta));
                    return true;
                }
                if self.diagnostics.contains(position) {
                    app.scroll_diagnostics(delta);
                    return true;
                }
                if self.settings.contains(position) {
                    app.move_setting(delta);
                    return true;
                }
                if self.help.contains(position) {
                    app.apply(Action::HelpScroll(delta));
                    return true;
                }
                if self.search_results.contains(position) {
                    app.move_search(delta);
                    return true;
                }
                if self.categories.contains(position) {
                    app.step(Focus::Categories, delta);
                    return true;
                }
                if self.tools.contains(position) {
                    app.step(Focus::Tools, delta);
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}

pub fn draw(frame: &mut Frame, app: &mut App) -> HitMap {
    let mut hit = HitMap::default();
    let full = frame.area();
    let palette = Palette {
        mono: app.monochrome(),
    };
    frame.render_widget(
        Block::default().style(palette.colors(INK, BACKGROUND)),
        full,
    );
    let minimum_height = if full.width >= 74 { 12 } else { 16 };
    if full.width < 32 || full.height < minimum_height {
        frame.render_widget(
            Paragraph::new(app.t("Resize")).wrap(Wrap { trim: true }),
            full,
        );
        return hit;
    }

    let [top, content, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(1),
        Constraint::Length(if full.height >= 20 { 3 } else { 2 }),
    ])
    .areas(full);
    let margin = if full.width >= 50 { 2 } else { 1 };
    chrome(frame, app, &mut hit, palette, top, margin);
    let content = inset(content, margin);

    match app.page {
        Page::Catalog => catalog::draw(frame, app, &mut hit, palette, content),
        Page::Diagnostics => diagnostics::draw(frame, app, &mut hit, palette, content),
        Page::Settings => settings::draw(frame, app, &mut hit, palette, content),
        Page::Help => help::draw(frame, app, &mut hit, palette, content),
    }
    footer_bar(frame, app, &mut hit, palette, footer, margin);
    if app.release_dialog {
        hit = HitMap::default();
        frame
            .buffer_mut()
            .set_style(full, Style::default().add_modifier(Modifier::DIM));
        dialogs::release_dialog(frame, app, &mut hit, palette, full);
    } else if app.queue.is_some() {
        hit = HitMap::default();
        frame
            .buffer_mut()
            .set_style(full, Style::default().add_modifier(Modifier::DIM));
        dialogs::queue_dialog(frame, app, &mut hit, palette, full);
    } else if app.details_open {
        hit = HitMap::default();
        frame
            .buffer_mut()
            .set_style(full, Style::default().add_modifier(Modifier::DIM));
        dialogs::detail_dialog(frame, app, &mut hit, palette, full);
    } else if app.editing {
        let search_field = hit.search_field;
        hit = HitMap::default();
        hit.button(search_field, Action::Search);
        catalog::search_overlay(frame, app, &mut hit, palette, search_field, footer.y);
        hit.button(full, Action::CancelSearch);
    }
    hit
}

fn chrome(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
    margin: u16,
) {
    frame.render_widget(Block::default().style(palette.colors(INK, BAR)), area);
    let body = inset(area, margin);
    let wide = body.width >= 83;
    let y = body.y + u16::from(wide);
    let version = concat!("v", env!("CARGO_PKG_VERSION"));
    let version_width = version.width() as u16;
    let brand = Line::from(vec![
        Span::styled("▌", palette.foreground(RED)),
        Span::styled(
            " PenGrab ",
            palette.foreground(INK).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            if palette.mono { "/" } else { "✎" },
            palette.foreground(THUMB),
        ),
    ]);
    frame.render_widget(Paragraph::new(brand), Rect::new(body.x, y, 13, 1));
    frame.render_widget(
        Paragraph::new(version).style(palette.foreground(MUTED)),
        Rect::new(body.right() - version_width, y, version_width, 1),
    );
    let nav = if wide {
        Rect::new(body.x + 23, y, body.width - 25 - version_width, 1)
    } else {
        Rect::new(body.x, y + 1, body.width, 1)
    };
    rule(
        frame,
        palette,
        Rect::new(body.x, area.bottom() - 1, body.width, 1),
        BAR,
    );
    navigation(frame, app, hit, palette, nav);
}

fn navigation(frame: &mut Frame, app: &App, hit: &mut HitMap, palette: Palette, area: Rect) {
    let pages = [
        (Page::Catalog, "CatalogTitle", "CatalogShort"),
        (Page::Diagnostics, "Diagnostics", "DiagnosticsShort"),
        (Page::Settings, "Settings", "SettingsShort"),
        (Page::Help, "Help", "Help"),
    ];
    let total: usize = pages
        .iter()
        .map(|(_, name, _)| app.t(name).width() + 4)
        .sum();
    let short = total > area.width as usize;
    let mut column = area.x;

    for (page, name, compact) in pages {
        let name = app.t(if short { compact } else { name });
        let selected = page == app.page;
        let padding = if short { " " } else { "  " };
        let marker = if palette.mono { ">" } else { "▸" };
        let prefix = if selected {
            format!("{marker}{}", if short { "" } else { " " })
        } else {
            padding.to_owned()
        };
        let width = ((prefix.width() + name.width() + padding.width()) as u16)
            .min(area.right().saturating_sub(column));
        let region = Rect::new(column, area.y, width, 1);
        let style = if selected {
            palette.row_on(true, BAR)
        } else {
            palette.colors(MUTED, BAR)
        };
        let label = Line::from(vec![
            Span::styled(
                prefix,
                if selected {
                    palette.foreground(RED)
                } else {
                    Style::default()
                },
            ),
            Span::raw(format!("{name}{padding}")),
        ]);
        frame.render_widget(Paragraph::new(label).style(style), region);
        if selected {
            frame.render_widget(
                Paragraph::new("━".repeat(width as usize)).style(palette.colors(RED, BAR)),
                Rect::new(region.x, region.bottom(), width, 1),
            );
        }
        hit.button(region, Action::Page(page));
        column += width;
    }
}

fn tail(text: &str, width: usize) -> String {
    let span = Span::raw(text);
    let graphemes: Vec<_> = span.styled_graphemes(Style::default()).collect();
    let mut used = 0;
    let mut bytes = 0;
    for grapheme in graphemes.into_iter().rev() {
        used += grapheme.symbol.width();
        if used > width {
            break;
        }
        bytes += grapheme.symbol.len();
    }
    text[text.len() - bytes..].to_owned()
}

fn clip(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut used = 0;
    let mut result = String::new();
    let span = Span::raw(text);
    for grapheme in span.styled_graphemes(Style::default()) {
        let next = used + grapheme.symbol.width();
        if next >= width {
            break;
        }
        result.push_str(grapheme.symbol);
        used = next;
    }
    result.push('…');
    result
}

#[cfg(test)]
#[test]
fn width_limits_keep_combined_characters_and_emoji_intact() {
    let emoji = "👩‍💻";
    let label = format!("a\u{301}{emoji}xyz");
    assert_eq!(clip(&label, 4), format!("a\u{301}{emoji}…"));
    assert_eq!(clip(&label, 3), "a\u{301}…");
    assert_eq!(tail(&label, 4), "xyz");
    assert_eq!(tail(&label, 5), format!("{emoji}xyz"));
}
fn inset(area: Rect, margin: u16) -> Rect {
    Rect::new(
        area.x + margin,
        area.y,
        area.width.saturating_sub(margin * 2),
        area.height,
    )
}

fn rule(frame: &mut Frame, palette: Palette, area: Rect, surface: Color) {
    let bar = "─".repeat(area.width as usize);
    frame.render_widget(
        Paragraph::new(bar).style(palette.colors(BORDER, surface)),
        area,
    );
}

fn section(
    frame: &mut Frame,
    palette: Palette,
    area: Rect,
    title: &str,
    aside: &str,
    surface: Color,
    focused: bool,
) -> Rect {
    let width = area.width.saturating_sub(2) as usize;
    let focused_title = if focused {
        format!("{} {title}", if palette.mono { ">" } else { "▸" })
    } else {
        title.to_owned()
    };
    let heading = clip(&focused_title, width.saturating_sub(2));
    let label = Line::styled(
        format!(" {heading} "),
        palette
            .foreground(if focused { THUMB } else { INK })
            .add_modifier(Modifier::BOLD),
    );
    let mut block = palette.panel(label, focused, surface);
    if !aside.is_empty() && heading.width() + aside.width() + 5 <= width {
        block = block.title_top(
            Line::styled(format!(" {aside} "), palette.foreground(MUTED)).right_aligned(),
        );
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

fn package_badge<'a>(app: &'a App, tool: &Tool) -> (&'a str, Color) {
    match app.inventory.package(tool.winget_id.as_deref()) {
        Package::Update(_) => (app.t("UpdateBadge"), YELLOW),
        Package::Installed(_) => (app.t("InstalledShort"), ICON_TEAL),
        Package::NotDetected => (app.t("NotDetected"), MUTED),
        Package::Unknown if tool.winget_id.is_some() => (app.t("PackageIdShort"), MUTED),
        Package::Unknown if tool.publisher_download.is_some() => (app.t("DownloadShort"), MUTED),
        Package::Unknown if tool.publisher_project.is_some() => (app.t("ProjectShort"), MUTED),
        Package::Unknown => (app.t("PackagePendingShort"), AMBER),
    }
}

fn footer_bar(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
    margin: u16,
) {
    frame.render_widget(Block::default().style(palette.colors(INK, BAR)), area);
    let area = inset(area, margin);
    let y = area.y + u16::from(area.height == 3);
    if area.height == 3 {
        rule(
            frame,
            palette,
            Rect::new(area.x, area.y, area.width, 1),
            BAR,
        );
    }
    let label = app
        .t("SelectedCount")
        .replace("{0}", &app.selected.len().to_string());
    let exit = if app.details_open {
        String::new()
    } else {
        format!("[{}]", app.t("Exit"))
    };
    let exit_x = area.right().saturating_sub(exit.width() as u16);
    let exit_area = Rect::new(exit_x, y, exit.width() as u16, 1);
    let mut actions_x = exit_x;
    if !app.editing && !app.details_open {
        for (show, short, label, operation) in [
            (
                matches!(app.page, Page::Catalog | Page::Diagnostics),
                "F7",
                "JobUpdatesButton",
                Operation::Upgrade,
            ),
            (
                app.page == Page::Catalog,
                "F6",
                "JobInstallButton",
                Operation::Install,
            ),
        ] {
            if show {
                let caption = if area.width >= 72 {
                    format!("[{short} {}]", app.t(label))
                } else {
                    format!("[{short}]")
                };
                let width = caption.width() as u16;
                actions_x = actions_x.saturating_sub(width + 1);
                let button = Rect::new(actions_x, y, width, 1);
                frame.render_widget(
                    Paragraph::new(caption).style(palette.row_on(false, FIELD)),
                    button,
                );
                hit.button(button, Action::Review(operation));
            }
        }
    }
    let label_area = Rect::new(area.x, y, actions_x.saturating_sub(area.x + 1), 1);
    let mut status = Vec::new();
    let show_selection = matches!(app.page, Page::Catalog | Page::Diagnostics);
    if show_selection {
        status.push(Span::styled(
            &label,
            palette
                .foreground(if app.selected.is_empty() { MUTED } else { RED })
                .add_modifier(Modifier::BOLD),
        ));
    }
    if let Some(notice) = &app.notice {
        let mut room = label_area.width as usize;
        if show_selection {
            status.push(Span::styled("  │  ", palette.foreground(BORDER)));
            room = room.saturating_sub(label.width() + 5);
        }
        status.push(Span::styled(
            clip(&clean(notice), room),
            palette.foreground(INK),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(status)), label_area);
    frame.render_widget(
        Paragraph::new(exit).style(palette.row_on(false, FIELD)),
        exit_area,
    );
    hit.button(exit_area, Action::Exit);
    let hints = if app.details_open {
        app.t("DetailKeys")
    } else if app.editing && area.width < 44 {
        app.t("SearchKeysCompact")
    } else if app.editing {
        app.t("SearchKeys")
    } else if app.page == Page::Catalog && area.width >= 79 {
        app.t("CatalogKeys")
    } else if app.page == Page::Catalog && area.width < 40 {
        app.t("CatalogKeysTiny")
    } else if app.page == Page::Catalog {
        app.t("CatalogKeysShort")
    } else if app.page == Page::Settings {
        app.t("SettingsKeys")
    } else if app.page == Page::Help {
        app.t("HelpKeys")
    } else if app.page == Page::Diagnostics {
        app.t(if area.width < 40 {
            "DiagnosticsKeysCompact"
        } else {
            "DiagnosticsKeys"
        })
    } else {
        app.t("NavigationKeys")
    };
    let mut shortcuts = Vec::new();
    for (index, hint) in hints.split('|').enumerate() {
        let hint = hint.trim();
        if index > 0 {
            shortcuts.push(Span::styled("   ", palette.foreground(BORDER)));
        }
        let (key, label) = hint.split_once(' ').unwrap_or((hint, ""));
        shortcuts.push(Span::styled(
            key,
            palette.foreground(INK).add_modifier(Modifier::BOLD),
        ));
        if !label.is_empty() {
            shortcuts.push(Span::styled(format!(" {label}"), palette.foreground(MUTED)));
        }
    }
    frame.render_widget(
        Paragraph::new(Line::from(shortcuts)),
        Rect::new(area.x, y + 1, area.width, 1),
    );
}

fn scroll_rail(
    frame: &mut Frame,
    palette: Palette,
    body: Rect,
    offset: usize,
    items: usize,
    surface: Color,
) {
    let height = body.height as usize;
    if !has_scroll_rail(body, items) {
        return;
    }
    let minimum = if height >= 6 { 2 } else { 1 };
    let thumb = (height * height / items)
        .max(minimum)
        .min(height.saturating_sub(1).max(1));
    let top = offset * (height - thumb) / (items - height);
    let spans = (0..height)
        .map(|row| {
            if (top..top + thumb).contains(&row) {
                Line::styled("█", palette.colors(THUMB, surface))
            } else {
                Line::styled("░", palette.colors(TRACK, surface))
            }
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(spans),
        Rect::new(body.right() - 1, body.y, 1, body.height),
    );
}

fn has_scroll_rail(area: Rect, items: usize) -> bool {
    area.height > 0 && area.width > 2 && items > area.height as usize
}

fn scroll_content(mut area: Rect, items: usize) -> Rect {
    if has_scroll_rail(area, items) {
        area.width -= 2;
    }
    area
}

fn visible_offset(offset: usize, active: usize, items: usize, height: usize) -> usize {
    let offset = offset.min(items.saturating_sub(height)).min(active);
    offset.max(active.saturating_add(1).saturating_sub(height))
}

fn segment(row: Rect, x: u16, width: u16) -> Rect {
    Rect::new(x, row.y, width.min(row.right().saturating_sub(x)), 1)
}

fn checkbox(check: Check) -> &'static str {
    match check {
        Check::Empty => "[ ]",
        Check::Partial => "[-]",
        Check::Full => "[x]",
    }
}

fn check_span(check: Check, palette: Palette) -> Span<'static> {
    Span::styled(
        checkbox(check),
        palette.foreground(if check == Check::Empty { MUTED } else { RED }),
    )
}
