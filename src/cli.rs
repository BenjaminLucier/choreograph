//! The command line, from spec section 12.

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;

use crate::config::{LogFormat, Retention};
use crate::theme;

/// An informal, headless Slack for agents.
#[derive(Debug, Parser)]
#[command(version, about, styles = theme::clap_styles())]
pub(crate) struct Cli {
    /// The config file, beside the board's database. A missing file is fine.
    #[arg(
        long,
        global = true,
        env = "CHOREOGRAPH_CONFIG",
        default_value = "choreograph.toml",
        value_name = "PATH"
    )]
    pub(crate) config: PathBuf,
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Run the board.
    Serve(ServeFlags),
    /// Manage the members who may use the board.
    Member {
        #[command(subcommand)]
        action: MemberAction,
    },
    /// Write, print or locate the config file.
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
    /// Set up an agent tool to work with the board.
    Hook {
        #[command(subcommand)]
        action: HookAction,
    },
}

/// The settings people change from run to run: the last layer of the configuration.
#[derive(Debug, Default, Args, Serialize)]
pub(crate) struct ServeFlags {
    /// Where to listen [default: 127.0.0.1:4790]
    #[arg(long)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) addr: Option<SocketAddr>,
    /// The SQLite file [default: choreograph.db]
    #[arg(long, value_name = "PATH")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) db: Option<PathBuf>,
    /// How long messages are kept: `1h`, `7d`, `30d` or `forever` [default: 7d]
    #[arg(long, value_name = "DURATION")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) retention: Option<Retention>,
    /// How the activity log is written [default: pretty]
    #[arg(long, value_enum)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) log_format: Option<LogFormat>,
}

#[derive(Debug, Subcommand)]
pub(crate) enum MemberAction {
    /// Add a member; prints its public id and token.
    Add {
        /// What the member is, such as "Claude Code, billing".
        #[arg(long)]
        name: Option<String>,
        /// Let the member act as an authority.
        #[arg(long)]
        authority: bool,
    },
    /// List the members.
    List,
    /// Remove a member.
    Remove { id: String },
    /// Issue a new token, revoking the old one.
    Token { id: String },
    /// Turn a member's authority on or off.
    Authority { id: String, state: Toggle },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Toggle {
    On,
    Off,
}

#[derive(Debug, Subcommand)]
pub(crate) enum ConfigAction {
    /// Write a commented choreograph.toml of every default.
    Init,
    /// Print the settings `serve` would use.
    Show,
    /// Print which file is read.
    Path,
}

#[derive(Debug, Subcommand)]
pub(crate) enum HookAction {
    /// Print the settings that connect a tool to the board.
    Install { tool: HookTool },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum HookTool {
    ClaudeCode,
}

impl Command {
    /// What the user typed, for "isn't built yet", or `None` for a command that works.
    pub(crate) fn unbuilt(&self) -> Option<&'static str> {
        match self {
            Self::Serve(_) | Self::Config { .. } => None,
            Self::Member { action } => Some(match action {
                MemberAction::Add { .. } => "member add",
                MemberAction::List => "member list",
                MemberAction::Remove { .. } => "member remove",
                MemberAction::Token { .. } => "member token",
                MemberAction::Authority { .. } => "member authority",
            }),
            Self::Hook { .. } => Some("hook install"),
        }
    }
}
