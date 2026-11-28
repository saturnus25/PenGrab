use super::{
    HitMap, ICON_TEAL, INK, MUTED, PANEL, Palette, RESULTS, YELLOW, clean, clip, rule,
    scroll_content, scroll_rail, section,
};
use crate::{
    app::{Action, App},
    packages::{CheckError, Package, WinGet},
    selfupdate::State,
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

pub(super) fn draw(
    frame: &mut Frame,
    app: &mut App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
) {
    let title = app.t(if area.width < 36 {
        "InventoryTitleShort"
    } else {
        "InstalledAndUpdates"
    });
    let inner = section(frame, palette, area, title, "", PANEL, false);
    let [connection, action, summary, divider, list] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(2 + u16::from(app.release_update.is_some())),
        Constraint::Length(u16::from(inner.height >= 11)),
        Constraint::Min(1),
    ])
    .areas(inner);
    let checking = app.probing();
    let version = if checking && app.winget.is_none() {
        app.t("WinGetChecking").to_owned()
    } else {
        winget_status(app)
    };
    let environment = format!(
        "{version}   ·   {} {}",
        app.t("Architecture"),
        std::env::consts::ARCH
    );
    frame.render_widget(
        Paragraph::new(if environment.width() <= connection.width as usize {
            environment
        } else {
            version
        })
        .style(palette.foreground(MUTED)),
        connection,
    );
    if !checking {
        let refresh = format!("[{}]", app.t("Refresh"));
        let button = Rect::new(
            action.x,
            action.y,
            action.width.min(refresh.width() as u16),
            action.height,
        );
        frame.render_widget(Paragraph::new(refresh).style(palette.row(true)), button);
        hit.button(button, Action::Diagnose);
    }

    let mut rows: Vec<_> = app
        .catalog
        .tools
        .iter()
        .filter_map(|tool| {
            let package = app.inventory.package(tool.winget_id.as_deref());
            matches!(package, Package::Installed(_) | Package::Update(_)).then_some((tool, package))
        })
        .collect();
    let updates = rows
        .iter()
        .filter(|(_, package)| matches!(package, Package::Update(_)))
        .count();
    let counts = [
        (
            app.t("InstalledCount"),
            app.inventory
                .installed
                .as_ref()
                .map(|state| state.as_ref().map(|_| rows.len())),
            ICON_TEAL,
        ),
        (
            app.t("UpdatesAvailable"),
            app.inventory
                .updates
                .as_ref()
                .map(|state| state.as_ref().map(|_| updates)),
            YELLOW,
        ),
    ];
    let mut lines = counts
        .into_iter()
        .map(|(label, result, accent)| {
            let value = match result {
                Some(Ok(count)) => count.to_string(),
                Some(Err(CheckError::TimedOut)) => app.t("InventoryTimeout").to_owned(),
                None if checking => app.t("InventoryChecking").to_owned(),
                Some(Err(_)) | None => app.t("InventoryUnavailable").to_owned(),
            };
            let value_style = if result.is_some_and(|state| state.is_ok()) {
                palette.foreground(accent).add_modifier(Modifier::BOLD)
            } else {
                palette.foreground(MUTED)
            };
            Line::from(vec![
                Span::raw(format!("{label}  ")),
                Span::styled(value, value_style),
            ])
        })
        .collect::<Vec<_>>();
    if let Some(update) = &app.release_update {
        let (label, style) = match &update.state {
            State::Checking => (
                app.t("SelfUpdateChecking").to_owned(),
                palette.foreground(MUTED),
            ),
            State::Current => (
                app.t("SelfUpdateCurrent").to_owned(),
                palette.foreground(MUTED),
            ),
            State::Unavailable => (
                app.t("SelfUpdateUnavailable").to_owned(),
                palette.foreground(MUTED),
            ),
            State::Available(version) => {
                let label = format!("[F8 {} {version}]", app.t("SelfUpdateAvailable"));
                let button = Rect::new(
                    summary.x,
                    summary.y + 2,
                    summary.width.min(label.width() as u16),
                    1,
                );
                hit.button(button, Action::ReviewSelfUpdate);
                (label, palette.search_match())
            }
        };
        lines.push(Line::styled(label, style));
    }
    frame.render_widget(Paragraph::new(lines), summary);
    if divider.height > 0 {
        rule(frame, palette, divider, PANEL);
    }
    if rows.is_empty() {
        if matches!(app.inventory.installed, Some(Ok(_))) && !checking {
            frame.render_widget(
                Paragraph::new(app.t("InventoryEmpty"))
                    .style(palette.foreground(MUTED))
                    .wrap(Wrap { trim: true }),
                list,
            );
        }
        return;
    }

    rows.sort_by_key(|(tool, package)| (!matches!(package, Package::Update(_)), &tool.name));
    let items = rows.len();
    app.diagnostic_offset = app
        .diagnostic_offset
        .min(items.saturating_sub(list.height as usize));
    let body = scroll_content(list, items);
    hit.diagnostics = list;
    let rows = rows
        .into_iter()
        .skip(app.diagnostic_offset)
        .take(body.height as usize)
        .enumerate()
        .map(|(position, (tool, package))| {
            let (release, accent) = match package {
                Package::Update(update) => (
                    format!(
                        "{} → {}",
                        clean(&update.installed),
                        clean(&update.available)
                    ),
                    YELLOW,
                ),
                Package::Installed(version) => (clean(version), ICON_TEAL),
                _ => unreachable!(),
            };
            let width = body.width as usize;
            let release = clip(&release, width / 2);
            let title = clip(
                &clean(&tool.name),
                width.saturating_sub(release.width() + 4),
            );
            let padding = width.saturating_sub(release.width() + title.width());
            let surface = if position % 2 == 0 { PANEL } else { RESULTS };
            ListItem::new(Line::from(vec![
                Span::raw(format!("{title}{}", " ".repeat(padding))),
                Span::styled(
                    release,
                    palette.foreground(accent).add_modifier(Modifier::BOLD),
                ),
            ]))
            .style(palette.colors(INK, surface))
        })
        .collect::<Vec<_>>();
    frame.render_widget(List::new(rows), body);
    scroll_rail(frame, palette, list, app.diagnostic_offset, items, PANEL);
}

pub fn winget_status(app: &App) -> String {
    match &app.winget {
        Some(WinGet::Available(version)) => format!("WinGet {version}"),
        Some(WinGet::Missing) => format!("WinGet: {}", app.t("WinGetMissing")),
        Some(WinGet::TimedOut) => format!("WinGet: {}", app.t("WinGetTimeout")),
        _ => format!("WinGet: {}", app.t("WinGetUnavailable")),
    }
}
