// Module exports

pub mod core;
pub mod state;

// Re-export commonly used types
pub use core::{Transaction, Account, Block, Address, Hash};
pub use state::{Database, MerkleTree, StateManager};
