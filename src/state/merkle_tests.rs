use super::merkle::MerkleTree;

#[test]
fn test_merkle_tree_creation() {
    let tree = MerkleTree::new();
    let root = tree.root();
    assert_eq!(root.len(), 32);
}

#[test]
fn test_merkle_tree_update_and_get() {
    let mut tree = MerkleTree::new();
    
    let key = b"account_0x123";
    let value = b"balance:1000".to_vec();
    
    tree.update(key, value.clone()).unwrap();
    
    let retrieved = tree.get(key).unwrap();
    assert_eq!(retrieved, value);
}

#[test]
fn test_merkle_tree_multiple_updates() {
    let mut tree = MerkleTree::new();
    
    tree.update(b"key1", b"value1".to_vec()).unwrap ();
    tree.update(b"key2", b"value2".to_vec()).unwrap();
    tree.update(b"key3", b"value3".to_vec()).unwrap();
    
    assert_eq!(tree.get(b"key1").unwrap(), b"value1");
    assert_eq!(tree.get(b"key2").unwrap(), b"value2");
    assert_eq!(tree.get(b"key3").unwrap(), b"value3");
}

#[test]
fn test_merkle_tree_overwrite() {
    let mut tree = MerkleTree::new();
    
    tree.update(b"key1", b"value1".to_vec()).unwrap();
    let root1 = tree.root();
    
    tree.update(b"key1", b"value2".to_vec()).unwrap();
    let root2 = tree.root();
    
    assert_ne!(root1, root2);
    assert_eq!(tree.get(b"key1").unwrap(), b"value2");
}

#[test]
fn test_merkle_tree_root_changes() {
    let mut tree = MerkleTree::new();
    let root_empty = tree.root();
    
    tree.update(b"key1", b"value1".to_vec()).unwrap();
    let root_1 = tree.root();
    
    tree.update(b"key2", b"value2".to_vec()).unwrap();
    let root_2 = tree.root();
    
    assert_ne!(root_empty, root_1);
    assert_ne!(root_1, root_2);
}

#[test]
fn test_merkle_tree_nonexistent_key() {
    let tree = MerkleTree::new();
    assert!(tree.get(b"nonexistent").is_none());
}

#[test]
fn test_merkle_proof_generation() {
    let mut tree = MerkleTree::new();
    
    tree.update(b"key1", b"value1".to_vec()).unwrap();
    tree.update(b"key2", b"value2".to_vec()).unwrap();
    
    let proof = tree.prove(b"key1");
    assert!(proof.is_ok());
    assert!(!proof.unwrap().is_empty());
}

#[test]
fn test_merkle_proof_verify_valid() {
    let mut tree = MerkleTree::new();
    
    let key = b"test_key";
    let value = b"test_value";
    
    tree.update(key, value.to_vec()).unwrap();
    
    let root = tree.root();
    let proof = tree.prove(key).unwrap();
    
    let is_valid = MerkleTree::verify(&root, key, value, &proof);
    assert!(is_valid.is_ok());
    assert!(is_valid.unwrap());
}

#[test]
fn test_merkle_proof_verify_invalid_value() {
    let mut tree = MerkleTree::new();
    
    let key = b"test_key";
    let value = b"test_value";
    
    tree.update(key, value.to_vec()).unwrap();
    
    let root = tree.root();
    let proof = tree.prove(key).unwrap();
    
    let wrong_value = b"wrong_value";
    let is_valid = MerkleTree::verify(&root, key, wrong_value, &proof);
    assert!(is_valid.is_err() || !is_valid.unwrap());
}

#[test]
fn test_merkle_proof_verify_wrong_root() {
    let mut tree = MerkleTree::new();
    
    let key = b"test_key";
    let value = b"test_value";
    
    tree.update(key, value.to_vec()).unwrap();
    
    let proof = tree.prove(key).unwrap();
    let wrong_root = [0u8; 32];
    
    let is_valid = MerkleTree::verify(&wrong_root, key, value, &proof);
    assert!(is_valid.is_err() || !is_valid.unwrap());
}

#[test]
fn test_merkle_deterministic_roots() {
    let mut tree1 = MerkleTree::new();
    let mut tree2 = MerkleTree::new();
    
    tree1.update(b"key1", b"value1".to_vec()).unwrap();
    tree1.update(b"key2", b"value2".to_vec()).unwrap();
    
    tree2.update(b"key1", b"value1".to_vec()).unwrap();
    tree2.update(b"key2", b"value2".to_vec()).unwrap();
    
    assert_eq!(tree1.root(), tree2.root());
}

#[test]
fn test_merkle_large_values() {
    let mut tree = MerkleTree::new();
    
    let key = b"large_key";
    let value = vec![0xFF; 10_000];
    
    tree.update(key, value.clone()).unwrap();
    
    let retrieved = tree.get(key).unwrap();
    assert_eq!(retrieved, value);
    
    let proof = tree.prove(key).unwrap();
    let root = tree.root();
    let is_valid = MerkleTree::verify(&root, key, &value, &proof);
    assert!(is_valid.is_ok());
    assert!(is_valid.unwrap());
}

#[test]
fn test_merkle_binary_keys() {
    let mut tree = MerkleTree::new();
    
    let key1 = &[0u8, 1, 2, 3, 4, 5];
    let key2 = &[255u8, 254, 253, 252, 251, 250];
    
    tree.update(key1, b"value1".to_vec()).unwrap();
    tree.update(key2, b"value2".to_vec()).unwrap();
    
    assert_eq!(tree.get(key1).unwrap(), b"value1");
    assert_eq!(tree.get(key2).unwrap(), b"value2");
}

#[test]
fn test_merkle_empty_value() {
    let mut tree = MerkleTree::new();
    
    let key = b"empty_key";
    let value = Vec::new();
    
    tree.update(key, value.clone()).unwrap();
    
    let retrieved = tree.get(key).unwrap();
    assert_eq!(retrieved, value);
}

#[test]
fn test_merkle_proof_for_multiple_keys() {
    let mut tree = MerkleTree::new();
    
    let keys = vec![b"key1", b"key2", b"key3", b"key4", b"key5"];
    let values = vec![b"v1", b"v2", b"v3", b"v4", b"v5"];
    
    for (key, value) in keys.iter().zip(values.iter()) {
        tree.update(*key, value.to_vec()).unwrap();
    }
    
    let root = tree.root();
    
    for (key, value) in keys.iter().zip(values.iter()) {
        let proof = tree.prove(*key).unwrap();
        let is_valid = MerkleTree::verify(&root, *key, *value, &proof);
        assert!(is_valid.is_ok());
        assert!(is_valid.unwrap(), "Proof failed for key: {:?}", key);
    }
}
