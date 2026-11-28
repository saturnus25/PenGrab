use super::{BORDER, FIELD, HitMap, INK, PANEL, Palette, THUMB, clip, scroll_rail, section};
use crate::app::App;
use ratatui::{
    Frame,
    layout::Rect,
    style::Modifier,
    text::{Line, Span},
    widgets::Paragraph,
};
use unicode_width::UnicodeWidthStr;

const HELP_CATALOG: &[(&str, &[(&str, &str)])] = &[
    (
        "HelpBrowse",
        &[
            ("Tab", "HelpPanels"),
            ("↑ / ↓", "HelpMove"),
            ("← / →", "HelpBranches"),
            ("Space", "HelpSelect"),
            ("Enter", "HelpDetails"),
            ("V", "SelectionTitle"),
            ("F5", "ReloadLabel"),
        ],
    ),
    (
        "Search",
        &[
            ("/, Ctrl+F", "HelpOpenSearch"),
            ("↑↓ + Enter", "HelpJump"),
            ("Tab", "HelpFilter"),
            ("Esc", "HelpCancelSearch"),
        ],
    ),
];

const HELP_APP: &[(&str, &[(&str, &str)])] = &[
    (
        "HelpTabs",
        &[
            ("F1, ?", "Help"),
            ("F2", "CatalogTitle"),
            ("F3", "Diagnostics"),
            ("F4", "Settings"),
            ("Esc", "HelpReturn"),
            ("Q", "Exit"),
        ],
    ),
    (
        "HelpOperations",
        &[
            ("F6", "HelpInstall"),
            ("F7", "HelpUpdates"),
            ("F8", "HelpAppUpdate"),
            ("Enter", "HelpRefresh"),
        ],
    ),
];

fn help_lines(
    app: &App,
    palette: Palette,
    width: u16,
    groups: &[(&str, &[(&'static str, &str)])],
) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (title, shortcuts) in groups {
        let label_column = shortcuts
            .iter()
            .map(|(key, _)| key.width())
            .max()
            .unwrap_or(0)
            + 4;
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        lines.push(Line::styled(
            app.t(title).to_owned(),
            palette.foreground(THUMB).add_modifier(Modifier::BOLD),
        ));
        lines.push(Line::styled(
            "─".repeat(width as usize),
            palette.foreground(BORDER),
        ));
        for &(key, label) in *shortcuts {
            let translation = app.t(label).to_owned();
            let keycap = Span::styled(
                format!(" {key} "),
                palette.colors(INK, FIELD).add_modifier(Modifier::BOLD),
            );
            let padding = label_column - key.width() - 2;
            if translation.width() + label_column <= width as usize {
                lines.push(Line::from(vec![
                    keycap,
                    Span::raw(" ".repeat(padding)),
                    Span::raw(translation),
                ]));
            } else {
                lines.push(Line::from(keycap));
                lines.push(Line::from(format!(
                    " {}",
                    clip(&translation, width.saturating_sub(1) as usize)
                )));
            }
        }
    }
    lines
}

pub(super) fn draw(
    frame: &mut Frame,
    app: &mut App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
) {
    let area = Rect::new(area.x, area.y, area.width.min(106), area.height);
    let inner = section(frame, palette, area, app.t("HelpHeading"), "", PANEL, false);
    let scroll_area = Rect::new(
        inner.x,
        inner.y + u16::from(inner.height >= 12),
        inner.width,
        inner.height.saturating_sub(u16::from(inner.height >= 12)),
    );
    hit.help = area;
    let wide = scroll_area.width >= 84;
    let column_width = if wide {
        (scroll_area.width - 9) / 2
    } else {
        scroll_area.width - 3
    };
    let mut left = help_lines(app, palette, column_width, HELP_CATALOG);
    let mut right = help_lines(app, palette, column_width, HELP_APP);
    if !wide {
        left.push(Line::default());
        left.append(&mut right);
    }
    let total = left.len().max(right.len());
    let offset = app
        .help_offset
        .min(total.saturating_sub(scroll_area.height as usize));
    for (column, lines) in [left, right].into_iter().enumerate() {
        let x = scroll_area.x + 1 + column as u16 * (column_width + 4);
        if !lines.is_empty() {
            frame.render_widget(
                Paragraph::new(lines).scroll((offset as u16, 0)),
                Rect::new(x, scroll_area.y, column_width, scroll_area.height),
            );
        }
    }
    app.help_offset = offset;
    scroll_rail(frame, palette, scroll_area, offset, total, PANEL);
}
