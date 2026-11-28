use super::{Action, App, Check, Focus, Node};
use crate::{
    catalog::{Catalog, search_text},
    search::{self, Target},
};
use std::time::Instant;

pub(super) struct Highlight {
    target: Target,
    started: Instant,
    visible: bool,
}

impl App {
    pub fn tools(&self) -> Vec<usize> {
        let query = search_text(&self.query);
        let words: Vec<&str> = query.split_whitespace().collect();
        self.catalog
            .branch(self.category)
            .iter()
            .copied()
            .filter(|index| !self.selected_only || self.selected.contains(index))
            .filter(|index| self.catalog.contains_words(*index, &words, self.language))
            .collect()
    }

    pub fn check(&self, node: Node) -> Check {
        let branch = self.catalog.branch(node);
        let checked = branch
            .iter()
            .filter(|index| self.selected.contains(index))
            .count();
        match checked {
            0 => Check::Empty,
            n if n == branch.len() => Check::Full,
            _ => Check::Partial,
        }
    }

    pub fn step(&mut self, focus: Focus, delta: isize) {
        match focus {
            Focus::Categories => {
                let rows = self.catalog.visible_categories(&self.collapsed);
                let current = rows
                    .iter()
                    .position(|node| *node == self.category)
                    .unwrap_or(0);
                let next = current.saturating_add_signed(delta).min(rows.len() - 1);
                self.apply(Action::Category(rows[next]));
            }
            Focus::Tools => {
                let tools = self.tools();
                let current = self
                    .tool
                    .and_then(|tool| tools.iter().position(|index| *index == tool));
                if let Some(index) = current {
                    let next = index.saturating_add_signed(delta).min(tools.len() - 1);
                    self.apply(Action::Tool(tools[next]));
                } else {
                    self.focus = Focus::Tools;
                }
            }
            Focus::Search => {}
        }
    }

    pub(super) fn collapse_or_parent(&mut self) {
        if let Some(node) = self.category {
            let category = &self.catalog.categories[node];
            if !category.children.is_empty() && !self.collapsed.contains(&node) {
                self.apply(Action::Expand(node));
            } else {
                self.apply(Action::Category(category.parent));
            }
        }
    }

    pub(super) fn open_or_enter(&mut self) {
        if let Some(node) = self.category {
            if self.collapsed.contains(&node) {
                self.apply(Action::Expand(node));
                return;
            }
            if let Some(child) = self.catalog.categories[node].children.first() {
                self.apply(Action::Category(Some(*child)));
                return;
            }
        }
        self.focus = Focus::Tools;
    }

    pub(super) fn finish_search(&mut self, cancel: bool) {
        if self.editing {
            if cancel {
                self.query.clone_from(&self.previous_query);
                self.tool = self.previous_tool;
            }
            self.editing = false;
            self.search_matches.clear();
            self.focus = self.previous_focus;
            self.reconcile_tool();
        }
    }

    pub(super) fn refresh_matches(&mut self) {
        self.search_matches = search::find(&self.catalog, self.language, &self.query);
        self.search_cursor = 0;
    }

    pub fn move_search(&mut self, delta: isize) {
        self.search_cursor = self
            .search_cursor
            .saturating_add_signed(delta)
            .min(self.search_matches.len().saturating_sub(1));
    }

    pub(super) fn jump_to(&mut self, target: Target) {
        let (category, still_visible) = match target {
            Target::Category(index) => (
                index,
                self.catalog
                    .branch(Some(index))
                    .iter()
                    .any(|id| self.selected.contains(id)),
            ),
            Target::Tool(index) => (
                self.catalog.tool_category(index),
                self.selected.contains(&index),
            ),
        };
        self.selected_only &= still_visible;
        self.query.clear();
        self.finish_search(false);
        for index in self.catalog.ancestors(category) {
            self.collapsed.remove(&index);
        }
        self.apply(Action::Category(Some(category)));
        if let Target::Tool(index) = target {
            self.apply(Action::Tool(index));
        }
        self.highlight = Some(Highlight {
            target,
            started: Instant::now(),
            visible: true,
        });
    }

    pub fn highlighted(&self, target: Target) -> bool {
        self.highlight
            .as_ref()
            .is_some_and(|mark| mark.visible && mark.target == target)
    }

    pub fn poll_highlight(&mut self) -> bool {
        let Some(mark) = &mut self.highlight else {
            return false;
        };
        let elapsed = mark.started.elapsed().as_millis();
        if elapsed >= 580 {
            let redraw = mark.visible;
            self.highlight = None;
            return redraw;
        }
        let visible = self.preferences.reduced_motion || !(160..330).contains(&elapsed);
        let redraw = visible != mark.visible;
        mark.visible = visible;
        redraw
    }

    pub(super) fn reconcile_tool(&mut self) {
        let tools = self.tools();
        if self.tool.is_none_or(|index| !tools.contains(&index)) {
            self.tool = tools.first().copied();
        }
    }

    pub(super) fn reload(&mut self) {
        let catalog = match Catalog::load(&self.directory) {
            Ok(catalog) => catalog,
            Err(error) => {
                self.notice = Some(format!("{} {error}", self.t("ReloadFailed")));
                return;
            }
        };
        let id = |node| {
            self.catalog
                .categories
                .get(node)
                .map(|entry: &crate::catalog::Category| entry.id.as_str())
        };
        self.category = self
            .category
            .and_then(id)
            .and_then(|id| catalog.category_index(id));
        self.collapsed = self
            .collapsed
            .iter()
            .copied()
            .filter_map(id)
            .filter_map(|id| catalog.category_index(id))
            .collect();
        let old_tool = self.tool.map(|index| self.catalog.tools[index].id.as_str());
        self.selected = self
            .selected
            .iter()
            .filter_map(|&index| catalog.tool_index(&self.catalog.tools[index].id))
            .collect();
        self.tool = old_tool.and_then(|id| catalog.tool_index(id));
        self.catalog = catalog;
        self.reconcile_tool();
        self.notice = Some(self.t("Reloaded").to_owned());
    }
}
