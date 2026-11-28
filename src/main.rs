mod app;
mod catalog;
mod cli;
mod config;
mod operations;
mod packages;
mod process;
mod search;
mod selfupdate;
mod terminal;
#[cfg(test)]
mod tests;
mod ui;

fn main() -> std::process::ExitCode {
    cli::start()
}
