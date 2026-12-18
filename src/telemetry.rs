//! Logging and tracing.
//!
//! The activity log goes to stdout: pretty or JSON lines, filtered by `RUST_LOG` (default `info`,
//! with the MCP SDK's own chatter at `warn`). `RUST_LOG` is read here, not in the config: it is the
//! filter's own standard variable.
//!
//! Traces are exported with OpenTelemetry over OTLP (HTTP/protobuf), only when the standard
//! variables ask for it; with none set nothing is exported and no exporter, client or thread is
//! built:
//!
//! - `OTEL_SDK_DISABLED=true` turns it off.
//! - `OTEL_TRACES_EXPORTER` is `otlp` or `none`. Unset (or empty) means `otlp` when
//!   `OTEL_EXPORTER_OTLP_ENDPOINT` or `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` is set, else `none`.
//!   Anything else (`console` included) is reported at startup and exports nothing.
//! - The exporter's own variables (`OTEL_EXPORTER_OTLP_ENDPOINT`, `_HEADERS`, `_TIMEOUT`, ...) are
//!   read by it; the endpoint must be plain `http://`, as there is no TLS in the binary.
//! - `OTEL_SERVICE_NAME` defaults to `choreography`; `OTEL_RESOURCE_ATTRIBUTES` is honoured.
//!
//! Only the spans made by [`call_span`] go to OpenTelemetry (their target is [`SPAN_TARGET`]), and
//! they stay out of the stdout lines.

use std::io::IsTerminal;
use std::time::Duration;

use anyhow::{Context, Result};
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::SpanExporter;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing::Span;
use tracing_subscriber::filter::{FilterExt, Targets, filter_fn};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, Registry};

use crate::config::LogFormat;

/// The target of the spans that are exported, and of no other span or event.
const SPAN_TARGET: &str = "trace";

/// The service name when `OTEL_SERVICE_NAME` is not set.
const SERVICE_NAME: &str = "choreography";

/// The most `shutdown` waits for the last spans to be sent.
const FLUSH: Duration = Duration::from_secs(5);

/// Where traces go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exporter {
    Otlp,
    None,
}

/// Reads the `OTEL_*` variables through `var` (unset and empty are the same).
fn exporter(var: impl Fn(&str) -> Option<String>) -> Result<Exporter, String> {
    let var = |name: &str| var(name).filter(|value| !value.is_empty());
    if var("OTEL_SDK_DISABLED").is_some_and(|value| value.eq_ignore_ascii_case("true")) {
        return Ok(Exporter::None);
    }
    match var("OTEL_TRACES_EXPORTER").as_deref() {
        Some("otlp") => Ok(Exporter::Otlp),
        Some("none") => Ok(Exporter::None),
        Some(other) => Err(format!(
            "OTEL_TRACES_EXPORTER={other:?} is not supported: use otlp or none"
        )),
        None => {
            let endpoint = var("OTEL_EXPORTER_OTLP_ENDPOINT")
                .or_else(|| var("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT"))
                .is_some();
            Ok(if endpoint {
                Exporter::Otlp
            } else {
                Exporter::None
            })
        }
    }
}

/// Keeps the tracer provider, if there is one, until [`Telemetry::shutdown`] flushes it.
#[must_use = "call shutdown() when the server has stopped, or the last spans are lost"]
pub(crate) struct Telemetry {
    provider: Option<SdkTracerProvider>,
}

impl Telemetry {
    /// Sends what is still buffered, waiting at most five seconds.
    pub(crate) fn shutdown(self) {
        if let Some(provider) = self.provider
            && let Err(error) = provider.shutdown_with_timeout(FLUSH)
        {
            tracing::warn!(%error, "flushing the traces");
        }
    }
}

/// Starts logging to stdout in `format`, and trace export if the environment asks for it. Call it
/// before the async runtime starts: the exporter's HTTP client runs on its own thread.
pub(crate) fn init(format: LogFormat) -> Result<Telemetry> {
    let filter = if std::env::var_os("RUST_LOG").is_some() {
        EnvFilter::builder()
            .with_default_directive(tracing::Level::INFO.into())
            .from_env()
            .context("reading RUST_LOG")?
    } else {
        // The SDK that serves `/mcp` logs every session it opens; that is noise next to the
        // activity lines. `RUST_LOG=info` brings it back.
        EnvFilter::new("info,rmcp=warn")
    };
    // The exported spans would otherwise prefix every activity line with their fields.
    let filter = filter.and(filter_fn(|meta| meta.target() != SPAN_TARGET));
    let fmt = match format {
        // Colour only on a terminal; tracing-subscriber also honours NO_COLOR.
        LogFormat::Pretty => tracing_subscriber::fmt::layer()
            .with_writer(std::io::stdout)
            .with_ansi(std::io::stdout().is_terminal())
            .with_filter(filter)
            .boxed(),
        LogFormat::Json => tracing_subscriber::fmt::layer()
            .json()
            .with_writer(std::io::stdout)
            .with_filter(filter)
            .boxed(),
    };

    let mut problem = None;
    let provider = match exporter(|name| std::env::var(name).ok()) {
        Ok(Exporter::Otlp) => match provider() {
            Ok(provider) => Some(provider),
            Err(error) => {
                problem = Some(format!("traces are not exported: {error:#}"));
                None
            }
        },
        Ok(Exporter::None) => None,
        Err(error) => {
            problem = Some(error);
            None
        }
    };
    let otel = provider.as_ref().map(layer);
    Registry::default()
        .with(fmt)
        .with(otel)
        .try_init()
        .map_err(|error| anyhow::anyhow!(error))
        .context("starting the log")?;
    if let Some(problem) = problem {
        tracing::warn!("{problem}");
    }
    Ok(Telemetry { provider })
}

/// A tracer provider that batches spans to the OTLP endpoint in the environment.
fn provider() -> Result<SdkTracerProvider> {
    let exporter = SpanExporter::builder()
        .with_http()
        .build()
        .context("building the OTLP exporter")?;
    let name = std::env::var("OTEL_SERVICE_NAME")
        .ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| SERVICE_NAME.to_owned());
    let resource = Resource::builder()
        .with_service_name(name)
        .with_attribute(opentelemetry::KeyValue::new(
            "service.version",
            env!("CARGO_PKG_VERSION"),
        ))
        .build();
    Ok(SdkTracerProvider::builder()
        .with_resource(resource)
        .with_batch_exporter(exporter)
        .build())
}

/// The layer that turns the spans of target [`SPAN_TARGET`] into OpenTelemetry spans of `provider`.
fn layer<S>(provider: &SdkTracerProvider) -> impl Layer<S> + use<S>
where
    S: tracing::Subscriber + for<'a> tracing_subscriber::registry::LookupSpan<'a>,
{
    tracing_opentelemetry::layer()
        .with_tracer(provider.tracer(SERVICE_NAME))
        .with_filter(Targets::new().with_target(SPAN_TARGET, tracing::Level::INFO))
}

/// The span of one tool call: its tool, and the member and result once they are known
/// ([`record_call`]). It never holds what an agent wrote.
pub(crate) fn call_span(tool: &'static str) -> Span {
    tracing::info_span!(
        target: SPAN_TARGET,
        "tool_call",
        tool,
        member = tracing::field::Empty,
        result = tracing::field::Empty,
        otel.status_code = tracing::field::Empty,
    )
}

/// Records on the current call span who made the call (if known) and how it ended: `ok` or the
/// error code.
pub(crate) fn record_call(member: Option<&str>, result: &str) {
    let span = Span::current();
    if let Some(member) = member {
        span.record("member", member);
    }
    span.record("result", result);
    if result != "ok" {
        span.record("otel.status_code", "ERROR");
    }
}

#[cfg(test)]
pub(crate) mod testing {
    //! A tracer that keeps its spans in memory.

    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};
    use tracing_subscriber::Registry;
    use tracing_subscriber::layer::SubscriberExt;

    /// A subscriber with the export layer, the exporter its spans end up in, and the provider,
    /// which must outlive them (dropping it shuts the exporter down).
    pub(crate) fn subscriber() -> (
        impl tracing::Subscriber,
        InMemorySpanExporter,
        SdkTracerProvider,
    ) {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        (
            Registry::default().with(super::layer(&provider)),
            exporter,
            provider,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::{Exporter, exporter};

    fn decide(vars: &[(&str, &str)]) -> Result<Exporter, String> {
        let vars: HashMap<_, _> = vars.iter().copied().collect();
        exporter(|name| vars.get(name).map(|value| (*value).to_owned()))
    }

    #[test]
    fn with_no_variables_nothing_is_exported() {
        assert_eq!(decide(&[]), Ok(Exporter::None));
        assert_eq!(
            decide(&[
                ("OTEL_TRACES_EXPORTER", ""),
                ("OTEL_EXPORTER_OTLP_ENDPOINT", "")
            ]),
            Ok(Exporter::None)
        );
        // Other signals' variables and the service name don't turn traces on.
        assert_eq!(
            decide(&[
                ("OTEL_METRICS_EXPORTER", "otlp"),
                ("OTEL_SERVICE_NAME", "x")
            ]),
            Ok(Exporter::None)
        );
    }

    #[test]
    fn an_endpoint_or_the_exporter_variable_turns_otlp_on() {
        let endpoint = ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318");
        assert_eq!(decide(&[endpoint]), Ok(Exporter::Otlp));
        let traces = (
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
            "http://localhost:4318/v1/traces",
        );
        assert_eq!(decide(&[traces]), Ok(Exporter::Otlp));
        assert_eq!(
            decide(&[("OTEL_TRACES_EXPORTER", "otlp")]),
            Ok(Exporter::Otlp)
        );
    }

    #[test]
    fn none_and_the_disable_switch_win_over_an_endpoint() {
        let endpoint = ("OTEL_EXPORTER_OTLP_ENDPOINT", "http://localhost:4318");
        assert_eq!(
            decide(&[endpoint, ("OTEL_TRACES_EXPORTER", "none")]),
            Ok(Exporter::None)
        );
        assert_eq!(
            decide(&[endpoint, ("OTEL_SDK_DISABLED", "TRUE")]),
            Ok(Exporter::None)
        );
    }

    #[test]
    fn an_exporter_we_dont_have_is_an_error_naming_it() {
        let error = decide(&[("OTEL_TRACES_EXPORTER", "console")]).unwrap_err();
        assert!(error.contains("console"), "{error}");
    }
}
