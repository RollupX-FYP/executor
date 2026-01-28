// Module exports

pub mod core;
pub mod state;
pub mod executor;

// Re-export commonly used types
pub use core::{Transaction, Account, Block, Address, Hash, Receipt};
pub use state::{Database, MerkleTree, StateManager};
pub use executor::Processor;
