//! `walabot-proto` owns the wire format: interposer-log schema, framing, and the
//! phasor decode. It must never touch USB.

pub mod transfer;

/// Framing: split an inbound bulk stream into frames. Empty stubs until M2.
pub mod framing {
    /// A raw frame slice, byte range and length only; structure lands in M2.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Frame {
        pub offset: usize,
        pub len: usize,
    }
}

/// Phasor decode: per-pair, per-frequency complex samples. Empty stubs until M2.
pub mod phasor {
    /// A single complex phasor (amp + phase held as re/im). Placeholder shape.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Phasor {
        pub re: f64,
        pub im: f64,
    }
}

pub use transfer::{parse_jsonl_line, read_jsonl, Dir, Transfer};
