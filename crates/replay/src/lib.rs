//! `walabot-replay` owns the fake device: it replays a captured interposer log
//! with no hardware attached. It must never talk to real USB.

use std::path::Path;

use walabot_proto::Transfer;

/// A fake USB device fed by an interposer log, replayable in call order.
#[derive(Debug, Clone)]
pub struct Device {
    transfers: Vec<Transfer>,
}

impl Device {
    /// Build a device from an already-parsed transfer list.
    pub fn new(transfers: Vec<Transfer>) -> Self {
        Self { transfers }
    }

    /// Load a device from a JSONL interposer log on disk.
    pub fn from_log(path: impl AsRef<Path>) -> Result<Self, String> {
        Ok(Self::new(walabot_proto::read_jsonl(path.as_ref())?))
    }

    /// The captured transaction list, in order.
    pub fn transfers(&self) -> &[Transfer] {
        &self.transfers
    }

    /// Number of transfers in the script.
    pub fn transfer_count(&self) -> usize {
        self.transfers.len()
    }

    /// Count inbound (device -> host) transfers.
    pub fn in_count(&self) -> usize {
        self.transfers.iter().filter(|t| t.is_in()).count()
    }

    /// Count outbound (host -> device) transfers.
    pub fn out_count(&self) -> usize {
        self.transfers.len() - self.in_count()
    }

    /// Total bytes the script would move in the direction actually recorded.
    pub fn transferred_bytes(&self) -> u64 {
        self.transfers
            .iter()
            .map(|t| t.transferred() as u64)
            .sum()
    }
}
