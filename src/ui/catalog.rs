use super::{
    BORDER, FIELD, HitMap, ICON_BLUE, ICON_GOLD, ICON_TEAL, INK, MUTED, PANEL, Palette, RED,
    RESULTS, SIDEBAR, THUMB, YELLOW, check_span, clean, clip, dialogs::tool_detail, package_badge,
    rule, scroll_content, scroll_rail, section, segment, tail, visible_offset,
};
use crate::{
    app::{Action, App, Check, Focus},
    catalog::IconAccent,
    search::{Match, Target},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, List, ListItem, Padding, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

pub(super) fn draw(
    frame: &mut Frame,
    app: &mut App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
) {
    let wide = area.width >= 70;
    let [toolbar, body] = Layout::vertical([
        Constraint::Length((if wide { 2 } else { 3 }) + u16::from(area.height >= 18)),
        Constraint::Min(1),
    ])
    .areas(area);
    catalog_toolbar(frame, app, hit, palette, toolbar, wide);

    let [tree, results] = if wide {
        let tree_width = if body.width >= 111 {
            39
        } else if body.width >= 87 {
            34
        } else {
            29
        };
        let [tree, _, results] = Layout::horizontal([
            Constraint::Length(tree_width),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .areas(body);
        [tree, results]
    } else {
        let rows = (body.height / 2).clamp(2, 7);
        Layout::vertical([Constraint::Length(rows), Constraint::Min(1)]).areas(body)
    };

    let [list, detail] = if wide && results.width >= 68 {
        let [list, _, detail] = Layout::horizontal([
            Constraint::Min(1),
            Constraint::Length(2),
            Constraint::Length((results.width * 4 / 9).clamp(28, 46)),
        ])
        .areas(results);
        [list, detail]
    } else if results.height >= 13 {
        let [list, _, detail] = Layout::vertical([
            Constraint::Min(4),
            Constraint::Length(1),
            Constraint::Length(7),
        ])
        .areas(results);
        [list, detail]
    } else {
        [results, Rect::ZERO]
    };

    category_tree(frame, app, hit, palette, tree);
    tool_list(frame, app, hit, palette, list, detail.is_empty());
    if !detail.is_empty() {
        tool_detail(frame, app, palette, detail, false);
    }
}

fn catalog_toolbar(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    toolbar: Rect,
    wide: bool,
) {
    let find_label = app.t("Search");
    let selection_label = app.t(if toolbar.width < 38 {
        "SelectionCompact"
    } else {
        "SelectionTitle"
    });
    let selected = format!(
        "[{}] {}",
        if app.selected_only { "x" } else { " " },
        selection_label
    );
    let reload = if palette.mono {
        format!("[{}]", app.t("ReloadLabel"))
    } else {
        format!(" {} ", app.t("ReloadLabel"))
    };
    let buttons_width = (selected.width() + reload.width() + 2) as u16;
    let field = if wide {
        Rect::new(
            toolbar.x,
            toolbar.y + 1,
            toolbar.width.saturating_sub(buttons_width + 2),
            1,
        )
    } else {
        Rect::new(toolbar.x, toolbar.y + 1, toolbar.width, 1)
    };
    let label = format!(" {} {find_label}: ", if app.editing { ">" } else { "/" });
    let available = field.width.saturating_sub(label.width() as u16) as usize;
    let display = if app.query.is_empty() && !app.editing {
        clip(app.t("SearchFieldHint"), available)
    } else {
        let mut suffix = tail(
            &app.query,
            available.saturating_sub(usize::from(app.editing)),
        );
        if app.editing {
            suffix.push('_');
        }
        suffix
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                label,
                palette.foreground(if app.editing { RED } else { INK }),
            ),
            Span::styled(
                display,
                if app.editing {
                    palette.search_match()
                } else {
                    palette.foreground(if app.query.is_empty() { MUTED } else { INK })
                },
            ),
        ]))
        .style(palette.row_on(app.editing, FIELD)),
        field,
    );
    hit.search_field = field;
    hit.button(field, Action::Search);

    let (x, y) = if wide {
        (field.right() + 2, field.y)
    } else {
        (toolbar.x, field.y + 1)
    };
    let select_area = Rect::new(
        x,
        y,
        (selected.width() as u16).min(toolbar.right().saturating_sub(x)),
        1,
    );
    frame.render_widget(
        Paragraph::new(selected).style(palette.row_on(app.selected_only, FIELD)),
        select_area,
    );
    hit.button(select_area, Action::SelectedOnly);
    let gap = if toolbar.right().saturating_sub(select_area.right()) as usize >= reload.width() + 2
    {
        2
    } else {
        0
    };
    let reload_x = select_area.right() + gap;
    if reload_x < toolbar.right() {
        let reload_area = Rect::new(
            reload_x,
            y,
            (reload.width() as u16).min(toolbar.right() - reload_x),
            1,
        );
        frame.render_widget(
            Paragraph::new(reload).style(palette.colors(INK, FIELD)),
            reload_area,
        );
        hit.button(reload_area, Action::Reload);
    }
}

pub(super) fn search_overlay(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    field: Rect,
    bottom: u16,
) {
    let count = app.search_matches.len();
    let y = field.bottom();
    let height = (count.clamp(1, 8) as u16 + 2).min(bottom.saturating_sub(y));
    let bounds = Rect::new(field.x, y, field.width.min(78), height);
    if height <= 2 {
        return;
    }
    frame.render_widget(Clear, bounds);
    let title = format!(" {} ", app.t("SearchMatches"));
    let panel = palette
        .panel(title, true, PANEL)
        .padding(Padding::horizontal(1));
    let scroll_area = panel.inner(bounds);
    let body = scroll_content(scroll_area, count);
    frame.render_widget(panel, bounds);
    hit.search_results = bounds;
    if count == 0 {
        let message = if app.query.trim().is_empty() {
            "SearchFieldHint"
        } else {
            "NoSearchMatches"
        };
        frame.render_widget(
            Paragraph::new(app.t(message)).style(palette.foreground(MUTED)),
            body,
        );
        return;
    }

    let offset = visible_offset(0, app.search_cursor, count, body.height as usize);
    let mut rows = Vec::new();
    for (row, item) in app
        .search_matches
        .iter()
        .skip(offset)
        .take(body.height as usize)
        .enumerate()
    {
        let current = offset + row == app.search_cursor;
        rows.push(
            ListItem::new(search_match_line(app, palette, item, current, body.width))
                .style(palette.row(current)),
        );
        hit.button(
            Rect::new(body.x, body.y + row as u16, body.width, 1),
            Action::SearchJump(item.target),
        );
    }
    frame.render_widget(List::new(rows), body);
    scroll_rail(frame, palette, scroll_area, offset, count, PANEL);
}

fn search_match_line(
    app: &App,
    palette: Palette,
    item: &Match,
    current: bool,
    width: u16,
) -> Line<'static> {
    let width = (width as usize).saturating_sub(2);
    let evidence = item.evidence.join(" / ");
    let evidence = clip(&clean(&evidence), width / 3);
    let title_width =
        width.saturating_sub(evidence.width() + 3 * usize::from(!evidence.is_empty()));
    let title = clip(&item.title, title_width);
    let mut spans = vec![Span::styled(
        if current { "> " } else { "  " },
        palette.foreground(RED),
    )];
    let mut offset = 0;
    for grapheme in Span::raw(&title).styled_graphemes(Style::default()) {
        let next = offset + grapheme.symbol.len();
        let matched = item
            .highlights
            .iter()
            .any(|range| offset < range.end && next > range.start);
        spans.push(Span::styled(
            clean(grapheme.symbol),
            if matched {
                palette.search_match()
            } else {
                Style::default()
            },
        ));
        offset = next;
    }
    if !evidence.is_empty() {
        spans.push(Span::styled(" · ", palette.foreground(MUTED)));
        spans.push(Span::styled(evidence.clone(), palette.search_match()));
    }
    if matches!(item.target, Target::Category(_)) {
        let kind = app.t("SearchCategory");
        let used = title.width() + evidence.width() + 3 * usize::from(!evidence.is_empty());
        if width.saturating_sub(used) >= kind.width() + 2 {
            spans.push(Span::styled(format!("  {kind}"), palette.foreground(MUTED)));
        }
    }
    Line::from(spans)
}

fn category_tree(frame: &mut Frame, app: &mut App, hit: &mut HitMap, palette: Palette, area: Rect) {
    enum Row {
        Category(usize),
        Divider,
    }

    let inner = section(
        frame,
        palette,
        area,
        app.t("CategoriesTitle"),
        "",
        SIDEBAR,
        app.focus == Focus::Categories,
    );
    hit.categories = area;
    if inner.height == 0 {
        return;
    }
    let global = Rect::new(inner.x, inner.y, inner.width, 1);
    let separator = u16::from(inner.height >= 5);
    if separator > 0 {
        rule(
            frame,
            palette,
            Rect::new(inner.x, inner.y + 1, inner.width, 1),
            SIDEBAR,
        );
    }
    let start = 1 + separator;
    let scroll_area = Rect::new(inner.x, inner.y + start, inner.width, inner.height - start);
    let mut rows = Vec::new();
    let mut saw_root = false;
    // In short panes, reserve all visible rows for actionable categories.
    let show_dividers = scroll_area.height >= 8;
    for node in app
        .catalog
        .visible_categories(&app.collapsed)
        .into_iter()
        .flatten()
    {
        if app.catalog.categories[node].parent.is_none() {
            if show_dividers && saw_root {
                rows.push(Row::Divider);
            }
            saw_root = true;
        }
        rows.push(Row::Category(node));
    }
    let active_row = rows
        .iter()
        .position(|row| matches!(row, Row::Category(node) if Some(*node) == app.category))
        .unwrap_or(0);
    let inner = scroll_content(scroll_area, rows.len());
    let count_inset = (scroll_area.width - inner.width).max(1);
    all_tools_row(frame, app, hit, palette, global, count_inset);
    app.category_offset = visible_offset(
        app.category_offset,
        active_row,
        rows.len(),
        inner.height as usize,
    );
    if let Some(node) = app.category
        && !app.collapsed.contains(&node)
        && !app.catalog.categories[node].children.is_empty()
        && inner.height >= 2
    {
        let children = app.catalog.categories[node]
            .children
            .len()
            .min(inner.height as usize - 1);
        app.category_offset = visible_offset(
            app.category_offset,
            active_row + children,
            rows.len(),
            inner.height as usize,
        )
        .min(active_row);
    }

    let mut items = Vec::new();
    for (row, entry) in rows
        .iter()
        .skip(app.category_offset)
        .take(inner.height as usize)
        .enumerate()
    {
        let Row::Category(node) = entry else {
            items.push(
                ListItem::new("─".repeat(inner.width as usize))
                    .style(palette.colors(BORDER, SIDEBAR)),
            );
            continue;
        };
        let node = *node;
        let category = &app.catalog.categories[node];
        let name = category.name.get(app.language);
        let depth = category.depth + 1;
        let branches = !category.children.is_empty();
        let selected = app.category == Some(node);
        let focused = selected && app.focus == Focus::Categories;
        let highlight = app.highlighted(Target::Category(node));
        let marker = if highlight {
            "» "
        } else if selected {
            "> "
        } else {
            "  "
        };
        let display_icon = category.icon.filter(|_| !palette.mono);
        let icon_color = match display_icon.and_then(|value| value.accent) {
            Some(IconAccent::Teal) => ICON_TEAL,
            Some(IconAccent::Blue) => ICON_BLUE,
            Some(IconAccent::Gold) => ICON_GOLD,
            None if selected => RED,
            None => MUTED,
        };
        let glyph = match display_icon.map(|value| value.glyph).or(category.symbol) {
            Some(symbol) => format!("{symbol} "),
            None if depth == 1 => "  ".to_owned(),
            None => String::new(),
        };
        let glyph_width = glyph.width();
        let indent = (depth * 2).min(inner.width.saturating_sub(10 + glyph_width as u16) as usize);
        let arrow = if !branches {
            " "
        } else if app.collapsed.contains(&node) {
            "+"
        } else {
            "-"
        };
        let guides = if depth > 1 && indent >= 2 {
            let last = category.parent.is_some_and(|parent| {
                app.catalog.categories[parent].children.last() == Some(&node)
            });
            format!(
                "{}{}─",
                "  ".repeat((indent - 2) / 2),
                if last { "└" } else { "├" }
            )
        } else {
            " ".repeat(indent)
        };
        let state = app.check(Some(node));
        let count = app.catalog.branch(Some(node)).len().to_string();
        let show_count = inner.width >= 29;
        let leading = 8 + guides.width() + glyph_width;
        let trailing = if show_count { count.width() + 2 } else { 0 };
        let label_space = (inner.width as usize).saturating_sub(leading + trailing);
        let title = clip(&clean(name), label_space);
        let mut line = vec![
            Span::styled(
                marker,
                palette.foreground(if highlight || focused { YELLOW } else { THUMB }),
            ),
            Span::styled(format!("{guides}{arrow} "), palette.foreground(MUTED)),
            Span::styled(glyph, palette.foreground(icon_color)),
            check_span(state, palette),
            Span::raw(format!(" {title}")),
        ];
        if show_count {
            line.push(Span::styled(
                format!(
                    "{}{count}",
                    " ".repeat(label_space.saturating_sub(title.width()) + 2)
                ),
                palette.foreground(MUTED),
            ));
        }
        let style = if highlight {
            palette.jump()
        } else {
            palette.cursor(selected, focused, SIDEBAR)
        };
        items.push(ListItem::new(Line::from(line)).style(style));

        let row_area = Rect::new(inner.x, inner.y + row as u16, inner.width, 1);
        let arrow_x = inner.x + 2 + guides.width() as u16;
        if branches {
            hit.button(segment(row_area, arrow_x, 2), Action::Expand(node));
        }
        hit.button(
            segment(row_area, arrow_x + 2 + glyph_width as u16, 3),
            Action::ToggleBranch(Some(node)),
        );
        hit.button(row_area, Action::Category(Some(node)));
    }
    frame.render_widget(List::new(items), inner);
    scroll_rail(
        frame,
        palette,
        scroll_area,
        app.category_offset,
        rows.len(),
        SIDEBAR,
    );
}

fn all_tools_row(
    frame: &mut Frame,
    app: &App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
    count_inset: u16,
) {
    let current = app.category.is_none();
    let focused = current && app.focus == Focus::Categories;
    let count = app.catalog.all.len().to_string();
    let count_end = area.width.saturating_sub(count_inset) as usize;
    let room = count_end.saturating_sub(6 + count.width());
    let full_title = app.t("AllCatalogTools");
    let title = clip(
        if full_title.width() <= room {
            full_title
        } else {
            app.t("SearchAll")
        },
        room,
    );
    let pad = room.saturating_sub(title.width());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(if current { "> " } else { "  " }, palette.foreground(THUMB)),
            check_span(app.check(None), palette),
            Span::styled(
                format!(" {title}"),
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}{count}", " ".repeat(pad)),
                palette.foreground(MUTED),
            ),
        ]))
        .style(palette.cursor(current, focused, FIELD)),
        area,
    );
    hit.button(segment(area, area.x + 2, 3), Action::ToggleBranch(None));
    hit.button(area, Action::Category(None));
}

fn tool_list(
    frame: &mut Frame,
    app: &mut App,
    hit: &mut HitMap,
    palette: Palette,
    area: Rect,
    open_details: bool,
) {
    let visible = app.tools();
    let title = if visible.len() == 1 {
        app.t("ResultCountOne").to_owned()
    } else {
        app.t("ResultCount")
            .replace("{0}", &visible.len().to_string())
    };
    let heading = app.t("ToolListTitle");
    let (heading, aside) = if heading.width() + title.width() + 5 <= area.width as usize {
        (heading, title.as_str())
    } else {
        (title.as_str(), "")
    };
    let scroll_area = section(
        frame,
        palette,
        area,
        heading,
        aside,
        RESULTS,
        app.focus == Focus::Tools,
    );
    let inner = scroll_content(scroll_area, visible.len());
    hit.tools = area;
    if visible.is_empty() {
        let text = if app.selected_only {
            "NoSelected"
        } else {
            "NoTools"
        };
        frame.render_widget(Paragraph::new(app.t(text)).wrap(Wrap { trim: true }), inner);
        return;
    }
    let active = visible
        .iter()
        .position(|index| Some(*index) == app.tool)
        .unwrap_or(0);
    app.tool_offset = visible_offset(
        app.tool_offset,
        active,
        visible.len(),
        inner.height as usize,
    );
    let items: Vec<_> = visible
        .iter()
        .skip(app.tool_offset)
        .take(inner.height as usize)
        .enumerate()
        .map(|(row, index)| {
            let current = Some(*index) == app.tool;
            let highlight = app.highlighted(Target::Tool(*index));
            let marker = if highlight {
                "» "
            } else if current {
                "> "
            } else {
                "  "
            };
            let check = if app.selected.contains(index) {
                Check::Full
            } else {
                Check::Empty
            };
            let tool = &app.catalog.tools[*index];
            let (status, accent) = package_badge(app, tool);
            let status = if inner.width < 35 {
                clip(status, inner.width as usize / 3)
            } else {
                status.to_owned()
            };
            let trailing = if app.package_badges() && inner.width >= 24 {
                status.width() + 2
            } else {
                0
            };
            let width = (inner.width as usize).saturating_sub(6 + trailing);
            let title = clip(&clean(&tool.name), width);
            let mut label = vec![
                Span::styled(
                    marker,
                    palette.foreground(if highlight { YELLOW } else { RED }),
                ),
                check_span(check, palette),
                Span::raw(format!(" {title}")),
            ];
            if trailing > 0 {
                label.push(Span::styled(
                    format!(
                        "{}{status}",
                        " ".repeat(width.saturating_sub(title.width()) + 2)
                    ),
                    palette.foreground(accent),
                ));
            }
            let row_area = Rect::new(inner.x, inner.y + row as u16, inner.width, 1);
            hit.button(
                segment(row_area, inner.x + 2, 3),
                Action::ToggleTool(*index),
            );
            let action = if open_details {
                Action::Details(*index)
            } else {
                Action::Tool(*index)
            };
            hit.button(row_area, action);
            let style = if highlight {
                palette.jump()
            } else {
                palette.cursor(current, current && app.focus == Focus::Tools, RESULTS)
            };
            ListItem::new(Line::from(label)).style(style)
        })
        .collect();
    frame.render_widget(List::new(items), inner);
    scroll_rail(
        frame,
        palette,
        scroll_area,
        app.tool_offset,
        visible.len(),
        RESULTS,
    );
}
