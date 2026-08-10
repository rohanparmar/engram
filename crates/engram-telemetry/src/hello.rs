use opentelemetry::metrics::{Counter, Histogram, Meter};
use opentelemetry::trace::{Span, SpanKind, TraceContextExt, Tracer};
use opentelemetry::{Context, KeyValue};

use crate::SafeIdentity;

pub const HELLO_REQUESTS: &str = "engram.hello.requests";
pub const HELLO_DURATION: &str = "engram.hello.duration";

/// Specification-owned and private hello span names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpanName {
    AdapterReceive,
    EdgeAppend,
    SyncUpload,
    HubPersist,
    ClaimPropose,
    ValidatorRun,
    BeliefMaterialize,
    MemoryQuery,
    MemoryCompile,
    PolicyEvaluate,
    MemtrustEvaluate,
    ActionExecute,
    OutcomeCommit,
    HelloRequest,
    HelloGrpcClient,
    HelloGrpcServer,
    HelloNatsPublish,
    HelloNatsConsume,
}

impl SpanName {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AdapterReceive => "adapter.receive",
            Self::EdgeAppend => "edge.append",
            Self::SyncUpload => "sync.upload",
            Self::HubPersist => "hub.persist",
            Self::ClaimPropose => "claim.propose",
            Self::ValidatorRun => "validator.run",
            Self::BeliefMaterialize => "belief.materialize",
            Self::MemoryQuery => "memory.query",
            Self::MemoryCompile => "memory.compile",
            Self::PolicyEvaluate => "policy.evaluate",
            Self::MemtrustEvaluate => "memtrust.evaluate",
            Self::ActionExecute => "action.execute",
            Self::OutcomeCommit => "outcome.commit",
            Self::HelloRequest => "hello.request",
            Self::HelloGrpcClient => "hello.grpc.client",
            Self::HelloGrpcServer => "hello.grpc.server",
            Self::HelloNatsPublish => "hello.nats.publish",
            Self::HelloNatsConsume => "hello.nats.consume",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HelloResult {
    Ok,
    Error,
}

impl HelloResult {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HelloEmission<'a> {
    pub name: SpanName,
    pub kind: SpanKind,
    pub identity: &'a SafeIdentity,
    pub result: HelloResult,
    pub duration_seconds: f64,
}

/// Low-cardinality hello metrics used to prove trace/metric instrumentation.
#[derive(Clone, Debug)]
pub struct HelloInstruments {
    requests: Counter<u64>,
    duration: Histogram<f64>,
}

impl HelloInstruments {
    #[must_use]
    pub fn new(meter: &Meter) -> Self {
        Self {
            requests: meter
                .u64_counter(HELLO_REQUESTS)
                .with_description("Completed private hello operations")
                .build(),
            duration: meter
                .f64_histogram(HELLO_DURATION)
                .with_description("Private hello operation duration")
                .with_unit("s")
                .build(),
        }
    }

    /// Emit a bounded span plus one counter and duration measurement.
    pub fn emit<T: Tracer>(
        &self,
        tracer: &T,
        parent: &Context,
        emission: HelloEmission<'_>,
    ) -> Context
    where
        T::Span: Send + Sync + 'static,
    {
        let mut attributes = emission.identity.span_attributes();
        attributes.push(KeyValue::new("engram.operation", emission.name.as_str()));
        attributes.push(KeyValue::new("engram.result", emission.result.as_str()));

        let mut span = tracer
            .span_builder(emission.name.as_str())
            .with_kind(emission.kind)
            .start_with_context(tracer, parent);
        span.set_attributes(attributes.clone());
        let context = parent.with_span(span);

        let metric_attributes = [
            KeyValue::new("engram.operation", emission.name.as_str()),
            KeyValue::new("engram.result", emission.result.as_str()),
        ];
        self.requests.add(1, &metric_attributes);
        self.duration
            .record(emission.duration_seconds.max(0.0), &metric_attributes);
        context
    }
}

#[cfg(test)]
mod tests {
    use opentelemetry::metrics::MeterProvider as _;
    use opentelemetry::trace::{SpanKind, TracerProvider as _};
    use opentelemetry::Context;
    use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader, SdkMeterProvider};
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};

    use super::*;

    #[test]
    fn hello_emits_a_safe_span_counter_and_histogram() {
        let span_exporter = InMemorySpanExporter::default();
        let tracer_provider = SdkTracerProvider::builder()
            .with_simple_exporter(span_exporter.clone())
            .build();
        let tracer = tracer_provider.tracer("engram.telemetry.hello");

        let metric_exporter = InMemoryMetricExporter::default();
        let meter_provider = SdkMeterProvider::builder()
            .with_reader(PeriodicReader::builder(metric_exporter.clone()).build())
            .build();
        let meter = meter_provider.meter("engram.telemetry.hello");
        let instruments = HelloInstruments::new(&meter);
        let identity = SafeIdentity::new(
            &[9_u8; 32],
            "site-HOSTILE-SENTINEL",
            Some("robot-HOSTILE-SENTINEL"),
            &[],
        )
        .unwrap();

        let context = instruments.emit(
            &tracer,
            &Context::new(),
            HelloEmission {
                name: SpanName::HelloRequest,
                kind: SpanKind::Server,
                identity: &identity,
                result: HelloResult::Ok,
                duration_seconds: 0.001,
            },
        );
        drop(context);
        tracer_provider.force_flush().unwrap();
        meter_provider.force_flush().unwrap();

        let spans = span_exporter.get_finished_spans().unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].name, SpanName::HelloRequest.as_str());
        assert!(!format!("{spans:?}").contains("HOSTILE-SENTINEL"));

        let metrics = metric_exporter.get_finished_metrics().unwrap();
        let rendered = format!("{metrics:?}");
        assert!(rendered.contains(HELLO_REQUESTS));
        assert!(rendered.contains(HELLO_DURATION));
        assert!(!rendered.contains("HOSTILE-SENTINEL"));
    }
}
