use super::App;
use crate::packages::{CheckResult, Inventory, Scan};
use std::sync::{Arc, mpsc::TryRecvError};

impl App {
    pub fn start_probe(&mut self) {
        if self.probe.is_none() {
            let tracked = Arc::new(
                self.catalog
                    .tools
                    .iter()
                    .filter_map(|tool| tool.winget_id.as_deref().map(str::to_ascii_lowercase))
                    .collect(),
            );
            self.winget = None;
            self.inventory = Inventory {
                tracked: Arc::clone(&tracked),
                ..Inventory::default()
            };
            self.diagnostic_offset = 0;
            self.probe = Some(Scan::start(tracked));
        }
    }

    pub fn poll_probe(&mut self) -> bool {
        let Some(probe) = &self.probe else {
            return false;
        };
        let mut changed = false;
        loop {
            match probe.results.try_recv() {
                Ok(CheckResult::Version(version)) => self.winget = Some(version),
                Ok(CheckResult::Installed(found)) => self.inventory.installed = Some(found),
                Ok(CheckResult::Updates(found)) => self.inventory.updates = Some(found),
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => {
                    self.probe = None;
                    return true;
                }
            }
            changed = true;
        }
    }

    pub fn probing(&self) -> bool {
        self.probe.is_some()
    }

    pub fn scroll_diagnostics(&mut self, delta: isize) {
        self.diagnostic_offset = self
            .diagnostic_offset
            .saturating_add_signed(delta)
            .min(self.catalog.tools.len());
    }
}
