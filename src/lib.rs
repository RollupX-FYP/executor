// Module exports

pub mod core;
pub mod state;
pub mod executor;
pub mod proof;

// Re-export commonly used types
pub use core::{Transaction, Account, Block, Address, Hash, Receipt, Batch};
pub use state::{Database, MerkleTree, StateManager};
pub use executor::Processor;
pub use proof::{ExecutionWitness, ProofGenerator, PublicOutputs, SubmitterPayload};
