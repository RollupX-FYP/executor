# executor

Rust-based zero-knowledge virtual machine (zkVM) executor

## Project Structure

```
executor/
├── Cargo.toml                 # Dependencies (RocksDB, zkVM sdk, serde, tokio)
├── build.rs                   # Build script (if needing to compile Guest ELF automatically)
├── src/
│   ├── main.rs                # Entry point (CLI / RPC Server)
│   ├── lib.rs                 # Module exports
│   │
│   ├── core/                  # Shared Types & Primitives
│   │   ├── mod.rs
│   │   ├── types.rs           # Transaction, Block, Account structs
│   │   └── utils.rs           # Hashing helpers, signature verification
│   │
│   ├── state/                 # Database & Merkle Tree Logic
│   │   ├── mod.rs
│   │   ├── db.rs              # RocksDB wrapper (Get/Put raw bytes)
│   │   ├── merkle.rs          # Sparse Merkle Tree implementation (SMT)
│   │   └── manager.rs         # High-level State Manager (get_root, update_leaf)
│   │
│   ├── proof/                 # Interaction with the zkVM
│   │   ├── mod.rs
│   │   ├── host.rs            # The "Prover" client (calls RISC Zero / SP1)
│   │   └── inputs.rs          # Structs defining what enters the zkVM (Witness)
│   │
│   └── executor/              # The Core Logic (The Orchestrator)
│       ├── mod.rs
│       └── processor.rs       # The "Sandwich" logic (Pre-exec -> Prove -> Post-exec)
│
└── methods/                   # (Optional) Sub-crate for the Guest Code
    └── guest/
        └── src/bin/
            └── main.rs        # The actual code running INSIDE the zkVM
```
