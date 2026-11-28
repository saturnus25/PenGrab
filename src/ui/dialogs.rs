use super::{
    AMBER, FIELD, HitMap, ICON_TEAL, INK, MUTED, PANEL, Palette, YELLOW, clean, clip,
    scroll_content, scroll_rail, section, segment, tail,
};
use crate::{
    app::{Action, App},
    operations::{Operation, Phase, Status},
    packages::Package,
    selfupdate::State,
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Clear, List, ListItem, Padding, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

pub(super) fn release_dialog(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
) {
    let Some(update) = &app.release_update else {
        return;
    };
    let State::Available(version) = &update.state else {
        return;
    };
    let width = area.width.saturating_sub(4).min(72);
    let height = area.height.saturating_sub(4).min(10);
    let bounds = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, bounds);
    let inner = section(
        frame,
        palette,
        bounds,
        app.t("SelfUpdateTitle"),
        "",
        PANEL,
        true,
    );
    let [body, footer] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(
        Paragraph::new(app.t("SelfUpdateConfirm").replace("{0}", version))
            .wrap(Wrap { trim: true }),
        body,
    );
    let cancel = format!("[{}]", app.t("JobCancel"));
    let proceed = format!("[{}]", app.t("JobStart"));
    let cancel_box = segment(footer, footer.x, cancel.width() as u16);
    let proceed_box = segment(footer, cancel_box.right() + 1, proceed.width() as u16);
    frame.render_widget(
        Paragraph::new(cancel).style(palette.row(!update.confirm)),
        cancel_box,
    );
    frame.render_widget(
        Paragraph::new(proceed).style(palette.row(update.confirm)),
        proceed_box,
    );
    hit.button(cancel_box, Action::CloseSelfUpdate);
    hit.button(proceed_box, Action::ApplySelfUpdate);
}

pub(super) fn queue_dialog(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
) {
    let queue = app.queue.as_ref().expect("queue is active");
    let width = area.width.saturating_sub(4).min(86);
    let height = area.height.saturating_sub(2).min(24);
    let bounds = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, bounds);
    let title = match (queue.phase, queue.settings.operation) {
        (Phase::Review, Operation::Install) => "JobReviewInstall",
        (Phase::Review, Operation::Upgrade) => "JobReviewUpgrade",
        (Phase::Running, _) => "JobRunning",
        (Phase::Finished, _) => "JobResults",
    };
    let inner = section(frame, palette, bounds, app.t(title), "", PANEL, true);
    let [summary, location, list, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    let mut done = 0;
    let mut finished = 0;
    for entry in &queue.entries {
        if entry.status.complete() {
            done += 1;
        }
        if !matches!(entry.status, Status::Planned | Status::Running) {
            finished += 1;
        }
    }
    let info = if queue.phase == Phase::Review {
        app.t("JobReviewHint").to_owned()
    } else if queue.stopping() && queue.phase == Phase::Running {
        app.t("JobStopping").to_owned()
    } else {
        app.t("JobProgress")
            .replace("{0}", &finished.to_string())
            .replace("{1}", &queue.entries.len().to_string())
            .replace("{2}", &done.to_string())
    };
    frame.render_widget(
        Paragraph::new(clip(&info, summary.width as usize)).style(palette.foreground(MUTED)),
        summary,
    );
    if let Some(input) = &queue.edit_location {
        let label = app.t(if queue.location_invalid {
            "JobLocationInvalid"
        } else {
            "JobLocation"
        });
        let room = (location.width as usize).saturating_sub(label.width() + 2);
        let display = format!("{label} {}_", tail(input, room));
        frame.render_widget(
            Paragraph::new(display).style(palette.search_match()),
            location,
        );
    } else if queue.phase == Phase::Review {
        let value = queue
            .settings
            .location
            .as_ref()
            .map(|path| path.to_string_lossy())
            .unwrap_or_else(|| app.t("JobDefaultPath").into());
        let line = format!("[L] {}  {value}", app.t("JobLocation"));
        frame.render_widget(
            Paragraph::new(clip(&line, location.width as usize)).style(palette.foreground(MUTED)),
            location,
        );
    } else if let Some(error) = queue
        .entries
        .iter()
        .rev()
        .find_map(|entry| entry.detail.as_deref())
    {
        frame.render_widget(
            Paragraph::new(clip(error, location.width as usize)).style(palette.foreground(AMBER)),
            location,
        );
    }
    let count = queue.entries.len();
    let offset = queue.offset.min(count.saturating_sub(list.height as usize));
    let body = scroll_content(list, count);
    hit.jobs = list;
    let items = queue
        .entries
        .iter()
        .skip(offset)
        .take(body.height as usize)
        .map(|entry| {
            let status = if let Some(version) = &entry.version {
                format!("{} {version}", app.t(entry.status.label()))
            } else {
                app.t(entry.status.label()).to_owned()
            };
            let status = clip(&status, (body.width as usize * 2 / 3).max(1));
            let name_room = (body.width as usize).saturating_sub(status.width() + 2);
            let name = clip(&clean(&entry.name), name_room);
            let accent = if entry.status.complete() {
                ICON_TEAL
            } else if entry.status == Status::Running {
                YELLOW
            } else {
                MUTED
            };
            ListItem::new(Line::from(vec![
                Span::raw(format!(
                    "{name}{}",
                    " ".repeat(name_room.saturating_sub(name.width()) + 2)
                )),
                Span::styled(status, palette.foreground(accent)),
            ]))
        })
        .collect::<Vec<_>>();
    frame.render_widget(List::new(items), body);
    scroll_rail(frame, palette, list, offset, count, PANEL);
    if queue.edit_location.is_some() {
        frame.render_widget(Paragraph::new(app.t("JobEditKeys")), footer);
    } else if queue.phase == Phase::Review {
        let cancel = format!("[{}]", app.t("JobCancel"));
        let confirm = format!("[{}]", app.t("JobStart"));
        let cancel_box = segment(footer, footer.x, cancel.width() as u16);
        let confirm_box = segment(footer, cancel_box.right() + 1, confirm.width() as u16);
        frame.render_widget(
            Paragraph::new(cancel).style(palette.row(!queue.confirm)),
            cancel_box,
        );
        frame.render_widget(
            Paragraph::new(confirm).style(palette.row(queue.confirm)),
            confirm_box,
        );
        hit.button(cancel_box, Action::QueueClose);
        hit.button(confirm_box, Action::QueueConfirm);
    } else {
        let label = app.t(if queue.phase == Phase::Running {
            "JobStop"
        } else {
            "Back"
        });
        let label = format!("[Esc {label}]");
        let button = segment(footer, footer.x, label.width() as u16);
        frame.render_widget(Paragraph::new(label).style(palette.row(true)), button);
        hit.button(button, Action::QueueClose);
    }
}

pub(super) fn detail_dialog(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
) {
    let width = area.width.saturating_sub(4).min(70);
    let height = area.height.saturating_sub(4).min(16);
    let bounds = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, bounds);
    let download = app
        .tool
        .map(|index| &app.catalog.tools[index])
        .filter(|tool| tool.publisher_url().is_some());
    let choices = [
        (
            download.is_some_and(|tool| tool.winget_install_command().is_some()),
            "W",
            app.t("CopyWinGet"),
            Action::CopyWinGet,
        ),
        (
            download.is_some(),
            "O",
            download
                .and_then(|tool| app.publisher_label(tool))
                .unwrap_or_default(),
            Action::OpenPublisher,
        ),
    ];
    let count = choices.iter().filter(|(show, ..)| *show).count() as u16;
    let [body, sources, action] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(count + u16::from(app.notice.is_some())),
        Constraint::Length(1),
    ])
    .areas(bounds);
    tool_detail(frame, app, palette, body, true);
    let mut row = sources.y;
    for (_, key, label, choice) in choices.into_iter().filter(|(show, ..)| *show) {
        let label = format!("[{key}] {label}");
        let button = Rect::new(sources.x, row, sources.width.min(label.width() as u16), 1);
        frame.render_widget(
            Paragraph::new(label).style(palette.row_on(false, FIELD)),
            button,
        );
        hit.button(button, choice);
        row += 1;
    }
    if let Some(notice) = &app.notice {
        frame.render_widget(
            Paragraph::new(clip(&clean(notice), sources.width as usize))
                .style(palette.foreground(INK)),
            Rect::new(sources.x, row, sources.width, 1),
        );
    }
    frame.render_widget(
        Paragraph::new(format!("[Esc {}]", app.t("Back"))).style(palette.row(true)),
        action,
    );
    hit.button(action, Action::CloseDetails);
}

pub(super) fn tool_detail(frame: &mut Frame, app: &App, palette: Palette, area: Rect, full: bool) {
    let tool = app.tool.map(|index| (index, &app.catalog.tools[index]));
    let heading = app.t("DetailsTitle");
    let body = if full {
        let block = palette
            .panel(format!(" {heading} "), true, PANEL)
            .padding(Padding::horizontal(1));
        let body = block.inner(area);
        frame.render_widget(block, area);
        body
    } else {
        section(frame, palette, area, heading, "", PANEL, false)
    };
    if let Some((index, tool)) = tool {
        let mut lines = vec![
            Line::styled(
                clean(&tool.name),
                palette.foreground(INK).add_modifier(Modifier::BOLD),
            ),
            Line::from(clean(&app.catalog.category_line(index, app.language)))
                .style(palette.foreground(MUTED)),
        ];
        match app.inventory.package(tool.winget_id.as_deref()) {
            Package::Update(update) => {
                lines.push(Line::styled(
                    format!("{}  {}", app.t("InstalledShort"), clean(&update.installed)),
                    palette.foreground(ICON_TEAL),
                ));
                lines.push(Line::styled(
                    format!("{}  {}", app.t("UpdateShort"), clean(&update.available)),
                    palette.search_match(),
                ));
            }
            Package::Installed(version) => lines.push(Line::styled(
                format!("{}  {}", app.t("InstalledShort"), clean(version)),
                palette.foreground(ICON_TEAL),
            )),
            Package::NotDetected => lines.push(Line::styled(
                app.t("NotDetected"),
                palette.foreground(MUTED),
            )),
            Package::Unknown => {}
        }
        if body.height >= 9 {
            lines.push(Line::default());
        }
        lines.push(Line::from(clean(tool.description.get(app.language))));
        if body.height >= 9 {
            lines.push(Line::default());
        }
        let package = if let Some(id) = &tool.winget_id {
            Line::from(vec![
                Span::styled("WinGet  ", palette.foreground(MUTED)),
                Span::raw(clean(id)),
            ])
        } else if let Some(label) = app.publisher_label(tool) {
            Line::styled(label, palette.foreground(MUTED))
        } else {
            Line::styled(app.t("NoWinGetPackage"), palette.foreground(AMBER))
        };
        lines.push(package);
        if !full
            && tool.winget_id.is_some()
            && let Some(label) = app.publisher_label(tool)
        {
            lines.push(Line::styled(label, palette.foreground(MUTED)));
        }
        if full && tool.winget_id.is_some() && body.height >= 8 {
            lines.push(Line::styled(
                app.t("PackageVerified"),
                palette.foreground(MUTED),
            ));
        }
        if full && let Some(source) = &tool.kali {
            lines.push(Line::default());
            lines.push(Line::styled(app.t("SourceKali"), palette.foreground(MUTED)));
            lines.push(Line::from(clean(source)));
        }
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: true })
                .scroll((if full { app.detail_scroll } else { 0 }, 0)),
            body,
        );
    }
}
