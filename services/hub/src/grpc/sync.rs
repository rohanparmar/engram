//! Lossless gRPC transport for the Draft `Synchronize` stream.
//!
//! Generated clients still exchange ordinary [`SyncMessage`] values. Inbound
//! messages are decoded through a custom Tonic codec so the handler also sees
//! the exact outer message and nested body wire bytes. This module establishes
//! no authentication or production synchronization authority.

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use engram_core::proto::SyncMessage;
use prost::Message as _;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::codec::{BufferSettings, Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use tonic::codegen::{http, Body as HttpBody, BoxFuture, Bytes, Service, StdError};
use tonic::metadata::MetadataMap;
use tonic::server::StreamingService;
use tonic::{Request, Response, Status, Streaming};

/// Canonical generated gRPC route for the bidirectional synchronization stream.
pub const SYNCHRONIZE_PATH: &str = "/engram.v1.EngramMemoryService/Synchronize";
/// Maximum exact bytes in one uncompressed inbound or outbound `SyncMessage`.
pub const MAX_SYNC_MESSAGE_BYTES: usize = 5 * 1024 * 1024;
const RESPONSE_CHANNEL_CAPACITY: usize = 1;
const MAX_RESPONSES_PER_INBOUND_MESSAGE: usize = 2;
const MAX_PROTOBUF_GROUP_DEPTH: usize = 100;

/// One decoded `SyncMessage` retaining its exact pre-Prost wire representation.
pub struct ExactSyncMessage {
    message: SyncMessage,
    exact_message_wire: Bytes,
    body_field_number: u32,
    exact_body_wire: Bytes,
}

impl ExactSyncMessage {
    /// Typed message used for semantic validation after the raw transport gate.
    #[must_use]
    pub const fn message(&self) -> &SyncMessage {
        &self.message
    }

    /// Exact uncompressed protobuf bytes delivered in this gRPC message frame.
    #[must_use]
    pub fn exact_message_wire(&self) -> &[u8] {
        &self.exact_message_wire
    }

    /// Oneof field number identifying the exact nested body.
    #[must_use]
    pub const fn body_field_number(&self) -> u32 {
        self.body_field_number
    }

    /// Protobuf key used by the Draft operation-digest preimage.
    #[must_use]
    pub const fn body_field_tag(&self) -> u32 {
        (self.body_field_number << 3) | 2
    }

    /// Exact nested body bytes, excluding its outer key and length prefix.
    #[must_use]
    pub fn exact_body_wire(&self) -> &[u8] {
        &self.exact_body_wire
    }

    /// Consume the lossless wrapper after raw-dependent validation is complete.
    #[must_use]
    pub fn into_message(self) -> SyncMessage {
        self.message
    }

    fn decode(exact_message_wire: Bytes) -> Result<Self, Status> {
        if exact_message_wire.len() > MAX_SYNC_MESSAGE_BYTES {
            return Err(Status::out_of_range("SyncMessage exceeds 5 MiB"));
        }
        let (body_field_number, body_range) = scan_sync_message(&exact_message_wire)?;
        let exact_body_wire = exact_message_wire.slice(body_range);
        let message = SyncMessage::decode(exact_message_wire.clone())
            .map_err(|_| Status::invalid_argument("SyncMessage protobuf is malformed"))?;
        Ok(Self {
            message,
            exact_message_wire,
            body_field_number,
            exact_body_wire,
        })
    }
}

/// Transport evidence retained when one synchronization stream is accepted.
///
/// Metadata and extensions are inputs to the optional workload-authentication
/// wrapper; the raw transport does not interpret either as synchronization
/// authority.
pub struct RawSyncStreamContext {
    metadata: MetadataMap,
    extensions: http::Extensions,
    workload_authenticated: bool,
}

impl RawSyncStreamContext {
    #[must_use]
    pub const fn metadata(&self) -> &MetadataMap {
        &self.metadata
    }

    #[must_use]
    pub const fn extensions(&self) -> &http::Extensions {
        &self.extensions
    }

    /// Whether the workload-identity wrapper authenticated this exact stream.
    #[must_use]
    pub const fn workload_authenticated(&self) -> bool {
        self.workload_authenticated
    }

    pub(crate) fn mark_workload_authenticated(&mut self) {
        self.workload_authenticated = true;
    }
}

/// Whether processing continues after an optional generated response.
pub enum RawSyncOutcome {
    Continue(Option<SyncMessage>),
    Close(Option<SyncMessage>),
    /// Continue after emitting an ordered bounded response sequence.
    ContinueMany(Vec<SyncMessage>),
    /// Close after emitting an ordered bounded response sequence.
    CloseMany(Vec<SyncMessage>),
}

/// Future returned by [`RawSyncStreamHandler::handle`].
pub type RawSyncHandlerFuture<'a> =
    Pin<Box<dyn Future<Output = Result<RawSyncOutcome, Status>> + Send + 'a>>;

/// Factory for one isolated handler per accepted transport stream.
pub trait RawSyncHandler: Send + Sync + 'static {
    type StreamHandler: RawSyncStreamHandler;

    fn open_stream(&self, context: RawSyncStreamContext) -> Self::StreamHandler;
}

/// Ordered per-stream handler seam after exact-wire transport validation.
///
/// Calls are serialized in input order. An outcome may emit one ordinary
/// generated response and either continue or close the response stream cleanly.
/// The transport keeps only one response queued, so a slow peer backpressures
/// further inbound handling.
pub trait RawSyncStreamHandler: Send + 'static {
    fn handle(&mut self, message: ExactSyncMessage) -> RawSyncHandlerFuture<'_>;
}

/// One named EMP service that sends only `Synchronize` through the raw codec.
///
/// All other routes are delegated byte-for-byte to `fallback`, allowing the
/// existing generated `AppendEvents` adapter and this manual stream route to
/// share the one canonical gRPC service name.
pub struct CompositeEngramMemoryService<S, H> {
    fallback: S,
    handler: Arc<H>,
}

impl<S: Clone, H> Clone for CompositeEngramMemoryService<S, H> {
    fn clone(&self) -> Self {
        Self {
            fallback: self.fallback.clone(),
            handler: Arc::clone(&self.handler),
        }
    }
}

impl<S, H> CompositeEngramMemoryService<S, H> {
    #[must_use]
    pub fn new(fallback: S, handler: H) -> Self {
        Self {
            fallback,
            handler: Arc::new(handler),
        }
    }
}

impl<S, H> tonic::server::NamedService for CompositeEngramMemoryService<S, H>
where
    S: tonic::server::NamedService,
{
    const NAME: &'static str = S::NAME;
}

impl<S, H, B> Service<http::Request<B>> for CompositeEngramMemoryService<S, H>
where
    S: Service<http::Request<B>, Response = http::Response<tonic::body::Body>, Error = Infallible>
        + Clone
        + Send
        + 'static,
    S::Future: Send + 'static,
    H: RawSyncHandler,
    B: HttpBody + Send + 'static,
    B::Data: Send,
    B::Error: Into<StdError> + Send + 'static,
{
    type Response = http::Response<tonic::body::Body>;
    type Error = Infallible;
    type Future = BoxFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.fallback.poll_ready(context)
    }

    fn call(&mut self, request: http::Request<B>) -> Self::Future {
        if request.uri().path() != SYNCHRONIZE_PATH {
            let future = self.fallback.call(request);
            return Box::pin(future);
        }

        let method = RawSynchronizeMethod {
            handler: Arc::clone(&self.handler),
        };
        Box::pin(async move {
            let mut grpc = tonic::server::Grpc::new(ExactSyncCodec).apply_max_message_size_config(
                Some(MAX_SYNC_MESSAGE_BYTES),
                Some(MAX_SYNC_MESSAGE_BYTES),
            );
            Ok(grpc.streaming(method, request).await)
        })
    }
}

struct RawSynchronizeMethod<H> {
    handler: Arc<H>,
}

impl<H: RawSyncHandler> StreamingService<ExactSyncMessage> for RawSynchronizeMethod<H> {
    type Response = SyncMessage;
    type ResponseStream = ReceiverStream<Result<SyncMessage, Status>>;
    type Future = BoxFuture<Response<Self::ResponseStream>, Status>;

    fn call(&mut self, request: Request<Streaming<ExactSyncMessage>>) -> Self::Future {
        let handler = Arc::clone(&self.handler);
        Box::pin(async move {
            let (metadata, extensions, mut inbound) = request.into_parts();
            let context = RawSyncStreamContext {
                metadata,
                extensions,
                workload_authenticated: false,
            };
            let mut stream_handler = handler.open_stream(context);
            let (sender, receiver) = mpsc::channel(RESPONSE_CHANNEL_CAPACITY);
            tokio::spawn(async move {
                loop {
                    let message = match inbound.message().await {
                        Ok(Some(message)) => message,
                        Ok(None) => return,
                        Err(status) => {
                            let _ = sender.send(Err(status)).await;
                            return;
                        }
                    };
                    let (responses, close) = match stream_handler.handle(message).await {
                        Ok(RawSyncOutcome::Continue(response)) => {
                            (response.into_iter().collect::<Vec<_>>(), false)
                        }
                        Ok(RawSyncOutcome::Close(response)) => {
                            (response.into_iter().collect::<Vec<_>>(), true)
                        }
                        Ok(RawSyncOutcome::ContinueMany(responses)) => (responses, false),
                        Ok(RawSyncOutcome::CloseMany(responses)) => (responses, true),
                        Err(status) => {
                            let _ = sender.send(Err(status)).await;
                            return;
                        }
                    };
                    if responses.len() > MAX_RESPONSES_PER_INBOUND_MESSAGE {
                        let _ = sender
                            .send(Err(Status::internal(
                                "sync handler emitted too many responses",
                            )))
                            .await;
                        return;
                    }
                    for response in responses {
                        if sender.send(Ok(response)).await.is_err() {
                            return;
                        }
                    }
                    if close {
                        return;
                    }
                }
            });
            Ok(Response::new(ReceiverStream::new(receiver)))
        })
    }
}

#[derive(Clone, Copy)]
struct ExactSyncCodec;

impl Codec for ExactSyncCodec {
    type Encode = SyncMessage;
    type Decode = ExactSyncMessage;
    type Encoder = SyncMessageEncoder;
    type Decoder = ExactSyncMessageDecoder;

    fn encoder(&mut self) -> Self::Encoder {
        SyncMessageEncoder
    }

    fn decoder(&mut self) -> Self::Decoder {
        ExactSyncMessageDecoder
    }
}

struct SyncMessageEncoder;

impl Encoder for SyncMessageEncoder {
    type Item = SyncMessage;
    type Error = Status;

    fn encode(&mut self, item: Self::Item, destination: &mut EncodeBuf<'_>) -> Result<(), Status> {
        item.encode(destination)
            .map_err(|_| Status::internal("SyncMessage response encoding failed"))
    }

    fn buffer_settings(&self) -> BufferSettings {
        BufferSettings::default()
    }
}

struct ExactSyncMessageDecoder;

impl Decoder for ExactSyncMessageDecoder {
    type Item = ExactSyncMessage;
    type Error = Status;

    fn decode(&mut self, source: &mut DecodeBuf<'_>) -> Result<Option<Self::Item>, Status> {
        use prost::bytes::Buf as _;

        let exact = source.copy_to_bytes(source.remaining());
        ExactSyncMessage::decode(exact).map(Some)
    }

    fn buffer_settings(&self) -> BufferSettings {
        BufferSettings::default()
    }
}

fn scan_sync_message(message: &[u8]) -> Result<(u32, std::ops::Range<usize>), Status> {
    let mut cursor = WireCursor::new(message);
    let mut singular_fields = 0_u8;
    let mut body = None;
    while !cursor.is_empty() {
        let (field, wire_type) = cursor.key()?;
        match field {
            1 => scan_singular_bytes(&mut cursor, wire_type, &mut singular_fields, 1 << 0)?,
            2 => scan_singular_bytes(&mut cursor, wire_type, &mut singular_fields, 1 << 1)?,
            3..=24 => {
                require_length_delimited(wire_type)?;
                if body.is_some() {
                    return Err(Status::invalid_argument(
                        "SyncMessage contains multiple body fields",
                    ));
                }
                body = Some((field, cursor.length_delimited_range()?));
            }
            25 => scan_singular_bytes(&mut cursor, wire_type, &mut singular_fields, 1 << 2)?,
            26 => scan_singular_bytes(&mut cursor, wire_type, &mut singular_fields, 1 << 3)?,
            27 => scan_singular_bytes(&mut cursor, wire_type, &mut singular_fields, 1 << 4)?,
            _ => cursor.skip(field, wire_type, 0)?,
        }
    }
    body.ok_or_else(|| Status::invalid_argument("SyncMessage body is missing"))
}

fn scan_singular_bytes(
    cursor: &mut WireCursor<'_>,
    wire_type: u8,
    seen: &mut u8,
    mask: u8,
) -> Result<(), Status> {
    require_length_delimited(wire_type)?;
    if *seen & mask != 0 {
        return Err(Status::invalid_argument(
            "SyncMessage contains a duplicate singular field",
        ));
    }
    *seen |= mask;
    cursor.length_delimited_range()?;
    Ok(())
}

fn require_length_delimited(wire_type: u8) -> Result<(), Status> {
    if wire_type == 2 {
        Ok(())
    } else {
        Err(Status::invalid_argument(
            "SyncMessage protobuf is malformed",
        ))
    }
}

struct WireCursor<'a> {
    message: &'a [u8],
    position: usize,
}

impl<'a> WireCursor<'a> {
    const fn new(message: &'a [u8]) -> Self {
        Self {
            message,
            position: 0,
        }
    }

    fn is_empty(&self) -> bool {
        self.position == self.message.len()
    }

    fn key(&mut self) -> Result<(u32, u8), Status> {
        let key = self.varint()?;
        let field = u32::try_from(key >> 3)
            .ok()
            .filter(|field| (1..=(1 << 29) - 1).contains(field))
            .ok_or_else(malformed)?;
        let wire_type = u8::try_from(key & 7).map_err(|_| malformed())?;
        Ok((field, wire_type))
    }

    fn varint(&mut self) -> Result<u64, Status> {
        let mut value = 0_u64;
        for index in 0..10 {
            let byte = *self.message.get(self.position).ok_or_else(malformed)?;
            self.position += 1;
            if index == 9 && byte > 1 {
                return Err(malformed());
            }
            value |= u64::from(byte & 0x7f) << (index * 7);
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(malformed())
    }

    fn length_delimited_range(&mut self) -> Result<std::ops::Range<usize>, Status> {
        let length = usize::try_from(self.varint()?).map_err(|_| malformed())?;
        let start = self.position;
        let end = start.checked_add(length).ok_or_else(malformed)?;
        if end > self.message.len() {
            return Err(malformed());
        }
        self.position = end;
        Ok(start..end)
    }

    fn take(&mut self, length: usize) -> Result<(), Status> {
        let end = self.position.checked_add(length).ok_or_else(malformed)?;
        if end > self.message.len() {
            return Err(malformed());
        }
        self.position = end;
        Ok(())
    }

    fn skip(&mut self, field: u32, wire_type: u8, depth: usize) -> Result<(), Status> {
        match wire_type {
            0 => {
                self.varint()?;
            }
            1 => self.take(8)?,
            2 => {
                self.length_delimited_range()?;
            }
            3 => self.skip_group(field, depth + 1)?,
            5 => self.take(4)?,
            _ => return Err(malformed()),
        }
        Ok(())
    }

    fn skip_group(&mut self, expected_field: u32, depth: usize) -> Result<(), Status> {
        if depth > MAX_PROTOBUF_GROUP_DEPTH {
            return Err(malformed());
        }
        loop {
            let (field, wire_type) = self.key()?;
            if wire_type == 4 {
                return if field == expected_field {
                    Ok(())
                } else {
                    Err(malformed())
                };
            }
            self.skip(field, wire_type, depth)?;
        }
    }
}

fn malformed() -> Status {
    Status::invalid_argument("SyncMessage protobuf is malformed")
}
