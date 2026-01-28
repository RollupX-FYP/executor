use serde::{Serialize, Deserialize};

/// The payload sent to the Submitter for L1/DA submission.
/// Contains everything needed to verify execution and reconstruct state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubmitterPayload {
    /// Zero-Knowledge Proof (opaque bytes from Risc0/SP1)
    pub proof: Vec<u8>,
    
    /// Public Outputs Journal (64 bytes: root, gas, etc.)
    pub journal: Vec<u8>,
    
    /// Raw Batch Data (compressed/serialized transactions for DA)
    pub batch_data: Vec<u8>,
    
    /// Metadata: Block/Batch ID
    pub block_number: u64,
    
    /// Metadata: Number of transactions
    pub tx_count: u64,
}

impl SubmitterPayload {
    pub fn new(
        proof: Vec<u8>,
        journal: Vec<u8>,
        batch_data: Vec<u8>,
        block_number: u64,
        tx_count: u64,
    ) -> Self {
        Self {
            proof,
            journal,
            batch_data,
            block_number,
            tx_count,
        }
    }
}
