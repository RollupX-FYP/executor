// RocksDB wrapper (Get/Put raw bytes)
use rocksdb::{DB, Options, WriteBatch};
use anyhow::{Result, Context};
use std::path::Path;
use std::sync::Arc;

// We use Arc to share the DB instance across threads safely
#[derive(Clone)]
pub struct Database {
    db: Arc<DB>,
}

impl Database {
    /// Opens the RocksDB at the specified path.
    /// Creates the DB if it doesn't exist.
    pub fn new(path: impl AsRef<Path>) -> Result<Self> {
        let mut opts = Options::default();
        opts.create_if_missing(true);
        opts.set_max_open_files(1000); // Prevent OS limit errors
        opts.set_use_fsync(false);     // Set true for strict safety, false for speed

        // Optional: Define Column Families (like tables in SQL)
        // Default is usually enough for a simple Merkle Tree
        let db = DB::open(&opts, path).context("Failed to open RocksDB")?;

        Ok(Self {
            db: Arc::new(db),
        })
    }

    /// Fetch a value by Key (e.g., get a Merkle Node by its Hash)
    pub fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let value = self.db.get(key).context("Failed to read from RocksDB")?;
        Ok(value)
    }

    /// Write a single key-value pair (Avoid using this for Blocks)
    pub fn put(&self, key: &[u8], value: &[u8]) -> Result<()> {
        self.db.put(key, value).context("Failed to write to RocksDB")?;
        Ok(())
    }

    /// ATOMIC BATCH WRITE
    /// This is the most important function for a Rollup.
    /// It ensures either the WHOLE block updates, or NONE of it does.
    pub fn write_batch(&self, ops: Vec<(Vec<u8>, Vec<u8>)>) -> Result<()> {
        let mut batch = WriteBatch::default();

        for (key, value) in ops {
            batch.put(key, value);
        }

        self.db.write(batch).context("Failed to write batch")?;
        Ok(())
    }

    /// Delete a key
    pub fn delete(&self, key: &[u8]) -> Result<()> {
        self.db.delete(key).context("Failed to delete key")?;
        Ok(())
    }
}