use super::{Action, App, settings::save_config};
use crate::operations::{self, Operation, Phase, Queue};
use crossterm::event::{KeyCode, KeyEvent};
use std::path::PathBuf;

impl App {
    pub(super) fn review(&mut self, operation: Operation) {
        let mut indices = self.selected.clone();
        if operation == Operation::Upgrade {
            if indices.is_empty() {
                indices.extend(self.catalog.all.iter().copied());
            }
            indices.retain(|&index| {
                matches!(
                    self.inventory
                        .package(self.catalog.tools[index].winget_id.as_deref()),
                    crate::packages::Package::Update(_)
                )
            });
        }
        if indices.is_empty() {
            let message = if operation == Operation::Install {
                "ChoosePackages"
            } else {
                "NoMatchingUpdates"
            };
            self.notice = Some(self.t(message).to_owned());
            return;
        }
        self.queue = Some(Queue::new(
            operations::Settings {
                operation,
                unattended: false,
                location: None,
            },
            operations::entries(&self.catalog, &indices),
        ));
    }

    pub(super) fn queue_key(&mut self, key: KeyEvent, ctrl: bool) {
        let queue = self.queue.as_mut().expect("queue is active");
        if let Some(location) = &mut queue.edit_location {
            match key.code {
                KeyCode::Esc => queue.edit_location = None,
                KeyCode::Enter => {
                    let path = location.trim();
                    if path.is_empty() {
                        queue.settings.location = None;
                    } else if let Ok(path) = operations::Settings::location(PathBuf::from(path)) {
                        queue.settings.location = Some(path);
                    } else {
                        queue.location_invalid = true;
                        return;
                    }
                    queue.edit_location = None;
                    queue.location_invalid = false;
                }
                KeyCode::Backspace => {
                    location.pop();
                }
                KeyCode::Char(character)
                    if !ctrl && !character.is_control() && location.len() < 1024 =>
                {
                    location.push(character)
                }
                _ => {}
            }
            return;
        }
        if key.code == KeyCode::Esc || (ctrl && key.code == KeyCode::Char('c')) {
            self.apply(Action::QueueClose);
            return;
        }
        match key.code {
            KeyCode::Up => self.apply(Action::QueueScroll(-1)),
            KeyCode::Down => self.apply(Action::QueueScroll(1)),
            KeyCode::PageUp => self.apply(Action::QueueScroll(-8)),
            KeyCode::PageDown => self.apply(Action::QueueScroll(8)),
            KeyCode::Char('l') if !ctrl && queue.phase == Phase::Review => {
                queue.edit_location = Some(
                    queue
                        .settings
                        .location
                        .as_ref()
                        .map_or_else(String::new, |path| path.to_string_lossy().into_owned()),
                );
                queue.location_invalid = false;
            }
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right
                if queue.phase == Phase::Review =>
            {
                queue.confirm = !queue.confirm;
            }
            KeyCode::Enter if matches!(queue.phase, Phase::Review | Phase::Finished) => {
                if queue.phase == Phase::Review && queue.confirm {
                    self.apply(Action::QueueConfirm);
                } else {
                    self.apply(Action::QueueClose);
                }
            }
            _ => {}
        }
    }

    pub fn poll_queue(&mut self) -> bool {
        let Some(queue) = self.queue.as_mut() else {
            return false;
        };
        let running = queue.phase == Phase::Running;
        let changed = queue.poll();
        if running && queue.phase == Phase::Finished {
            let report = serde_json::json!({
                "schemaVersion":1,"operation":queue.settings.operation,
                "location":queue.settings.location,"items":queue.entries
            });
            let _ = save_config(&self.directory, "last-operation.json", &report);
            self.probe = None;
            self.start_probe();
        }
        changed
    }
}
