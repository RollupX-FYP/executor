// Core module - Shared types and primitives

pub mod types;
pub mod utils;
pub mod batch; // New input structure

// Re-export commonly used types
pub use types::*;
pub use utils::*;
pub use batch::Batch;
