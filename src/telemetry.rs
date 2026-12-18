//! The activity log on stdout: pretty or JSON lines, filtered by `RUST_LOG` (default `info`).
//!
//! OpenTelemetry export comes later. `RUST_LOG` is read here, not in the config: it is the
//! filter's own standard variable.

use std::io::IsTerminal;

use anyhow::{Context, Result};
use tracing_subscriber::EnvFilter;

use crate::config::LogFormat;

/// Starts logging to stdout in `format`.
pub(crate) fn init(format: LogFormat) -> Result<()> {
    let filter = EnvFilter::builder()
        .with_default_directive(tracing::Level::INFO.into())
        .from_env()
        .context("reading RUST_LOG")?;
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stdout);
    match format {
        // Colour only on a terminal; tracing-subscriber also honours NO_COLOR.
        LogFormat::Pretty => builder
            .with_ansi(std::io::stdout().is_terminal())
            .try_init(),
        LogFormat::Json => builder.json().try_init(),
    }
    .map_err(|error| anyhow::anyhow!(error))
    .context("starting the log")
}
