//! What the HTTP handlers share: the database, the time and the settings that shape a request.

use sqlx::SqlitePool;

use crate::clock::Clock;
use crate::config::{Config, Limits};
use crate::events::Events;
use crate::rate_limit::Limiter;

/// Built once in `serve` and handed to the bearer layer and the MCP tools. The pool and the
/// clock live here, so a handler owns its transactions and a repository never reads the time.
pub(crate) struct AppState {
    pub(crate) pool: SqlitePool,
    pub(crate) clock: Clock,
    pub(crate) limits: Limits,
    pub(crate) limiter: Limiter,
    /// What the operator's web page is told as it happens.
    pub(crate) events: Events,
}

impl AppState {
    pub(crate) fn new(pool: SqlitePool, clock: Clock, config: &Config) -> Self {
        Self {
            pool,
            clock,
            limits: config.limits.clone(),
            limiter: Limiter::new(&config.rate_limit),
            events: Events::new(),
        }
    }
}
