//! The theme: named roles in the terminal's own colours (rust/references/terminal.md).
//!
//! Code names a role, never a colour. Only the named ANSI colours and effects appear here, so
//! the user's colour scheme decides how they look; anstream strips them when the output isn't a
//! terminal or `NO_COLOR` is set.

use anstyle::{AnsiColor, Style};

/// The thing that matters on screen: a title, a command.
pub const ACCENT: Style = AnsiColor::Blue.on_default();
/// Passed, done, available.
pub const GOOD: Style = AnsiColor::Green.on_default();
/// Needs a look, held, skipped for a reason.
pub const WARN: Style = AnsiColor::Yellow.on_default();
/// Failed, and an error's prefix.
pub const BAD: Style = AnsiColor::Red.on_default().bold();
/// A link, a path, a command to run.
pub const INFO: Style = AnsiColor::Cyan.on_default();
/// Secondary text, borders, hints. Dim, never `BrightBlack`.
pub const MUTED: Style = Style::new().dimmed();
/// Headings and table headers.
pub const HEADING: Style = Style::new().bold();

/// `text` in `style`, for `format!`.
pub fn paint(style: Style, text: impl std::fmt::Display) -> String {
    format!("{style}{text}{style:#}")
}

/// Help and error colours: `#[command(styles = theme::clap_styles())]`.
pub const fn clap_styles() -> clap::builder::Styles {
    clap::builder::Styles::styled()
        .header(HEADING.underline())
        .usage(HEADING.underline())
        .literal(ACCENT.bold())
        .placeholder(INFO)
        .error(BAD)
        .valid(GOOD)
        .invalid(WARN)
        .context(MUTED)
        .context_value(INFO)
}
