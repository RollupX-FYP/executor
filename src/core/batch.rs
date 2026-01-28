use crate::core::Transaction;
use serde::{Serialize, Deserialize};

/// A batch of transactions submitted by the Sequencer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Batch {
    /// Unique Batch ID (sequentially increasing)
    pub id: u64,
    /// Batch timestamp (UNIX epoch)
    pub timestamp: u64,
    /// List of transactions to execute
    pub transactions: Vec<Transaction>,
    /// Optional: Sequencer signature/address could be added here
}

impl Batch {
    pub fn new(id: u64, timestamp: u64, transactions: Vec<Transaction>) -> Self {
        Self {
            id,
            timestamp,
            transactions,
        }
    }

    /// Serialize the batch for DA submission
    pub fn to_bytes(&self) -> Result<Vec<u8>, bincode::Error> {
        bincode::serialize(self)
    }

    /// Deserialize a batch from DA
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, bincode::Error> {
        bincode::deserialize(bytes)
    }
}
