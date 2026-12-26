//! # plato-ship-protocol
//!
//! Ship Interconnection Protocol — 6-layer trait definitions for the Plato network stack.
//!
//! Layers (bottom to top):
//! 1. [`HarborLayer`]  — direct addressing, peer discovery
//! 2. [`TidePoolLayer`] — async message routing, buffering
//! 3. [`CurrentLayer`]  — cross-runtime transport (git-based i2i)
//! 4. [`ChannelLayer`]  — simulation ↔ live channel bridging
//! 5. [`BeaconLayer`]   — event signaling, observation, trust score emission
//! 6. [`ReefLayer`]     — persistence, state handoff, belief serialization

// ─── Layer 1: Harbor ─────────────────────────────────────────────────────────

/// Direct addressing and peer discovery.
///
/// Implements `L1 Harbor → plato-address` (identity, exits, path resolution).
///
/// # Examples
///
/// ```rust
/// use plato_ship_protocol::HarborLayer;
///
/// struct MockHarbor { peers: Vec<Vec<u8>> }
///
/// impl HarborLayer for MockHarbor {
///     fn resolve_peer(&self, address: &[u8]) -> Option<Vec<u8>> {
///         self.peers.iter().find(|p| p.as_slice() == address).cloned()
///     }
///     fn register_peer(&mut self, address: &[u8], _meta: &[u8]) -> bool {
///         self.peers.push(address.to_vec());
///         true
///     }
///     fn list_peers(&self) -> Vec<Vec<u8>> { self.peers.clone() }
/// }
///
/// let mut h = MockHarbor { peers: vec![] };
/// assert!(h.register_peer(b"ship-1", b"{}"));
/// assert_eq!(h.resolve_peer(b"ship-1"), Some(b"ship-1".to_vec()));
/// assert_eq!(h.list_peers().len(), 1);
/// ```
pub trait HarborLayer {
    /// Resolve a peer's routing descriptor by address. Returns `None` if unknown.
    fn resolve_peer(&self, address: &[u8]) -> Option<Vec<u8>>;

    /// Register a peer with associated metadata. Returns `true` on success.
    fn register_peer(&mut self, address: &[u8], meta: &[u8]) -> bool;

    /// List all currently known peer addresses.
    fn list_peers(&self) -> Vec<Vec<u8>>;
}

// ─── Layer 2: Tide Pool ───────────────────────────────────────────────────────

/// Async message routing and buffering.
///
/// Implements `L2 TidePool → plato-relay` (trust-weighted BFS routing, spore probes).
///
/// # Examples
///
/// ```rust
/// use plato_ship_protocol::TidePoolLayer;
///
/// struct MockTidePool { buf: std::collections::VecDeque<Vec<u8>> }
///
/// impl TidePoolLayer for MockTidePool {
///     fn enqueue(&mut self, msg: &[u8]) -> bool {
///         self.buf.push_back(msg.to_vec());
///         true
///     }
///     fn dequeue(&mut self) -> Option<Vec<u8>> { self.buf.pop_front() }
///     fn buffer_len(&self) -> usize { self.buf.len() }
/// }
///
/// let mut tp = MockTidePool { buf: std::collections::VecDeque::new() };
/// assert!(tp.enqueue(b"hello"));
/// assert_eq!(tp.buffer_len(), 1);
/// assert_eq!(tp.dequeue(), Some(b"hello".to_vec()));
/// ```
pub trait TidePoolLayer {
    /// Enqueue a message for routing. Returns `true` if accepted into the buffer.
    fn enqueue(&mut self, msg: &[u8]) -> bool;

    /// Dequeue the next routed message. Returns `None` if the buffer is empty.
    fn dequeue(&mut self) -> Option<Vec<u8>>;

    /// Number of messages currently buffered.
    fn buffer_len(&self) -> usize;
}

// ─── Layer 3: Current ────────────────────────────────────────────────────────

/// Cross-runtime transport (git-based i2i).
///
/// Implements `L3 Current → plato-bridge / plato-hooks` (git-based inter-instance transport).
///
/// # Examples
///
/// ```rust
/// use plato_ship_protocol::CurrentLayer;
///
/// struct MockCurrent;
///
/// impl CurrentLayer for MockCurrent {
///     fn export(&self, msg: &[u8]) -> Vec<u8> {
///         let mut out = b"git:".to_vec();
///         out.extend_from_slice(msg);
///         out
///     }
///     fn import(&self, data: &[u8]) -> Option<Vec<u8>> {
///         data.strip_prefix(b"git:").map(|b| b.to_vec())
///     }
///     fn transport_id(&self) -> String { "git-i2i-mock".to_string() }
/// }
///
/// let c = MockCurrent;
/// let exported = c.export(b"payload");
/// assert_eq!(c.import(&exported), Some(b"payload".to_vec()));
/// ```
pub trait CurrentLayer {
    /// Serialize and frame a message for cross-runtime export.
    fn export(&self, msg: &[u8]) -> Vec<u8>;

    /// Deserialize and unframe an incoming cross-runtime message.
    /// Returns `None` if the frame is malformed.
    fn import(&self, data: &[u8]) -> Option<Vec<u8>>;

    /// A stable identifier for this transport implementation.
    fn transport_id(&self) -> String;
}

// ─── Layer 4: Channel ────────────────────────────────────────────────────────

/// Simulation ↔ live channel bridging.
///
/// Implements `L4 Channel → plato-sim-bridge`.
///
/// # Examples
///
/// ```rust
/// use plato_ship_protocol::ChannelLayer;
///
/// struct MockChannel { live: bool }
///
/// impl ChannelLayer for MockChannel {
///     fn bridge_send(&mut self, _channel: u8, _msg: &[u8]) -> bool { self.live }
///     fn bridge_recv(&mut self, _channel: u8) -> Option<Vec<u8>> {
///         if self.live { Some(b"ack".to_vec()) } else { None }
///     }
///     fn is_live(&self) -> bool { self.live }
/// }
///
/// let mut ch = MockChannel { live: true };
/// assert!(ch.is_live());
/// assert!(ch.bridge_send(0, b"ping"));
/// assert_eq!(ch.bridge_recv(0), Some(b"ack".to_vec()));
/// ```
pub trait ChannelLayer {
    /// Send a message on the given channel id. Returns `true` if delivered.
    fn bridge_send(&mut self, channel: u8, msg: &[u8]) -> bool;

    /// Receive a message from the given channel. Returns `None` if nothing waiting.
    fn bridge_recv(&mut self, channel: u8) -> Option<Vec<u8>>;

    /// Whether this channel is operating in live (vs. simulation) mode.
    fn is_live(&self) -> bool;
}

// ─── Layer 5: Beacon ─────────────────────────────────────────────────────────

/// Event signaling, observation, and trust score emission.
///
/// Implements `L5 Beacon → cuda-trust` (trust score events, observation).
///
/// # Examples
///
/// ```rust
/// use plato_ship_protocol::BeaconLayer;
///
/// struct MockBeacon { score: f32, last: Option<Vec<u8>> }
///
/// impl BeaconLayer for MockBeacon {
///     fn emit_event(&mut self, event: &[u8]) -> bool {
///         self.last = Some(event.to_vec());
///         true
///     }
///     fn observe(&self) -> Option<Vec<u8>> { self.last.clone() }
///     fn trust_score(&self) -> f32 { self.score }
/// }
///
/// let mut b = MockBeacon { score: 0.9, last: None };
/// assert!(b.emit_event(b"connected"));
/// assert_eq!(b.observe(), Some(b"connected".to_vec()));
/// assert!((b.trust_score() - 0.9).abs() < f32::EPSILON);
/// ```
pub trait BeaconLayer {
    /// Emit a protocol event. Returns `true` if observers were notified.
    fn emit_event(&mut self, event: &[u8]) -> bool;

    /// Observe the most recent event. Returns `None` if no events have been emitted.
    fn observe(&self) -> Option<Vec<u8>>;

    /// Current trust score for this node, in `[0.0, 1.0]`.
    fn trust_score(&self) -> f32;
}

// ─── Layer 6: Reef ───────────────────────────────────────────────────────────

/// Persistence, state handoff, and belief serialization.
///
/// Implements `L6 Reef → plato-afterlife` (ghost tile persistence, state handoff).
///
/// # Examples
///
/// ```rust
/// use plato_ship_protocol::ReefLayer;
///
/// struct MockReef { store: std::collections::HashMap<Vec<u8>, Vec<u8>> }
///
/// impl ReefLayer for MockReef {
///     fn persist(&mut self, key: &[u8], state: &[u8]) -> bool {
///         self.store.insert(key.to_vec(), state.to_vec());
///         true
///     }
///     fn restore(&self, key: &[u8]) -> Option<Vec<u8>> {
///         self.store.get(key).cloned()
///     }
///     fn handoff(&mut self, _state: &[u8]) -> bool { true }
/// }
///
/// let mut r = MockReef { store: std::collections::HashMap::new() };
/// assert!(r.persist(b"ghost-1", b"belief-state"));
/// assert_eq!(r.restore(b"ghost-1"), Some(b"belief-state".to_vec()));
/// ```
pub trait ReefLayer {
    /// Persist state under the given key. Returns `true` on success.
    fn persist(&mut self, key: &[u8], state: &[u8]) -> bool;

    /// Restore state by key. Returns `None` if not found.
    fn restore(&self, key: &[u8]) -> Option<Vec<u8>>;

    /// Hand off serialized state to the next runtime instance.
    /// Returns `true` if the handoff was accepted.
    fn handoff(&mut self, state: &[u8]) -> bool;
}

// ─── ShipStack ───────────────────────────────────────────────────────────────

/// A composed stack of all 6 Ship Interconnection Protocol layers.
///
/// `send` routes a message through layers 1 → 6 (bottom-up).
/// `receive` routes incoming data through layers 6 → 1 (top-down).
pub struct ShipStack {
    pub harbor: Box<dyn HarborLayer>,
    pub tide_pool: Box<dyn TidePoolLayer>,
    pub current: Box<dyn CurrentLayer>,
    pub channel: Box<dyn ChannelLayer>,
    pub beacon: Box<dyn BeaconLayer>,
    pub reef: Box<dyn ReefLayer>,
}

impl ShipStack {
    /// Route a message outbound through all 6 layers (L1 → L6).
    ///
    /// Each layer may transform the payload; the final bytes are returned.
    pub fn send(&mut self, msg: &[u8]) -> Vec<u8> {
        // L1 Harbor: register the message origin
        self.harbor.register_peer(msg, b"outbound");
        // L2 TidePool: buffer for routing
        self.tide_pool.enqueue(msg);
        let buffered = self.tide_pool.dequeue().unwrap_or_else(|| msg.to_vec());
        // L3 Current: frame for cross-runtime transport
        let framed = self.current.export(&buffered);
        // L4 Channel: bridge to live channel 0
        self.channel.bridge_send(0, &framed);
        // L5 Beacon: emit send event
        self.beacon.emit_event(b"send");
        // L6 Reef: persist outbound state
        self.reef.persist(b"last-send", &framed);
        framed
    }

    /// Route incoming data inbound through all 6 layers (L6 → L1).
    ///
    /// Each layer may transform the payload; the final bytes are returned.
    pub fn receive(&mut self, data: &[u8]) -> Vec<u8> {
        // L6 Reef: restore / record inbound
        self.reef.persist(b"last-recv", data);
        // L5 Beacon: emit receive event
        self.beacon.emit_event(b"recv");
        // L4 Channel: receive from live channel 0
        let from_channel = self.channel.bridge_recv(0).unwrap_or_else(|| data.to_vec());
        // L3 Current: unframe cross-runtime payload
        let unframed = self
            .current
            .import(&from_channel)
            .unwrap_or_else(|| from_channel.clone());
        // L2 TidePool: buffer then drain
        self.tide_pool.enqueue(&unframed);
        let routed = self.tide_pool.dequeue().unwrap_or_else(|| unframed.clone());
        // L1 Harbor: register inbound peer
        self.harbor.register_peer(&routed, b"inbound");
        routed
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, VecDeque};

    // ── Mock implementations ──────────────────────────────────────────────────

    struct MockHarbor {
        peers: Vec<Vec<u8>>,
    }
    impl HarborLayer for MockHarbor {
        fn resolve_peer(&self, address: &[u8]) -> Option<Vec<u8>> {
            self.peers.iter().find(|p| p.as_slice() == address).cloned()
        }
        fn register_peer(&mut self, address: &[u8], _meta: &[u8]) -> bool {
            self.peers.push(address.to_vec());
            true
        }
        fn list_peers(&self) -> Vec<Vec<u8>> {
            self.peers.clone()
        }
    }

    struct MockTidePool {
        buf: VecDeque<Vec<u8>>,
    }
    impl TidePoolLayer for MockTidePool {
        fn enqueue(&mut self, msg: &[u8]) -> bool {
            self.buf.push_back(msg.to_vec());
            true
        }
        fn dequeue(&mut self) -> Option<Vec<u8>> {
            self.buf.pop_front()
        }
        fn buffer_len(&self) -> usize {
            self.buf.len()
        }
    }

    struct MockCurrent;
    impl CurrentLayer for MockCurrent {
        fn export(&self, msg: &[u8]) -> Vec<u8> {
            let mut out = b"git:".to_vec();
            out.extend_from_slice(msg);
            out
        }
        fn import(&self, data: &[u8]) -> Option<Vec<u8>> {
            data.strip_prefix(b"git:").map(|b| b.to_vec())
        }
        fn transport_id(&self) -> String {
            "git-i2i-mock".to_string()
        }
    }

    struct MockChannel {
        live: bool,
        inbox: Option<Vec<u8>>,
    }
    impl ChannelLayer for MockChannel {
        fn bridge_send(&mut self, _channel: u8, msg: &[u8]) -> bool {
            self.inbox = Some(msg.to_vec());
            true
        }
        fn bridge_recv(&mut self, _channel: u8) -> Option<Vec<u8>> {
            self.inbox.take()
        }
        fn is_live(&self) -> bool {
            self.live
        }
    }

    struct MockBeacon {
        score: f32,
        last: Option<Vec<u8>>,
    }
    impl BeaconLayer for MockBeacon {
        fn emit_event(&mut self, event: &[u8]) -> bool {
            self.last = Some(event.to_vec());
            true
        }
        fn observe(&self) -> Option<Vec<u8>> {
            self.last.clone()
        }
        fn trust_score(&self) -> f32 {
            self.score
        }
    }

    struct MockReef {
        store: HashMap<Vec<u8>, Vec<u8>>,
    }
    impl ReefLayer for MockReef {
        fn persist(&mut self, key: &[u8], state: &[u8]) -> bool {
            self.store.insert(key.to_vec(), state.to_vec());
            true
        }
        fn restore(&self, key: &[u8]) -> Option<Vec<u8>> {
            self.store.get(key).cloned()
        }
        fn handoff(&mut self, _state: &[u8]) -> bool {
            true
        }
    }

    fn make_stack() -> ShipStack {
        ShipStack {
            harbor: Box::new(MockHarbor { peers: vec![] }),
            tide_pool: Box::new(MockTidePool {
                buf: VecDeque::new(),
            }),
            current: Box::new(MockCurrent),
            channel: Box::new(MockChannel {
                live: true,
                inbox: None,
            }),
            beacon: Box::new(MockBeacon {
                score: 1.0,
                last: None,
            }),
            reef: Box::new(MockReef {
                store: HashMap::new(),
            }),
        }
    }

    // ── Integration tests ─────────────────────────────────────────────────────

    #[test]
    fn test_ship_stack_construction() {
        let stack = make_stack();
        assert!(stack.channel.is_live());
        assert_eq!(stack.current.transport_id(), "git-i2i-mock");
        assert_eq!(stack.beacon.trust_score(), 1.0);
    }

    #[test]
    fn test_message_roundtrip() {
        let mut stack = make_stack();
        let original = b"hello plato";

        // send frames the message through all layers
        let sent = stack.send(original);
        assert_eq!(sent, b"git:hello plato");

        // receive unframes back to original
        // MockChannel.bridge_recv will return the framed bytes placed by send's bridge_send
        // But send already called bridge_recv is None after that.
        // So we simulate a fresh inbound by injecting the framed bytes directly.
        let received = stack.receive(&sent);
        assert_eq!(received, original.as_ref());
    }

    // ── Harbor layer tests ─────────────────────────────────────────────────────

    #[test]
    fn test_harbor_register_and_resolve() {
        let mut harbor = MockHarbor { peers: vec![] };
        assert!(harbor.register_peer(b"ship-a", b"{}"));
        assert_eq!(harbor.resolve_peer(b"ship-a"), Some(b"ship-a".to_vec()));
        assert_eq!(harbor.resolve_peer(b"ship-b"), None);
    }

    #[test]
    fn test_harbor_list_peers_empty() {
        let harbor = MockHarbor { peers: vec![] };
        assert!(harbor.list_peers().is_empty());
    }

    #[test]
    fn test_harbor_list_peers_multiple() {
        let mut harbor = MockHarbor { peers: vec![] };
        harbor.register_peer(b"a", b"");
        harbor.register_peer(b"b", b"");
        harbor.register_peer(b"c", b"");
        assert_eq!(harbor.list_peers().len(), 3);
    }

    #[test]
    fn test_harbor_register_duplicate() {
        let mut harbor = MockHarbor { peers: vec![] };
        harbor.register_peer(b"ship-x", b"");
        harbor.register_peer(b"ship-x", b"");
        assert_eq!(harbor.list_peers().len(), 2);
    }

    #[test]
    fn test_harbor_resolve_after_multiple_registrations() {
        let mut harbor = MockHarbor { peers: vec![] };
        harbor.register_peer(b"peer-1", b"meta-1");
        harbor.register_peer(b"peer-2", b"meta-2");
        harbor.register_peer(b"peer-3", b"meta-3");
        assert!(harbor.resolve_peer(b"peer-2").is_some());
        assert!(harbor.resolve_peer(b"peer-4").is_none());
    }

    #[test]
    fn test_harbor_empty_address() {
        let mut harbor = MockHarbor { peers: vec![] };
        harbor.register_peer(b"", b"empty-addr");
        assert_eq!(harbor.resolve_peer(b""), Some(b"".to_vec()));
    }

    #[test]
    fn test_harbor_large_meta() {
        let mut harbor = MockHarbor { peers: vec![] };
        let large_meta = vec![0u8; 1024];
        harbor.register_peer(b"big", &large_meta);
        assert_eq!(harbor.list_peers().len(), 1);
    }

    // ── TidePool layer tests ──────────────────────────────────────────────────

    #[test]
    fn test_tide_pool_fifo_ordering() {
        let mut pool = MockTidePool {
            buf: VecDeque::new(),
        };
        pool.enqueue(b"first");
        pool.enqueue(b"second");
        pool.enqueue(b"third");
        assert_eq!(pool.dequeue(), Some(b"first".to_vec()));
        assert_eq!(pool.dequeue(), Some(b"second".to_vec()));
        assert_eq!(pool.dequeue(), Some(b"third".to_vec()));
    }

    #[test]
    fn test_tide_pool_empty_dequeue() {
        let mut pool = MockTidePool {
            buf: VecDeque::new(),
        };
        assert_eq!(pool.dequeue(), None);
    }

    #[test]
    fn test_tide_pool_buffer_len_tracking() {
        let mut pool = MockTidePool {
            buf: VecDeque::new(),
        };
        assert_eq!(pool.buffer_len(), 0);
        pool.enqueue(b"a");
        assert_eq!(pool.buffer_len(), 1);
        pool.enqueue(b"b");
        assert_eq!(pool.buffer_len(), 2);
        pool.dequeue();
        assert_eq!(pool.buffer_len(), 1);
    }

    #[test]
    fn test_tide_pool_enqueue_returns_true() {
        let mut pool = MockTidePool {
            buf: VecDeque::new(),
        };
        assert!(pool.enqueue(b"data"));
    }

    #[test]
    fn test_tide_pool_empty_message() {
        let mut pool = MockTidePool {
            buf: VecDeque::new(),
        };
        pool.enqueue(b"");
        assert_eq!(pool.buffer_len(), 1);
        assert_eq!(pool.dequeue(), Some(b"".to_vec()));
    }

    #[test]
    fn test_tide_pool_large_message() {
        let mut pool = MockTidePool {
            buf: VecDeque::new(),
        };
        let large = vec![0xABu8; 4096];
        pool.enqueue(&large);
        let result = pool.dequeue();
        assert_eq!(result, Some(large));
    }

    // ── Current layer tests ───────────────────────────────────────────────────

    #[test]
    fn test_current_export_import_roundtrip() {
        let current = MockCurrent;
        let exported = current.export(b"payload");
        assert_eq!(current.import(&exported), Some(b"payload".to_vec()));
    }

    #[test]
    fn test_current_export_adds_prefix() {
        let current = MockCurrent;
        let exported = current.export(b"data");
        assert!(exported.starts_with(b"git:"));
    }

    #[test]
    fn test_current_import_rejects_bad_prefix() {
        let current = MockCurrent;
        assert_eq!(current.import(b"not-git:data"), None);
    }

    #[test]
    fn test_current_import_empty_after_prefix() {
        let current = MockCurrent;
        assert_eq!(current.import(b"git:"), Some(b"".to_vec()));
    }

    #[test]
    fn test_current_transport_id_stable() {
        let current = MockCurrent;
        let id1 = current.transport_id();
        let id2 = current.transport_id();
        assert_eq!(id1, id2);
    }

    #[test]
    fn test_current_export_empty_message() {
        let current = MockCurrent;
        let exported = current.export(b"");
        assert_eq!(exported, b"git:");
        assert_eq!(current.import(&exported), Some(b"".to_vec()));
    }

    #[test]
    fn test_current_export_binary_data() {
        let current = MockCurrent;
        let binary: Vec<u8> = vec![0x00, 0xFF, 0xAB, 0xCD];
        let exported = current.export(&binary);
        assert_eq!(current.import(&exported), Some(binary));
    }

    // ── Channel layer tests ───────────────────────────────────────────────────

    #[test]
    fn test_channel_live_mode() {
        let ch = MockChannel {
            live: true,
            inbox: None,
        };
        assert!(ch.is_live());
    }

    #[test]
    fn test_channel_simulation_mode() {
        let ch = MockChannel {
            live: false,
            inbox: None,
        };
        assert!(!ch.is_live());
    }

    #[test]
    fn test_channel_send_when_live() {
        let mut ch = MockChannel {
            live: true,
            inbox: None,
        };
        assert!(ch.bridge_send(0, b"data"));
    }

    #[test]
    fn test_channel_send_when_not_live() {
        // MockChannel's bridge_send always stores and returns true
        // The live flag only affects is_live() and the doctest mock
        let mut ch = MockChannel {
            live: false,
            inbox: None,
        };
        assert!(ch.bridge_send(0, b"data"));
        assert!(!ch.is_live());
        // Data still stored
        assert_eq!(ch.bridge_recv(0), Some(b"data".to_vec()));
    }

    #[test]
    fn test_channel_recv_returns_sent_data() {
        let mut ch = MockChannel {
            live: true,
            inbox: None,
        };
        ch.bridge_send(0, b"test-payload");
        assert_eq!(ch.bridge_recv(0), Some(b"test-payload".to_vec()));
    }

    #[test]
    fn test_channel_recv_empty_returns_none() {
        let mut ch = MockChannel {
            live: true,
            inbox: None,
        };
        assert_eq!(ch.bridge_recv(0), None);
    }

    #[test]
    fn test_channel_recv_consumes_inbox() {
        let mut ch = MockChannel {
            live: true,
            inbox: None,
        };
        ch.bridge_send(0, b"once");
        let first = ch.bridge_recv(0);
        let second = ch.bridge_recv(0);
        assert!(first.is_some());
        assert!(second.is_none());
    }

    #[test]
    fn test_channel_different_channel_ids() {
        let mut ch = MockChannel {
            live: true,
            inbox: None,
        };
        ch.bridge_send(1, b"channel-1");
        ch.bridge_send(2, b"channel-2");
        let result = ch.bridge_recv(0);
        assert!(result.is_some());
    }

    // ── Beacon layer tests ────────────────────────────────────────────────────

    #[test]
    fn test_beacon_emit_and_observe() {
        let mut beacon = MockBeacon {
            score: 0.8,
            last: None,
        };
        beacon.emit_event(b"signal");
        assert_eq!(beacon.observe(), Some(b"signal".to_vec()));
    }

    #[test]
    fn test_beacon_observe_no_events() {
        let beacon = MockBeacon {
            score: 1.0,
            last: None,
        };
        assert_eq!(beacon.observe(), None);
    }

    #[test]
    fn test_beacon_observe_after_multiple_emits() {
        let mut beacon = MockBeacon {
            score: 0.5,
            last: None,
        };
        beacon.emit_event(b"first");
        beacon.emit_event(b"second");
        beacon.emit_event(b"third");
        assert_eq!(beacon.observe(), Some(b"third".to_vec()));
    }

    #[test]
    fn test_beacon_trust_score_values() {
        let b0 = MockBeacon {
            score: 0.0,
            last: None,
        };
        assert_eq!(b0.trust_score(), 0.0);
        let b5 = MockBeacon {
            score: 0.5,
            last: None,
        };
        assert!((b5.trust_score() - 0.5).abs() < f32::EPSILON);
        let b1 = MockBeacon {
            score: 1.0,
            last: None,
        };
        assert!((b1.trust_score() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn test_beacon_emit_returns_true() {
        let mut beacon = MockBeacon {
            score: 1.0,
            last: None,
        };
        assert!(beacon.emit_event(b"event"));
    }

    #[test]
    fn test_beacon_emit_empty_event() {
        let mut beacon = MockBeacon {
            score: 1.0,
            last: None,
        };
        beacon.emit_event(b"");
        assert_eq!(beacon.observe(), Some(b"".to_vec()));
    }

    #[test]
    fn test_beacon_emit_large_event() {
        let mut beacon = MockBeacon {
            score: 1.0,
            last: None,
        };
        let large = vec![0x42u8; 2048];
        beacon.emit_event(&large);
        assert_eq!(beacon.observe(), Some(large));
    }

    // ── Reef layer tests ──────────────────────────────────────────────────────

    #[test]
    fn test_reef_persist_and_restore() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        reef.persist(b"key-1", b"value-1");
        assert_eq!(reef.restore(b"key-1"), Some(b"value-1".to_vec()));
    }

    #[test]
    fn test_reef_restore_missing_key() {
        let reef = MockReef {
            store: HashMap::new(),
        };
        assert_eq!(reef.restore(b"nonexistent"), None);
    }

    #[test]
    fn test_reef_persist_overwrites() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        reef.persist(b"key", b"v1");
        reef.persist(b"key", b"v2");
        assert_eq!(reef.restore(b"key"), Some(b"v2".to_vec()));
    }

    #[test]
    fn test_reef_persist_returns_true() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        assert!(reef.persist(b"k", b"v"));
    }

    #[test]
    fn test_reef_handoff_returns_true() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        assert!(reef.handoff(b"state-data"));
    }

    #[test]
    fn test_reef_multiple_keys() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        reef.persist(b"a", b"1");
        reef.persist(b"b", b"2");
        reef.persist(b"c", b"3");
        assert_eq!(reef.restore(b"a"), Some(b"1".to_vec()));
        assert_eq!(reef.restore(b"b"), Some(b"2".to_vec()));
        assert_eq!(reef.restore(b"c"), Some(b"3".to_vec()));
    }

    #[test]
    fn test_reef_empty_key() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        reef.persist(b"", b"empty-key-value");
        assert_eq!(reef.restore(b""), Some(b"empty-key-value".to_vec()));
    }

    #[test]
    fn test_reef_empty_value() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        reef.persist(b"key", b"");
        assert_eq!(reef.restore(b"key"), Some(b"".to_vec()));
    }

    #[test]
    fn test_reef_large_state() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        let large_state = vec![0xDEu8; 8192];
        reef.persist(b"large", &large_state);
        assert_eq!(reef.restore(b"large"), Some(large_state));
    }

    #[test]
    fn test_reef_persist_many_then_restore_all() {
        let mut reef = MockReef {
            store: HashMap::new(),
        };
        for i in 0..50 {
            let key = format!("key-{}", i);
            let val = format!("val-{}", i);
            reef.persist(key.as_bytes(), val.as_bytes());
        }
        for i in 0..50 {
            let key = format!("key-{}", i);
            let val = format!("val-{}", i);
            assert_eq!(reef.restore(key.as_bytes()), Some(val.into_bytes()));
        }
    }

    // ── ShipStack send/receive tests ──────────────────────────────────────────

    #[test]
    fn test_send_frames_with_git_prefix() {
        let mut stack = make_stack();
        let result = stack.send(b"payload");
        assert!(result.starts_with(b"git:"));
        assert!(result.ends_with(b"payload"));
    }

    #[test]
    fn test_send_empty_message() {
        let mut stack = make_stack();
        let result = stack.send(b"");
        assert_eq!(result, b"git:");
    }

    #[test]
    fn test_receive_empty_message() {
        let mut stack = make_stack();
        let result = stack.receive(b"git:");
        assert_eq!(result, b"");
    }

    #[test]
    fn test_send_large_message_through_stack() {
        let mut stack = make_stack();
        let large = vec![0x55u8; 4096];
        let result = stack.send(&large);
        assert!(result.starts_with(b"git:"));
        assert_eq!(result.len(), 4 + large.len());
    }

    #[test]
    fn test_multiple_sends() {
        let mut stack = make_stack();
        let r1 = stack.send(b"msg1");
        let r2 = stack.send(b"msg2");
        let r3 = stack.send(b"msg3");
        assert_eq!(r1, b"git:msg1");
        assert_eq!(r2, b"git:msg2");
        assert_eq!(r3, b"git:msg3");
    }

    #[test]
    fn test_send_binary_data() {
        let mut stack = make_stack();
        let binary = vec![0x00, 0xFF, 0xFE, 0x01];
        let result = stack.send(&binary);
        assert!(result.starts_with(b"git:"));
    }

    #[test]
    fn test_receive_unframes_correctly() {
        let mut stack = make_stack();
        let framed = b"git:incoming-data";
        let result = stack.receive(framed);
        assert_eq!(result, b"incoming-data");
    }

    #[test]
    fn test_receive_non_prefixed_data_fallbacks() {
        let mut stack = make_stack();
        let result = stack.receive(b"raw-data");
        assert_eq!(result, b"raw-data");
    }

    #[test]
    fn test_full_stack_with_low_trust_score() {
        let mut stack = ShipStack {
            harbor: Box::new(MockHarbor { peers: vec![] }),
            tide_pool: Box::new(MockTidePool {
                buf: VecDeque::new(),
            }),
            current: Box::new(MockCurrent),
            channel: Box::new(MockChannel {
                live: true,
                inbox: None,
            }),
            beacon: Box::new(MockBeacon {
                score: 0.1,
                last: None,
            }),
            reef: Box::new(MockReef {
                store: HashMap::new(),
            }),
        };
        let result = stack.send(b"low-trust-test");
        assert_eq!(result, b"git:low-trust-test");
    }

    #[test]
    fn test_full_stack_with_zero_trust_score() {
        let mut stack = ShipStack {
            harbor: Box::new(MockHarbor { peers: vec![] }),
            tide_pool: Box::new(MockTidePool {
                buf: VecDeque::new(),
            }),
            current: Box::new(MockCurrent),
            channel: Box::new(MockChannel {
                live: true,
                inbox: None,
            }),
            beacon: Box::new(MockBeacon {
                score: 0.0,
                last: None,
            }),
            reef: Box::new(MockReef {
                store: HashMap::new(),
            }),
        };
        let result = stack.send(b"zero-trust");
        assert_eq!(result, b"git:zero-trust");
    }

    #[test]
    fn test_full_stack_simulation_mode() {
        let mut stack = ShipStack {
            harbor: Box::new(MockHarbor { peers: vec![] }),
            tide_pool: Box::new(MockTidePool {
                buf: VecDeque::new(),
            }),
            current: Box::new(MockCurrent),
            channel: Box::new(MockChannel {
                live: false,
                inbox: None,
            }),
            beacon: Box::new(MockBeacon {
                score: 1.0,
                last: None,
            }),
            reef: Box::new(MockReef {
                store: HashMap::new(),
            }),
        };
        let result = stack.send(b"sim-test");
        assert_eq!(result, b"git:sim-test");
    }

    #[test]
    fn test_send_then_verify_layer_effects() {
        let mut harbor = MockHarbor { peers: vec![] };
        let mut pool = MockTidePool {
            buf: VecDeque::new(),
        };
        let current = MockCurrent;
        let mut channel = MockChannel {
            live: true,
            inbox: None,
        };
        let mut beacon = MockBeacon {
            score: 1.0,
            last: None,
        };
        let mut reef = MockReef {
            store: HashMap::new(),
        };

        harbor.register_peer(b"test-msg", b"outbound");
        pool.enqueue(b"test-msg");
        let buffered = pool.dequeue().unwrap();
        let framed = current.export(&buffered);
        channel.bridge_send(0, &framed);
        beacon.emit_event(b"send");
        reef.persist(b"last-send", &framed);

        assert_eq!(harbor.list_peers().len(), 1);
        assert_eq!(pool.buffer_len(), 0);
        assert_eq!(beacon.observe(), Some(b"send".to_vec()));
        assert!(reef.restore(b"last-send").is_some());
    }

    #[test]
    fn test_all_traits_object_safe() {
        let _h: Box<dyn HarborLayer> = Box::new(MockHarbor { peers: vec![] });
        let _t: Box<dyn TidePoolLayer> = Box::new(MockTidePool {
            buf: VecDeque::new(),
        });
        let _c: Box<dyn CurrentLayer> = Box::new(MockCurrent);
        let _ch: Box<dyn ChannelLayer> = Box::new(MockChannel {
            live: true,
            inbox: None,
        });
        let _b: Box<dyn BeaconLayer> = Box::new(MockBeacon {
            score: 1.0,
            last: None,
        });
        let _r: Box<dyn ReefLayer> = Box::new(MockReef {
            store: HashMap::new(),
        });
    }
}
