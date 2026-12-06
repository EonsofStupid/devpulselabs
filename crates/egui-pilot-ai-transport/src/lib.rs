//! Bounded, nonblocking EguiPilotAI transport boundary.
//!
//! The UI/runtime sees only [`Transport`]. Platform adapters may use worker
//! threads or browser callbacks, but every call made from an egui pass is
//! nonblocking.

use egui_pilot_ai_protocol::{CommandEnvelope, ServerMessage, MAX_ENVELOPE_BYTES};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    Closed,
    Backpressure { capacity: usize },
    EnvelopeTooLarge { actual: usize, maximum: usize },
    Io(String),
    Protocol(String),
}

impl std::fmt::Display for TransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Closed => f.write_str("transport is closed"),
            Self::Backpressure { capacity } => {
                write!(f, "transport queue is full (capacity {capacity})")
            }
            Self::EnvelopeTooLarge { actual, maximum } => write!(
                f,
                "transport envelope is {actual} bytes; maximum is {maximum}"
            ),
            Self::Io(message) => write!(f, "transport I/O: {message}"),
            Self::Protocol(message) => write!(f, "transport protocol: {message}"),
        }
    }
}

impl std::error::Error for TransportError {}

/// Application-side endpoint. It receives client commands and emits server
/// messages. The trait intentionally has no `Send`, async, or native-I/O
/// bound.
pub trait Transport {
    fn try_receive(&mut self) -> Result<Option<CommandEnvelope>, TransportError>;
    fn try_send(&mut self, message: ServerMessage) -> Result<(), TransportError>;
    fn close(&mut self) -> Result<(), TransportError>;
    fn is_closed(&self) -> bool;
}

struct MemoryState {
    to_runtime: VecDeque<CommandEnvelope>,
    to_client: VecDeque<ServerMessage>,
    capacity: usize,
    closed: bool,
}

/// Runtime half of a deterministic in-memory transport pair.
pub struct InMemoryTransport {
    state: Rc<RefCell<MemoryState>>,
}

/// Client half used by runner and protocol conformance tests.
#[derive(Clone)]
pub struct InMemoryClient {
    state: Rc<RefCell<MemoryState>>,
}

pub fn in_memory_pair(capacity: usize) -> (InMemoryClient, InMemoryTransport) {
    let state = Rc::new(RefCell::new(MemoryState {
        to_runtime: VecDeque::new(),
        to_client: VecDeque::new(),
        capacity: capacity.max(1),
        closed: false,
    }));
    (
        InMemoryClient {
            state: Rc::clone(&state),
        },
        InMemoryTransport { state },
    )
}

impl InMemoryClient {
    pub fn try_send(&self, envelope: CommandEnvelope) -> Result<(), TransportError> {
        let mut state = self.state.borrow_mut();
        if state.closed {
            return Err(TransportError::Closed);
        }
        if state.to_runtime.len() >= state.capacity {
            return Err(TransportError::Backpressure {
                capacity: state.capacity,
            });
        }
        state.to_runtime.push_back(envelope);
        Ok(())
    }

    pub fn try_receive(&self) -> Result<Option<ServerMessage>, TransportError> {
        let mut state = self.state.borrow_mut();
        if state.closed && state.to_client.is_empty() {
            return Err(TransportError::Closed);
        }
        Ok(state.to_client.pop_front())
    }

    pub fn close(&self) {
        self.state.borrow_mut().closed = true;
    }
}

impl Transport for InMemoryTransport {
    fn try_receive(&mut self) -> Result<Option<CommandEnvelope>, TransportError> {
        let mut state = self.state.borrow_mut();
        if state.closed && state.to_runtime.is_empty() {
            return Err(TransportError::Closed);
        }
        Ok(state.to_runtime.pop_front())
    }

    fn try_send(&mut self, envelope: ServerMessage) -> Result<(), TransportError> {
        let mut state = self.state.borrow_mut();
        if state.closed {
            return Err(TransportError::Closed);
        }
        if state.to_client.len() >= state.capacity {
            return Err(TransportError::Backpressure {
                capacity: state.capacity,
            });
        }
        state.to_client.push_back(envelope);
        Ok(())
    }

    fn close(&mut self) -> Result<(), TransportError> {
        self.state.borrow_mut().closed = true;
        Ok(())
    }

    fn is_closed(&self) -> bool {
        self.state.borrow().closed
    }
}

/// Encode one length-prefixed JSON envelope. A fixed four-byte big-endian
/// length makes partial reads and payload limits unambiguous.
pub fn write_frame<W: std::io::Write, T: serde::Serialize>(
    writer: &mut W,
    value: &T,
) -> Result<(), TransportError> {
    let payload =
        serde_json::to_vec(value).map_err(|error| TransportError::Protocol(error.to_string()))?;
    if payload.len() > MAX_ENVELOPE_BYTES {
        return Err(TransportError::EnvelopeTooLarge {
            actual: payload.len(),
            maximum: MAX_ENVELOPE_BYTES,
        });
    }
    let length = u32::try_from(payload.len()).map_err(|_| TransportError::EnvelopeTooLarge {
        actual: payload.len(),
        maximum: MAX_ENVELOPE_BYTES,
    })?;
    writer
        .write_all(&length.to_be_bytes())
        .and_then(|()| writer.write_all(&payload))
        .and_then(|()| writer.flush())
        .map_err(|error| TransportError::Io(error.to_string()))
}

/// Decode one length-prefixed JSON envelope. Clean EOF before a new frame is
/// `Ok(None)`; EOF inside a frame is an I/O failure.
pub fn read_frame<R: std::io::Read, T: serde::de::DeserializeOwned>(
    reader: &mut R,
) -> Result<Option<T>, TransportError> {
    let mut prefix = [0u8; 4];
    match reader.read(&mut prefix[..1]) {
        Ok(0) => return Ok(None),
        Ok(1) => {}
        Ok(_) => unreachable!("one-byte prefix read returned more than one byte"),
        Err(error) => return Err(TransportError::Io(error.to_string())),
    }
    reader
        .read_exact(&mut prefix[1..])
        .map_err(|error| TransportError::Io(error.to_string()))?;
    let length = u32::from_be_bytes(prefix) as usize;
    if length > MAX_ENVELOPE_BYTES {
        return Err(TransportError::EnvelopeTooLarge {
            actual: length,
            maximum: MAX_ENVELOPE_BYTES,
        });
    }
    let mut payload = vec![0; length];
    reader
        .read_exact(&mut payload)
        .map_err(|error| TransportError::Io(error.to_string()))?;
    serde_json::from_slice(&payload)
        .map(Some)
        .map_err(|error| TransportError::Protocol(error.to_string()))
}

#[cfg(not(target_arch = "wasm32"))]
mod stdio {
    use super::{read_frame, write_frame, Transport, TransportError};
    use egui_pilot_ai_protocol::{CommandEnvelope, ServerMessage};
    use std::io::{Read, Write};
    use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};

    enum Outbound {
        Envelope(Box<ServerMessage>),
        Close,
    }

    /// Native framed transport. Reader and writer block only on dedicated
    /// worker threads; runtime calls interact with bounded channels.
    pub struct StdioTransport {
        inbound: Receiver<Result<CommandEnvelope, TransportError>>,
        outbound: SyncSender<Outbound>,
        capacity: usize,
        closed: bool,
    }

    impl StdioTransport {
        pub fn stdio(capacity: usize) -> Self {
            Self::from_io(std::io::stdin(), std::io::stdout(), capacity)
        }

        pub fn from_io<R, W>(mut reader: R, mut writer: W, capacity: usize) -> Self
        where
            R: Read + Send + 'static,
            W: Write + Send + 'static,
        {
            let capacity = capacity.max(1);
            let (inbound_tx, inbound) = mpsc::sync_channel(capacity);
            let (outbound, outbound_rx) = mpsc::sync_channel(capacity);

            std::thread::Builder::new()
                .name("eguipilotai-stdio-read".into())
                .spawn(move || loop {
                    match read_frame(&mut reader) {
                        Ok(Some(envelope)) => {
                            if inbound_tx.send(Ok(envelope)).is_err() {
                                break;
                            }
                        }
                        Ok(None) => break,
                        Err(error) => {
                            let _ = inbound_tx.send(Err(error));
                            break;
                        }
                    }
                })
                .expect("EguiPilotAI stdio reader thread");

            std::thread::Builder::new()
                .name("eguipilotai-stdio-write".into())
                .spawn(move || {
                    while let Ok(message) = outbound_rx.recv() {
                        match message {
                            Outbound::Envelope(envelope) => {
                                if write_frame(&mut writer, envelope.as_ref()).is_err() {
                                    break;
                                }
                            }
                            Outbound::Close => break,
                        }
                    }
                })
                .expect("EguiPilotAI stdio writer thread");

            Self {
                inbound,
                outbound,
                capacity,
                closed: false,
            }
        }
    }

    impl Transport for StdioTransport {
        fn try_receive(&mut self) -> Result<Option<CommandEnvelope>, TransportError> {
            if self.closed {
                return Err(TransportError::Closed);
            }
            match self.inbound.try_recv() {
                Ok(result) => result.map(Some),
                Err(TryRecvError::Empty) => Ok(None),
                Err(TryRecvError::Disconnected) => {
                    self.closed = true;
                    Err(TransportError::Closed)
                }
            }
        }

        fn try_send(&mut self, envelope: ServerMessage) -> Result<(), TransportError> {
            if self.closed {
                return Err(TransportError::Closed);
            }
            match self
                .outbound
                .try_send(Outbound::Envelope(Box::new(envelope)))
            {
                Ok(()) => Ok(()),
                Err(TrySendError::Full(_)) => Err(TransportError::Backpressure {
                    capacity: self.capacity,
                }),
                Err(TrySendError::Disconnected(_)) => {
                    self.closed = true;
                    Err(TransportError::Closed)
                }
            }
        }

        fn close(&mut self) -> Result<(), TransportError> {
            if !self.closed {
                let _ = self.outbound.try_send(Outbound::Close);
                self.closed = true;
            }
            Ok(())
        }

        fn is_closed(&self) -> bool {
            self.closed
        }
    }

    impl Drop for StdioTransport {
        fn drop(&mut self) {
            let _ = self.close();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use stdio::StdioTransport;

/// Runtime half of an in-process transport whose client lives on another
/// thread: the app's own agent seam drives the app through it (plan
/// `ai-drives-the-app` D1). Bounded both ways, nonblocking on the runtime
/// side, and `Send`, unlike the single-threaded [`InMemoryTransport`].
#[cfg(not(target_arch = "wasm32"))]
pub struct ChannelTransport {
    inbound: std::sync::mpsc::Receiver<CommandEnvelope>,
    outbound: std::sync::mpsc::SyncSender<ServerMessage>,
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    capacity: usize,
}

/// Client half of [`ChannelTransport`], for the thread that sends commands.
#[cfg(not(target_arch = "wasm32"))]
pub struct ChannelClient {
    outbound: std::sync::mpsc::SyncSender<CommandEnvelope>,
    inbound: std::sync::mpsc::Receiver<ServerMessage>,
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    capacity: usize,
}

/// A bounded in-process pair: the client sends commands, the runtime answers.
#[cfg(not(target_arch = "wasm32"))]
pub fn channel_pair(capacity: usize) -> (ChannelClient, ChannelTransport) {
    let capacity = capacity.max(1);
    let (to_runtime, from_client) = std::sync::mpsc::sync_channel(capacity);
    let (to_client, from_runtime) = std::sync::mpsc::sync_channel(capacity);
    let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    (
        ChannelClient {
            outbound: to_runtime,
            inbound: from_runtime,
            closed: std::sync::Arc::clone(&closed),
            capacity,
        },
        ChannelTransport {
            inbound: from_client,
            outbound: to_client,
            closed,
            capacity,
        },
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn send_bounded<T>(
    sender: &std::sync::mpsc::SyncSender<T>,
    value: T,
    capacity: usize,
) -> Result<(), TransportError> {
    use std::sync::mpsc::TrySendError;
    sender.try_send(value).map_err(|error| match error {
        TrySendError::Full(_) => TransportError::Backpressure { capacity },
        TrySendError::Disconnected(_) => TransportError::Closed,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn receive_now<T>(
    receiver: &std::sync::mpsc::Receiver<T>,
    closed: bool,
) -> Result<Option<T>, TransportError> {
    use std::sync::mpsc::TryRecvError;
    match receiver.try_recv() {
        Ok(value) => Ok(Some(value)),
        Err(TryRecvError::Empty) if closed => Err(TransportError::Closed),
        Err(TryRecvError::Empty) => Ok(None),
        Err(TryRecvError::Disconnected) => Err(TransportError::Closed),
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ChannelClient {
    pub fn try_send(&self, envelope: CommandEnvelope) -> Result<(), TransportError> {
        if self.closed.load(std::sync::atomic::Ordering::Acquire) {
            return Err(TransportError::Closed);
        }
        send_bounded(&self.outbound, envelope, self.capacity)
    }

    pub fn try_receive(&self) -> Result<Option<ServerMessage>, TransportError> {
        receive_now(
            &self.inbound,
            self.closed.load(std::sync::atomic::Ordering::Acquire),
        )
    }

    pub fn close(&self) {
        self.closed
            .store(true, std::sync::atomic::Ordering::Release);
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Transport for ChannelTransport {
    fn try_receive(&mut self) -> Result<Option<CommandEnvelope>, TransportError> {
        receive_now(
            &self.inbound,
            self.closed.load(std::sync::atomic::Ordering::Acquire),
        )
    }

    fn try_send(&mut self, message: ServerMessage) -> Result<(), TransportError> {
        if self.closed.load(std::sync::atomic::Ordering::Acquire) {
            return Err(TransportError::Closed);
        }
        send_bounded(&self.outbound, message, self.capacity)
    }

    fn close(&mut self) -> Result<(), TransportError> {
        self.closed
            .store(true, std::sync::atomic::Ordering::Release);
        Ok(())
    }

    fn is_closed(&self) -> bool {
        self.closed.load(std::sync::atomic::Ordering::Acquire)
    }
}

/// The transports a host attaches its one runtime to: stdio when a runner
/// launched it, the in-process channel when its own seam drives it.
#[cfg(not(target_arch = "wasm32"))]
pub enum HostTransport {
    Stdio(StdioTransport),
    Channel(ChannelTransport),
}

#[cfg(not(target_arch = "wasm32"))]
impl Transport for HostTransport {
    fn try_receive(&mut self) -> Result<Option<CommandEnvelope>, TransportError> {
        match self {
            Self::Stdio(transport) => transport.try_receive(),
            Self::Channel(transport) => transport.try_receive(),
        }
    }

    fn try_send(&mut self, message: ServerMessage) -> Result<(), TransportError> {
        match self {
            Self::Stdio(transport) => transport.try_send(message),
            Self::Channel(transport) => transport.try_send(message),
        }
    }

    fn close(&mut self) -> Result<(), TransportError> {
        match self {
            Self::Stdio(transport) => transport.close(),
            Self::Channel(transport) => transport.close(),
        }
    }

    fn is_closed(&self) -> bool {
        match self {
            Self::Stdio(transport) => transport.is_closed(),
            Self::Channel(transport) => transport.is_closed(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_pilot_ai_protocol::{
        ClientCommand, CommandEnvelope, CommandResult, RequestId, ResponseEnvelope,
        ResponseOutcome, ServerMessage, SessionId,
    };
    use std::io::Cursor;
    #[cfg(not(target_arch = "wasm32"))]
    use std::sync::{Arc, Mutex};
    #[cfg(not(target_arch = "wasm32"))]
    use std::time::{Duration, Instant};

    #[test]
    fn a_channel_pair_crosses_threads_bounded_and_closes_cleanly() {
        let (client, mut transport) = channel_pair(1);
        let envelope = |id: &str| CommandEnvelope {
            request_id: RequestId::new(id),
            session: SessionId::new("s"),
            command: ClientCommand::Status,
        };
        let sender = std::thread::spawn(move || {
            client.try_send(envelope("r1")).expect("first fits");
            assert_eq!(
                client.try_send(envelope("r2")),
                Err(TransportError::Backpressure { capacity: 1 })
            );
            client
        });
        let client = sender.join().expect("sender thread");
        assert_eq!(
            transport.try_receive().expect("open").map(|e| e.request_id),
            Some(RequestId::new("r1"))
        );
        assert_eq!(transport.try_receive().expect("open"), None);
        client.close();
        assert!(transport.is_closed());
        assert_eq!(transport.try_receive(), Err(TransportError::Closed));
        assert_eq!(client.try_send(envelope("r3")), Err(TransportError::Closed));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[derive(Clone, Default)]
    struct SharedWriter(Arc<Mutex<Vec<u8>>>);

    #[cfg(not(target_arch = "wasm32"))]
    impl std::io::Write for SharedWriter {
        fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .expect("shared writer")
                .extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn client(sequence: u64) -> CommandEnvelope {
        CommandEnvelope {
            request_id: RequestId::new(format!("request-{sequence}")),
            session: SessionId::new("test"),
            command: ClientCommand::Status,
        }
    }

    fn server(sequence: u64) -> ServerMessage {
        ServerMessage::response(ResponseEnvelope {
            request_id: RequestId::new(format!("request-{sequence}")),
            session: SessionId::new("test"),
            outcome: ResponseOutcome::Success {
                result: Box::new(CommandResult::Stopped),
            },
        })
    }

    #[test]
    fn in_memory_pair_is_bidirectional() {
        let (client_side, mut runtime) = in_memory_pair(2);
        client_side.try_send(client(1)).unwrap();
        assert_eq!(
            runtime.try_receive().unwrap().unwrap().request_id,
            RequestId::new("request-1")
        );
        runtime.try_send(server(2)).unwrap();
        let message = client_side.try_receive().unwrap().unwrap();
        assert!(matches!(
            message,
            ServerMessage::Response {
                envelope: ResponseEnvelope { request_id, .. }
            } if request_id == RequestId::new("request-2")
        ));
    }

    #[test]
    fn in_memory_pair_reports_backpressure() {
        let (client_side, _runtime) = in_memory_pair(1);
        client_side.try_send(client(1)).unwrap();
        assert_eq!(
            client_side.try_send(client(2)),
            Err(TransportError::Backpressure { capacity: 1 })
        );
    }

    #[test]
    fn framed_json_roundtrips() {
        let expected = client(42);
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &expected).unwrap();
        let decoded: CommandEnvelope = read_frame(&mut Cursor::new(bytes)).unwrap().unwrap();
        assert_eq!(decoded, expected);
    }

    #[test]
    fn oversized_prefix_is_rejected_before_allocation() {
        let bytes = ((MAX_ENVELOPE_BYTES as u32) + 1).to_be_bytes();
        let error = read_frame::<_, CommandEnvelope>(&mut Cursor::new(bytes)).unwrap_err();
        assert!(matches!(error, TransportError::EnvelopeTooLarge { .. }));
    }

    #[test]
    fn corrupt_and_truncated_frames_fail_closed() {
        let payload = b"{not-json}";
        let mut corrupt = Vec::from((payload.len() as u32).to_be_bytes());
        corrupt.extend_from_slice(payload);
        assert!(matches!(
            read_frame::<_, CommandEnvelope>(&mut Cursor::new(corrupt)),
            Err(TransportError::Protocol(_))
        ));

        assert!(matches!(
            read_frame::<_, CommandEnvelope>(&mut Cursor::new([0, 0])),
            Err(TransportError::Io(_))
        ));
        assert!(matches!(
            read_frame::<_, CommandEnvelope>(&mut Cursor::new([0, 0, 0, 4, b'{'])),
            Err(TransportError::Io(_))
        ));
    }

    #[test]
    fn in_memory_disconnect_is_explicit_after_queued_messages_drain() {
        let (client_side, mut runtime) = in_memory_pair(2);
        client_side.try_send(client(1)).unwrap();
        client_side.close();
        assert_eq!(runtime.try_receive().unwrap(), Some(client(1)));
        assert_eq!(runtime.try_receive(), Err(TransportError::Closed));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn stdio_adapter_conforms_to_nonblocking_envelope_contract() {
        let expected_client = client(7);
        let mut input = Vec::new();
        write_frame(&mut input, &expected_client).unwrap();
        let output = SharedWriter::default();
        let output_view = output.clone();
        let mut transport = StdioTransport::from_io(Cursor::new(input), output, 2);
        let deadline = Instant::now() + Duration::from_secs(2);
        let received = loop {
            match transport.try_receive() {
                Ok(Some(envelope)) => break envelope,
                Ok(None) if Instant::now() < deadline => std::thread::yield_now(),
                result => panic!("stdio inbound did not settle: {result:?}"),
            }
        };
        assert_eq!(received, expected_client);

        let expected_server = server(8);
        transport.try_send(expected_server.clone()).unwrap();
        let output_bytes = loop {
            let bytes = output_view.0.lock().expect("shared writer").clone();
            if bytes.len() >= 4 {
                let length = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
                if bytes.len() >= 4 + length {
                    break bytes;
                }
            }
            assert!(Instant::now() < deadline, "stdio outbound did not settle");
            std::thread::yield_now();
        };
        let decoded: ServerMessage = read_frame(&mut Cursor::new(output_bytes)).unwrap().unwrap();
        assert_eq!(decoded, expected_server);
        transport.close().unwrap();
    }
}
