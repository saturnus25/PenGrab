use super::{Action, App, Focus, Page};
use crate::operations::Operation;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

impl App {
    pub fn key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if self.release_dialog
            && let Some(update) = &mut self.release_update
        {
            match key.code {
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    update.confirm = !update.confirm
                }
                KeyCode::Enter if update.confirm => self.apply(Action::ApplySelfUpdate),
                KeyCode::Esc | KeyCode::Enter => self.apply(Action::CloseSelfUpdate),
                _ => {}
            }
            return;
        }
        if self.queue.is_some() {
            self.queue_key(key, ctrl);
            return;
        }
        if ctrl && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if self.details_open {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.apply(Action::CloseDetails),
                KeyCode::Up => self.detail_scroll = self.detail_scroll.saturating_sub(1),
                KeyCode::Down => self.detail_scroll = self.detail_scroll.saturating_add(1),
                KeyCode::Char('w' | 'W') if !ctrl && key.kind == KeyEventKind::Press => {
                    self.apply(Action::CopyWinGet);
                }
                KeyCode::Char('o' | 'O') if !ctrl && key.kind == KeyEventKind::Press => {
                    self.apply(Action::OpenPublisher);
                }
                _ => {}
            }
            return;
        }
        if self.editing {
            match key.code {
                KeyCode::Esc => {
                    self.apply(Action::CancelSearch);
                    return;
                }
                KeyCode::Enter => {
                    if let Some(hit) = self.search_matches.get(self.search_cursor) {
                        self.apply(Action::SearchJump(hit.target));
                    }
                    return;
                }
                KeyCode::Tab => {
                    self.finish_search(false);
                    self.focus = Focus::Tools;
                    return;
                }
                KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                    let delta = match key.code {
                        KeyCode::Up => -1,
                        KeyCode::Down => 1,
                        KeyCode::PageUp => -7,
                        _ => 7,
                    };
                    self.move_search(delta);
                    return;
                }
                KeyCode::Backspace => {
                    self.query.pop();
                }
                KeyCode::Char('u') if ctrl => self.query.clear(),
                KeyCode::Char(letter)
                    if !ctrl && !letter.is_control() && self.query.len() < 320 =>
                {
                    self.query.push(letter);
                }
                _ => return,
            }
            self.refresh_matches();
            self.reconcile_tool();
            return;
        }
        match key.code {
            KeyCode::Esc if self.page != Page::Catalog => self.apply(Action::Page(Page::Catalog)),
            KeyCode::Esc | KeyCode::Char('q') => self.quit = true,
            KeyCode::F(1) | KeyCode::Char('?') => self.apply(Action::Page(Page::Help)),
            KeyCode::F(2) => self.apply(Action::Page(Page::Catalog)),
            KeyCode::F(3) => self.apply(Action::Page(Page::Diagnostics)),
            KeyCode::F(4) => self.apply(Action::Page(Page::Settings)),
            KeyCode::F(8) if self.page == Page::Diagnostics => self.apply(Action::ReviewSelfUpdate),
            KeyCode::F(6) if self.page == Page::Catalog => {
                self.apply(Action::Review(Operation::Install))
            }
            KeyCode::F(7) if matches!(self.page, Page::Catalog | Page::Diagnostics) => {
                self.apply(Action::Review(Operation::Upgrade));
            }
            KeyCode::Enter if self.page == Page::Diagnostics => self.apply(Action::Diagnose),
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown
                if self.page == Page::Diagnostics =>
            {
                let delta = match key.code {
                    KeyCode::Up => -1,
                    KeyCode::Down => 1,
                    KeyCode::PageUp => -8,
                    _ => 8,
                };
                self.scroll_diagnostics(delta);
            }
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown
                if self.page == Page::Help =>
            {
                let delta = match key.code {
                    KeyCode::Up => -1,
                    KeyCode::Down => 1,
                    KeyCode::PageUp => -8,
                    _ => 8,
                };
                self.apply(Action::HelpScroll(delta));
            }
            KeyCode::Home if self.page == Page::Help => self.help_offset = 0,
            KeyCode::End if self.page == Page::Help => self.help_offset = usize::MAX,
            KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Left | KeyCode::Right
                if self.page == Page::Settings =>
            {
                self.apply(Action::ChangeSetting(self.focused_setting()));
            }
            KeyCode::Up | KeyCode::Down | KeyCode::Tab | KeyCode::BackTab
                if self.page == Page::Settings =>
            {
                let delta = if matches!(key.code, KeyCode::Up | KeyCode::BackTab) {
                    -1
                } else {
                    1
                };
                self.move_setting(delta);
            }
            _ if self.page != Page::Catalog => {}
            KeyCode::Char('/') => self.apply(Action::Search),
            KeyCode::Char('f') if ctrl => self.apply(Action::Search),
            KeyCode::Char('v') => self.apply(Action::SelectedOnly),
            KeyCode::F(5) => self.apply(Action::Reload),
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = if self.focus == Focus::Categories {
                    Focus::Tools
                } else {
                    Focus::Categories
                };
            }
            KeyCode::Up => self.step(self.focus, -1),
            KeyCode::Down => self.step(self.focus, 1),
            KeyCode::PageUp => self.step(self.focus, -10),
            KeyCode::PageDown => self.step(self.focus, 10),
            KeyCode::Home => self.step(self.focus, isize::MIN),
            KeyCode::End => self.step(self.focus, isize::MAX),
            KeyCode::Enter if self.focus == Focus::Categories => {
                if let Some(node) = self.category
                    && !self.catalog.categories[node].children.is_empty()
                {
                    self.apply(Action::Expand(node));
                } else {
                    self.focus = Focus::Tools;
                }
            }
            KeyCode::Left if self.focus == Focus::Categories => self.collapse_or_parent(),
            KeyCode::Left => self.focus = Focus::Categories,
            KeyCode::Right if self.focus == Focus::Categories => self.open_or_enter(),
            KeyCode::Char(' ') if self.focus == Focus::Categories => {
                self.apply(Action::ToggleBranch(self.category))
            }
            KeyCode::Enter => {
                if let Some(tool) = self.tool {
                    self.apply(Action::Details(tool));
                }
            }
            KeyCode::Char(' ') => {
                if let Some(tool) = self.tool {
                    self.apply(Action::ToggleTool(tool));
                }
            }
            _ => {}
        }
    }
}
