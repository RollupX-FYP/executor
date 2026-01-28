#[cfg(test)]
mod tests {
    use super::super::db::Database;
    use tempfile::TempDir;
    use std::thread;

    /// Helper to create a temporary database for testing
    fn create_test_db() -> (Database, TempDir) {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let db = Database::new(temp_dir.path()).expect("Failed to create test DB");
        (db, temp_dir)
    }

    #[test]
    fn test_db_creation() {
        let temp_dir = TempDir::new().unwrap();
        let result = Database::new(temp_dir.path());
        assert!(result.is_ok(), "Database creation should succeed");
    }

    #[test]
    fn test_put_and_get() {
        let (db, _temp_dir) = create_test_db();
        
        let key = b"test_key";
        let value = b"test_value";

        // Put a value
        db.put(key, value).expect("Put should succeed");

        // Get the value back
        let retrieved = db.get(key).expect("Get should succeed");
        assert_eq!(retrieved, Some(value.to_vec()), "Retrieved value should match");
    }

    #[test]
    fn test_get_nonexistent_key() {
        let (db, _temp_dir) = create_test_db();
        
        let key = b"nonexistent_key";
        let result = db.get(key).expect("Get should succeed even for missing keys");
        
        assert_eq!(result, None, "Non-existent key should return None");
    }

    #[test]
    fn test_delete() {
        let (db, _temp_dir) = create_test_db();
        
        let key = b"delete_test";
        let value = b"will_be_deleted";

        // Put and verify
        db.put(key, value).expect("Put should succeed");
        assert!(db.get(key).unwrap().is_some(), "Key should exist");

        // Delete and verify
        db.delete(key).expect("Delete should succeed");
        assert_eq!(db.get(key).unwrap(), None, "Key should be deleted");
    }

    #[test]
    fn test_write_batch() {
        let (db, _temp_dir) = create_test_db();
        
        // Prepare batch operations
        let ops = vec![
            (b"key1".to_vec(), b"value1".to_vec()),
            (b"key2".to_vec(), b"value2".to_vec()),
            (b"key3".to_vec(), b"value3".to_vec()),
        ];

        // Write batch
        db.write_batch(ops).expect("Batch write should succeed");

        // Verify all keys were written
        assert_eq!(db.get(b"key1").unwrap(), Some(b"value1".to_vec()));
        assert_eq!(db.get(b"key2").unwrap(), Some(b"value2".to_vec()));
        assert_eq!(db.get(b"key3").unwrap(), Some(b"value3".to_vec()));
    }

    #[test]
    fn test_batch_atomicity() {
        let (db, _temp_dir) = create_test_db();
        
        // First batch
        let ops1 = vec![
            (b"account1".to_vec(), b"balance100".to_vec()),
            (b"account2".to_vec(), b"balance200".to_vec()),
        ];
        db.write_batch(ops1).expect("First batch should succeed");

        // Second batch (simulating a block update)
        let ops2 = vec![
            (b"account1".to_vec(), b"balance150".to_vec()),
            (b"account2".to_vec(), b"balance250".to_vec()),
            (b"account3".to_vec(), b"balance50".to_vec()),
        ];
        db.write_batch(ops2).expect("Second batch should succeed");

        // Verify all updates were applied atomically
        assert_eq!(db.get(b"account1").unwrap(), Some(b"balance150".to_vec()));
        assert_eq!(db.get(b"account2").unwrap(), Some(b"balance250".to_vec()));
        assert_eq!(db.get(b"account3").unwrap(), Some(b"balance50".to_vec()));
    }

    #[test]
    fn test_overwrite_value() {
        let (db, _temp_dir) = create_test_db();
        
        let key = b"overwrite_key";
        
        // Write initial value
        db.put(key, b"initial").expect("First put should succeed");
        assert_eq!(db.get(key).unwrap(), Some(b"initial".to_vec()));

        // Overwrite with new value
        db.put(key, b"updated").expect("Second put should succeed");
        assert_eq!(db.get(key).unwrap(), Some(b"updated".to_vec()));
    }

    #[test]
    fn test_empty_batch() {
        let (db, _temp_dir) = create_test_db();
        
        let empty_ops: Vec<(Vec<u8>, Vec<u8>)> = vec![];
        let result = db.write_batch(empty_ops);
        
        assert!(result.is_ok(), "Empty batch should succeed");
    }

    #[test]
    fn test_large_value() {
        let (db, _temp_dir) = create_test_db();
        
        let key = b"large_key";
        let large_value = vec![0u8; 1024 * 1024]; // 1MB value

        db.put(key, &large_value).expect("Put large value should succeed");
        let retrieved = db.get(key).expect("Get large value should succeed");
        
        assert_eq!(retrieved, Some(large_value), "Large value should be stored correctly");
    }

    #[test]
    fn test_binary_data() {
        let (db, _temp_dir) = create_test_db();
        
        // Test with binary data (e.g., hash values)
        let key = vec![0xFF, 0xAA, 0x55, 0x00];
        let value = vec![0x01, 0x02, 0x03, 0x04, 0x05];

        db.put(&key, &value).expect("Put binary data should succeed");
        let retrieved = db.get(&key).expect("Get binary data should succeed");
        
        assert_eq!(retrieved, Some(value), "Binary data should be stored correctly");
    }

    #[test]
    fn test_thread_safety() {
        let (db, _temp_dir) = create_test_db();
        
        // Clone db for use in multiple threads
        let db1 = db.clone();
        let db2 = db.clone();
        let db3 = db.clone();

        // Spawn threads that write concurrently
        let handle1 = thread::spawn(move || {
            db1.put(b"thread1", b"value1").expect("Thread 1 write failed");
        });

        let handle2 = thread::spawn(move || {
            db2.put(b"thread2", b"value2").expect("Thread 2 write failed");
        });

        let handle3 = thread::spawn(move || {
            db3.put(b"thread3", b"value3").expect("Thread 3 write failed");
        });

        // Wait for all threads
        handle1.join().expect("Thread 1 panicked");
        handle2.join().expect("Thread 2 panicked");
        handle3.join().expect("Thread 3 panicked");

        // Verify all writes succeeded
        assert_eq!(db.get(b"thread1").unwrap(), Some(b"value1".to_vec()));
        assert_eq!(db.get(b"thread2").unwrap(), Some(b"value2".to_vec()));
        assert_eq!(db.get(b"thread3").unwrap(), Some(b"value3".to_vec()));
    }

    #[test]
    fn test_merkle_node_simulation() {
        let (db, _temp_dir) = create_test_db();
        
        // Simulate storing Merkle tree nodes (hash -> node data)
        let node_hash = b"0x1234567890abcdef";
        let node_data = b"{\"left\":\"0xaaa\",\"right\":\"0xbbb\",\"value\":42}";

        db.put(node_hash, node_data).expect("Store Merkle node should succeed");
        
        let retrieved = db.get(node_hash).expect("Retrieve Merkle node should succeed");
        assert_eq!(retrieved, Some(node_data.to_vec()), "Merkle node data should match");
    }
}
