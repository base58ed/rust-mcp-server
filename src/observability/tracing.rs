use anyhow::{Context, Result};
use chrono::Utc;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::WithExportConfig;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::{
    EnvFilter,
    fmt::{self, FmtContext, FormatEvent, FormatFields, format},
    layer::SubscriberExt,
    registry::LookupSpan,
    util::SubscriberInitExt,
    Layer,
};

use crate::config::ObservabilityConfig;

/// Correlation ID stored in span extensions for the formatter to read.
struct CorrelationId(String);

/// tracing-subscriber Layer that captures `correlation_id` from span fields
/// into span extensions so the compact formatter can print it.
///
/// Named to avoid collision with the tower middleware layer of a similar name
/// in `crate::observability::correlation`, which operates on HTTP requests.
struct SpanCorrelationCaptureLayer;

impl<S> Layer<S> for SpanCorrelationCaptureLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(
        &self,
        attrs: &tracing::span::Attributes<'_>,
        id: &tracing::span::Id,
        ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        struct Visitor(Option<String>);

        impl tracing::field::Visit for Visitor {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if field.name() == "correlation_id" {
                    self.0 = Some(format!("{value:?}"));
                }
            }

            fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
                if field.name() == "correlation_id" {
                    self.0 = Some(value.to_owned());
                }
            }
        }

        let mut visitor = Visitor(None);
        attrs.record(&mut visitor);
        if let Some(cid) = visitor.0
            && let Some(span) = ctx.span(id)
        {
            span.extensions_mut().insert(CorrelationId(cid));
        }
    }
}

/// Compact log format: `YY-MM-DD HH:MM:SS.mmm LEVEL correlation_id target message fields...`
struct CompactFormat;

impl<S, N> FormatEvent<S, N> for CompactFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: format::Writer<'_>,
        event: &Event<'_>,
    ) -> std::fmt::Result {
        let now = Utc::now();
        write!(writer, "{}", now.format("%y-%m-%d %H:%M:%S%.3f"))?;

        let level = *event.metadata().level();
        let ansi = writer.has_ansi_escapes();
        write_level(&mut writer, level, ansi)?;

        if let Some(scope) = ctx.event_scope() {
            for span in scope {
                if let Some(CorrelationId(id)) = span.extensions().get::<CorrelationId>() {
                    if ansi { write!(writer, " \x1b[2m{id}\x1b[0m")?; }
                    else    { write!(writer, " {id}")?; }
                    break;
                }
            }
        }

        let target = event.metadata().target();
        if ansi { write!(writer, " \x1b[2m{target}\x1b[0m")?; }
        else    { write!(writer, " {target}")?; }

        write!(writer, " ")?;
        ctx.format_fields(writer.by_ref(), event)?;
        writeln!(writer)
    }
}

fn write_level(writer: &mut format::Writer<'_>, level: Level, ansi: bool) -> std::fmt::Result {
    if ansi {
        match level {
            Level::ERROR => write!(writer, " \x1b[31mERROR\x1b[0m"),
            Level::WARN => write!(writer, "  \x1b[33mWARN\x1b[0m"),
            Level::INFO => write!(writer, "  \x1b[32mINFO\x1b[0m"),
            Level::DEBUG => write!(writer, " \x1b[34mDEBUG\x1b[0m"),
            Level::TRACE => write!(writer, " \x1b[35mTRACE\x1b[0m"),
        }
    } else {
        match level {
            Level::ERROR => write!(writer, " ERROR"),
            Level::WARN => write!(writer, "  WARN"),
            Level::INFO => write!(writer, "  INFO"),
            Level::DEBUG => write!(writer, " DEBUG"),
            Level::TRACE => write!(writer, " TRACE"),
        }
    }
}

pub fn init_tracing(config: &ObservabilityConfig) -> Result<Option<SdkTracerProvider>> {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(&config.log_level));

    // JSON format includes span context (correlation_id) automatically
    // Compact format shows: YY-MM-DD HH:MM:SS.mmm LEVEL correlation_id target message
    let fmt_layer = if config.is_json_format() {
        fmt::layer()
            .json()
            .with_target(true)
            .with_thread_ids(true)
            .with_file(true)
            .with_line_number(true)
            .with_span_list(true)
            .boxed()
    } else {
        fmt::layer()
            .event_format(CompactFormat)
            .boxed()
    };

    if config.otel_enabled {
        let exporter = opentelemetry_otlp::SpanExporter::builder()
            .with_tonic()
            .with_endpoint(&config.otel_endpoint)
            .build()
            .context("failed to create OTLP exporter")?;

        let tracer_provider = SdkTracerProvider::builder()
            .with_batch_exporter(exporter)
            .build();

        let tracer = tracer_provider.tracer("rust-mcp-server");
        let otel_layer = tracing_opentelemetry::layer().with_tracer(tracer);

        tracing_subscriber::registry()
            .with(env_filter)
            .with(SpanCorrelationCaptureLayer)
            .with(fmt_layer)
            .with(otel_layer)
            .try_init()
            .context("failed to initialize tracing subscriber")?;

        Ok(Some(tracer_provider))
    } else {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(SpanCorrelationCaptureLayer)
            .with(fmt_layer)
            .try_init()
            .context("failed to initialize tracing subscriber")?;

        Ok(None)
    }
}
