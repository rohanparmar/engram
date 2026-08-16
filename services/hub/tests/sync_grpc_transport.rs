use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use engram_core::proto::engram_memory_service_client::EngramMemoryServiceClient;
use engram_core::proto::{
    sync_message, AppendEventsRequest, RegisterRobotRequest, SyncGoodbye, SyncHeartbeat, SyncHello,
    SyncMessage,
};
use engram_hub::append::{AppendEvents, AppendFuture, EventBatchSink, TrustedEventScope};
use engram_hub::grpc::events::GrpcAppendEvents;
use engram_hub::grpc::sync::{
    self as sync_transport, CompositeEngramMemoryService, ExactSyncMessage, RawSyncHandler,
    RawSyncHandlerFuture, RawSyncOutcome, RawSyncStreamContext, RawSyncStreamHandler,
};
use prost::bytes::BufMut as _;
use prost::Message as _;
use tokio::sync::oneshot;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::codegen::{http::uri::PathAndQuery, Bytes};
use tonic::transport::{Channel, Endpoint, Server};
use tonic::{Code, Request, Status, Streaming};
use uuid::Uuid;

#[tokio::test]
async fn generated_client_stream_preserves_sync_routing_and_generated_responses() {
    let handler = RecordingHandler::default();
    let observed = Arc::clone(&handler.observed);
    let observed_metadata = Arc::clone(&handler.observed_metadata);
    let (channel, stop, server) = start_server(handler).await;
    let mut client = EngramMemoryServiceClient::new(channel);

    let first = SyncMessage {
        message_id: b"edge-hello".to_vec(),
        body: Some(sync_message::Body::Hello(SyncHello::default())),
        ..SyncMessage::default()
    };
    let terminal = SyncMessage {
        message_id: b"edge-terminal".to_vec(),
        body: Some(sync_message::Body::Hello(SyncHello::default())),
        ..SyncMessage::default()
    };
    let ignored = SyncMessage {
        message_id: b"edge-ignored".to_vec(),
        body: Some(sync_message::Body::Hello(SyncHello::default())),
        ..SyncMessage::default()
    };
    let mut request = Request::new(tokio_stream::iter([first, terminal, ignored]));
    request
        .metadata_mut()
        .insert("x-engram-test-scope", "local-fixture".parse().unwrap());
    let response = client.synchronize(request).await.unwrap();
    let mut inbound = response.into_inner();
    let reply = inbound.message().await.unwrap().unwrap();
    assert_eq!(reply.in_reply_to_message_id, b"edge-hello");
    assert!(matches!(reply.body, Some(sync_message::Body::Heartbeat(_))));
    let reply = inbound.message().await.unwrap().unwrap();
    assert_eq!(reply.in_reply_to_message_id, b"edge-terminal");
    assert!(matches!(reply.body, Some(sync_message::Body::Goodbye(_))));
    assert!(
        inbound.message().await.unwrap().is_none(),
        "a terminal response closes the response stream cleanly"
    );

    {
        let recorded = observed.lock().unwrap();
        assert_eq!(recorded.len(), 2, "no message follows a terminal outcome");
        assert_eq!(recorded[0].message().message_id, b"edge-hello");
        assert_eq!(recorded[0].body_field_number(), 3);
        assert!(recorded[0].exact_body_wire().is_empty());
        assert_eq!(recorded[1].message().message_id, b"edge-terminal");
    }
    {
        let metadata = observed_metadata.lock().unwrap();
        assert_eq!(metadata.as_slice(), [Some("local-fixture".to_owned())]);
    }

    let fallback = client
        .register_robot(RegisterRobotRequest::default())
        .await
        .unwrap_err();
    assert_eq!(fallback.code(), Code::Unimplemented);
    assert_eq!(
        fallback.message(),
        "RegisterRobot is not implemented by this service slice"
    );
    let append = client
        .append_events(AppendEventsRequest::default())
        .await
        .unwrap_err();
    assert_eq!(append.code(), Code::InvalidArgument);
    assert_eq!(append.message(), "missing or invalid W3C trace context");

    stop.send(()).unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn raw_codec_preserves_noncanonical_wire_and_rejects_unbounded_or_ambiguous_messages() {
    let handler = RecordingHandler::default();
    let observed = Arc::clone(&handler.observed);
    let (channel, stop, server) = start_server(handler).await;

    // HELLO comes before message_id, both length varints are non-minimal, and
    // the nested body plus outer message each contain an unknown field.
    let exact_body = [0xa0, 0x06, 0x81, 0x00];
    let exact_message = Bytes::from_static(&[
        0x1a, 0x84, 0x00, 0xa0, 0x06, 0x81, 0x00, 0xa0, 0x06, 0x81, 0x00, 0x0a, 0x82, 0x00, b'i',
        b'd',
    ]);
    let mut inbound = raw_stream(channel.clone(), vec![exact_message.clone()])
        .await
        .unwrap();
    let reply = inbound.message().await.unwrap().unwrap();
    assert_eq!(reply.in_reply_to_message_id, b"id");

    let duplicate_body = Bytes::from_static(&[0x1a, 0x00, 0x1a, 0x00]);
    let duplicate_status = raw_stream_status(channel.clone(), duplicate_body).await;
    assert_eq!(duplicate_status.code(), Code::InvalidArgument);
    assert_eq!(
        duplicate_status.message(),
        "SyncMessage contains multiple body fields"
    );

    let duplicate_message_id = Bytes::from_static(&[0x0a, 0x00, 0x0a, 0x00, 0x1a, 0x00]);
    let duplicate_status = raw_stream_status(channel.clone(), duplicate_message_id).await;
    assert_eq!(duplicate_status.code(), Code::InvalidArgument);
    assert_eq!(
        duplicate_status.message(),
        "SyncMessage contains a duplicate singular field"
    );

    let truncated_body = Bytes::from_static(&[0x1a, 0x02, 0x00]);
    let malformed_status = raw_stream_status(channel.clone(), truncated_body).await;
    assert_eq!(malformed_status.code(), Code::InvalidArgument);
    assert_eq!(
        malformed_status.message(),
        "SyncMessage protobuf is malformed"
    );

    let oversized = Bytes::from(vec![0_u8; sync_transport::MAX_SYNC_MESSAGE_BYTES + 1]);
    let oversized_status = raw_stream_status(channel, oversized).await;
    assert_eq!(oversized_status.code(), Code::OutOfRange);

    {
        let recorded = observed.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].exact_message_wire(), exact_message.as_ref());
        assert_eq!(recorded[0].exact_body_wire(), exact_body);
        assert_eq!(recorded[0].body_field_tag(), 0x1a);
    }

    stop.send(()).unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn outcomes_may_continue_and_close_without_emitting_responses() {
    let handled = Arc::new(AtomicUsize::new(0));
    let silent_factory = SilentHandler {
        handled: Arc::clone(&handled),
    };
    let (channel, stop, server) = start_server(silent_factory).await;
    let mut client = EngramMemoryServiceClient::new(channel);
    let messages = [
        b"continue".as_slice(),
        b"close".as_slice(),
        b"ignored".as_slice(),
    ]
    .map(|message_id| SyncMessage {
        message_id: message_id.to_vec(),
        body: Some(sync_message::Body::Hello(SyncHello::default())),
        ..SyncMessage::default()
    });

    let response = client
        .synchronize(tokio_stream::iter(messages))
        .await
        .unwrap();
    let mut inbound = response.into_inner();
    assert!(inbound.message().await.unwrap().is_none());
    assert_eq!(handled.load(Ordering::SeqCst), 2);

    stop.send(()).unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn one_inbound_message_may_emit_a_bounded_ordered_response_sequence() {
    let (channel, stop, server) = start_server(MultipleResponseHandler).await;
    let mut client = EngramMemoryServiceClient::new(channel);
    let request = SyncMessage {
        message_id: b"edge-manifest".to_vec(),
        body: Some(sync_message::Body::Hello(SyncHello::default())),
        ..SyncMessage::default()
    };

    let response = client
        .synchronize(tokio_stream::iter([request]))
        .await
        .unwrap();
    let mut inbound = response.into_inner();
    let first = inbound.message().await.unwrap().unwrap();
    let second = inbound.message().await.unwrap().unwrap();
    assert_eq!(first.message_id, b"hub-manifest-ack");
    assert_eq!(second.message_id, b"hub-upload-ticket");
    assert_eq!(first.in_reply_to_message_id, b"edge-manifest");
    assert_eq!(second.in_reply_to_message_id, b"edge-manifest");
    assert!(inbound.message().await.unwrap().is_none());

    stop.send(()).unwrap();
    server.await.unwrap();
}

#[derive(Clone, Default)]
struct RecordingHandler {
    observed: Arc<Mutex<Vec<ExactSyncMessage>>>,
    observed_metadata: Arc<Mutex<Vec<Option<String>>>>,
}

impl RawSyncHandler for RecordingHandler {
    type StreamHandler = RecordingStreamHandler;

    fn open_stream(&self, context: RawSyncStreamContext) -> Self::StreamHandler {
        self.observed_metadata.lock().unwrap().push(
            context
                .metadata()
                .get("x-engram-test-scope")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned),
        );
        RecordingStreamHandler {
            observed: Arc::clone(&self.observed),
            handled: 0,
        }
    }
}

struct RecordingStreamHandler {
    observed: Arc<Mutex<Vec<ExactSyncMessage>>>,
    handled: usize,
}

impl RawSyncStreamHandler for RecordingStreamHandler {
    fn handle(&mut self, message: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        Box::pin(async move {
            let reply_to = message.message().message_id.clone();
            self.observed.lock().unwrap().push(message);
            self.handled += 1;
            if self.handled == 1 {
                Ok(RawSyncOutcome::Continue(Some(SyncMessage {
                    message_id: b"hub-heartbeat".to_vec(),
                    in_reply_to_message_id: reply_to,
                    body: Some(sync_message::Body::Heartbeat(SyncHeartbeat::default())),
                    ..SyncMessage::default()
                })))
            } else {
                Ok(RawSyncOutcome::Close(Some(SyncMessage {
                    message_id: b"hub-goodbye".to_vec(),
                    in_reply_to_message_id: reply_to,
                    body: Some(sync_message::Body::Goodbye(SyncGoodbye {
                        safe_reason: "transport candidate".to_owned(),
                        clean_shutdown: true,
                        producer_revision: 0,
                        observed_at: None,
                    })),
                    ..SyncMessage::default()
                })))
            }
        })
    }
}

struct SilentHandler {
    handled: Arc<AtomicUsize>,
}

struct MultipleResponseHandler;

impl RawSyncHandler for MultipleResponseHandler {
    type StreamHandler = MultipleResponseStreamHandler;

    fn open_stream(&self, _context: RawSyncStreamContext) -> Self::StreamHandler {
        MultipleResponseStreamHandler
    }
}

struct MultipleResponseStreamHandler;

impl RawSyncStreamHandler for MultipleResponseStreamHandler {
    fn handle(&mut self, message: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        let reply_to = message.message().message_id.clone();
        Box::pin(std::future::ready(Ok(RawSyncOutcome::CloseMany(vec![
            SyncMessage {
                message_id: b"hub-manifest-ack".to_vec(),
                in_reply_to_message_id: reply_to.clone(),
                ..SyncMessage::default()
            },
            SyncMessage {
                message_id: b"hub-upload-ticket".to_vec(),
                in_reply_to_message_id: reply_to,
                ..SyncMessage::default()
            },
        ]))))
    }
}

impl RawSyncHandler for SilentHandler {
    type StreamHandler = SilentStreamHandler;

    fn open_stream(&self, _context: RawSyncStreamContext) -> Self::StreamHandler {
        SilentStreamHandler {
            handled: Arc::clone(&self.handled),
        }
    }
}

struct SilentStreamHandler {
    handled: Arc<AtomicUsize>,
}

impl RawSyncStreamHandler for SilentStreamHandler {
    fn handle(&mut self, _message: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        let handled = self.handled.fetch_add(1, Ordering::SeqCst) + 1;
        Box::pin(std::future::ready(Ok(if handled == 1 {
            RawSyncOutcome::Continue(None)
        } else {
            RawSyncOutcome::Close(None)
        })))
    }
}

async fn start_server<H: RawSyncHandler>(
    handler: H,
) -> (Channel, oneshot::Sender<()>, tokio::task::JoinHandle<()>) {
    let fallback = GrpcAppendEvents::new(Arc::new(AppendEvents::new(UnusedSink)), trusted_scope())
        .into_server();
    let service = CompositeEngramMemoryService::new(fallback, handler);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let address = listener.local_addr().unwrap();
    let (stop_tx, stop_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        Server::builder()
            .add_service(service)
            .serve_with_incoming_shutdown(TcpListenerStream::new(listener), async {
                let _ = stop_rx.await;
            })
            .await
            .unwrap();
    });
    let channel = Endpoint::from_shared(format!("http://{address}"))
        .unwrap()
        .connect()
        .await
        .unwrap();
    (channel, stop_tx, server)
}

#[derive(Clone, Copy)]
struct UnusedSink;

impl EventBatchSink for UnusedSink {
    fn append<'a>(
        &'a self,
        _scope: &'a TrustedEventScope,
        _robot_boot_id: Uuid,
        _event_wires: Vec<Vec<u8>>,
    ) -> AppendFuture<'a> {
        Box::pin(async { Err(engram_hub::append::AppendError::SinkUnavailable) })
    }
}

fn trusted_scope() -> TrustedEventScope {
    TrustedEventScope::new(
        uuid("01989abc-0000-7000-8000-000000000002"),
        uuid("01989abc-0000-7000-8000-000000000003"),
        uuid("01989abc-0000-7000-8000-000000000004"),
        uuid("01989abc-0000-7000-8000-000000000005"),
        "fixture",
    )
    .unwrap()
}

fn uuid(value: &str) -> Uuid {
    Uuid::parse_str(value).unwrap()
}

async fn raw_stream(
    channel: Channel,
    messages: Vec<Bytes>,
) -> Result<Streaming<SyncMessage>, Status> {
    let mut client = tonic::client::Grpc::new(channel);
    client
        .ready()
        .await
        .map_err(|_| Status::unavailable("raw sync client unavailable"))?;
    let response = client
        .streaming(
            Request::new(tokio_stream::iter(messages)),
            PathAndQuery::from_static(sync_transport::SYNCHRONIZE_PATH),
            RawClientCodec,
        )
        .await?;
    Ok(response.into_inner())
}

async fn raw_stream_status(channel: Channel, message: Bytes) -> Status {
    match raw_stream(channel, vec![message]).await {
        Ok(mut stream) => stream.message().await.unwrap_err(),
        Err(status) => status,
    }
}

#[derive(Clone, Copy)]
struct RawClientCodec;

impl Codec for RawClientCodec {
    type Encode = Bytes;
    type Decode = SyncMessage;
    type Encoder = RawBytesEncoder;
    type Decoder = SyncMessageDecoder;

    fn encoder(&mut self) -> Self::Encoder {
        RawBytesEncoder
    }

    fn decoder(&mut self) -> Self::Decoder {
        SyncMessageDecoder
    }
}

struct RawBytesEncoder;

impl Encoder for RawBytesEncoder {
    type Item = Bytes;
    type Error = Status;

    fn encode(&mut self, item: Bytes, destination: &mut EncodeBuf<'_>) -> Result<(), Status> {
        destination.put_slice(&item);
        Ok(())
    }
}

struct SyncMessageDecoder;

impl Decoder for SyncMessageDecoder {
    type Item = SyncMessage;
    type Error = Status;

    fn decode(&mut self, source: &mut DecodeBuf<'_>) -> Result<Option<SyncMessage>, Status> {
        SyncMessage::decode(source)
            .map(Some)
            .map_err(|_| Status::internal("test response decode failed"))
    }
}
