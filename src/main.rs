//! `choreography`: a message board for agents, served over MCP. See `docs/spec.md`.

mod app;
mod auth;
mod cli;
mod clock;
mod config;
mod credential;
mod db;
mod delivery;
mod follow;
mod group;
mod mcp;
mod member;
mod member_command;
mod mention;
mod message;
mod rate_limit;
mod retention;
mod search;
mod serve;
mod status;
mod telemetry;
mod theme;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::Parser;

use crate::cli::{Cli, Command, ConfigAction};
use crate::config::Config;

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        // A closed pipe, as in `choreography config show | head`, isn't an error: the reader has
        // what it wanted.
        Err(error) if is_broken_pipe(&error) => ExitCode::SUCCESS,
        Err(error) => {
            let bad = theme::BAD;
            let _ = writeln!(anstream::stderr(), "{bad}error:{bad:#} {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    if let Some(name) = cli.command.unbuilt() {
        bail!("{name} isn't built yet");
    }
    match cli.command {
        Command::Config { action } => config_command(&action, &cli.config),
        Command::Serve(flags) => {
            let config = Config::load(&cli.config, &flags)?;
            telemetry::init(config.log_format)?;
            serve::run(&config).await
        }
        Command::Member(args) => member_command::run(&args, &cli.config).await,
        Command::Hook { .. } => unreachable!("reported as unbuilt"),
    }
}

/// Whether a write failed because whoever reads the output has stopped.
fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<io::Error>())
        .any(|cause| cause.kind() == io::ErrorKind::BrokenPipe)
}

fn config_command(action: &ConfigAction, path: &Path) -> Result<()> {
    match action {
        ConfigAction::Path => writeln!(anstream::stdout(), "{}", path.display())?,
        ConfigAction::Show => {
            let config = Config::load(path, &cli::ServeFlags::default())?;
            let text = toml::to_string(&config).context("printing the configuration")?;
            write!(anstream::stdout(), "{text}")?;
        }
        ConfigAction::Init => {
            // `create_new` refuses an existing file atomically, so two inits can't both write.
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .map_err(|error| match error.kind() {
                    io::ErrorKind::AlreadyExists => {
                        anyhow::anyhow!("{} already exists", path.display())
                    }
                    _ => anyhow::Error::new(error).context(format!("writing {}", path.display())),
                })?;
            file.write_all(config::TEMPLATE.as_bytes())
                .with_context(|| format!("writing {}", path.display()))?;
            writeln!(
                anstream::stderr(),
                "{} {}",
                theme::paint(theme::GOOD, "✓ Wrote"),
                theme::paint(theme::INFO, path.display())
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io;

    #[test]
    fn only_a_closed_pipe_ends_quietly() {
        let closed = anyhow::Error::from(io::Error::from(io::ErrorKind::BrokenPipe));
        assert!(super::is_broken_pipe(
            &closed.context("printing the config")
        ));
        let full = anyhow::Error::from(io::Error::from(io::ErrorKind::StorageFull));
        assert!(!super::is_broken_pipe(&full));
        assert!(!super::is_broken_pipe(&anyhow::anyhow!("not an io error")));
    }
}
