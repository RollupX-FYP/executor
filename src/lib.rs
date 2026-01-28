// Module exports

pub mod core;

pub mod state {
    pub mod db;
    
    #[cfg(test)]
    mod db_tests;
}

// Re-export commonly used types
pub use core::{Transaction, Account, Block, Address, Hash};
