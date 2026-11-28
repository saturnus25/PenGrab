use super::{HitMap, draw};
use crate::{app::App, selfupdate, terminal};
use crossterm::event::{self, Event, KeyEventKind};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{io, time::Duration};

pub fn run(app: &mut App) -> io::Result<()> {
    let mut mouse = app.mouse_enabled();
    let mut dark = !app.monochrome();
    let mut console = terminal::Session::enter(mouse, dark)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    terminal.hide_cursor()?;
    app.start_probe();
    app.release_update = selfupdate::ReleaseUpdate::start();
    let mut hit = HitMap::default();
    let mut dirty = true;
    let mut size = terminal.size()?;
    while !app.quit {
        dirty |= app.poll_probe();
        dirty |= app.poll_highlight();
        dirty |= app.poll_queue();
        dirty |= app
            .release_update
            .as_mut()
            .is_some_and(selfupdate::ReleaseUpdate::poll);
        let current_size = terminal.size()?;
        if current_size != size {
            size = current_size;
            dirty = true;
        }
        if mouse != app.mouse_enabled() {
            mouse = app.mouse_enabled();
            if console.set_mouse(mouse).is_err() {
                app.notice = Some(app.t("SettingsMouseUnavailable").to_owned());
            }
        }
        if dark == app.monochrome() {
            dark = !app.monochrome();
            console.set_background(dark)?;
            terminal.clear()?;
        }
        if dirty {
            terminal.draw(|frame| {
                hit = draw(frame, app);
            })?;
            dirty = false;
        }
        if !event::poll(Duration::from_millis(75))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                app.key(key);
                dirty = true;
            }
            Event::Mouse(event) if mouse => dirty |= hit.event(app, event),
            Event::Resize(_, _) => dirty = true,
            _ => {}
        }
    }
    Ok(())
}
