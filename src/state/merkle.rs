use sparse_merkle_tree::{blake2b::Blake2bHasher, default_store::DefaultStore, SparseMerkleTree, H256};
use std::collections::HashMap;

pub struct MerkleTree {
    tree: SparseMerkleTree<Blake2bHasher, H256, DefaultStore<H256>>,
    values: HashMap<[u8; 32], Vec<u8>>,
}

impl MerkleTree {
    pub fn new() -> Self {
        Self {
            tree: SparseMerkleTree::default(),
            values: HashMap::new(),
        }
    }
    
    pub fn update(&mut self, key: &[u8], value: Vec<u8>) -> Result<(), String> {
        let key_hash = Self::hash_to_h256(key);
        let value_hash = Self::hash_to_h256(&value);
        
        let mut key_bytes = [0u8; 32];
        key_bytes.copy_from_slice(key_hash.as_slice());
        self.values.insert(key_bytes, value);
        
        self.tree.update(key_hash, value_hash)
            .map_err(|e| format!("Update failed: {:?}", e))?;
        
        Ok(())
    }
    
    pub fn get(&self, key: &[u8]) -> Option<Vec<u8>> {
        let key_hash = Self::hash_to_h256(key);
        let mut key_bytes = [0u8; 32];
        key_bytes.copy_from_slice(key_hash.as_slice());
        self.values.get(&key_bytes).cloned()
    }
    
    pub fn root(&self) -> [u8; 32] {
        let root_h256 = self.tree.root();
        let mut result = [0u8; 32];
        result.copy_from_slice(root_h256.as_slice());
        result
    }
    
    pub fn prove(&self, key: &[u8]) -> Result<Vec<u8>, String> {
        let key_hash = Self::hash_to_h256(key);
        let proof = self.tree.merkle_proof(vec![key_hash])
            .map_err(|e| format!("Proof generation failed: {:?}", e))?;
        
        let compiled_proof = proof.compile(vec![key_hash])
            .map_err(|e| format!("Proof compilation failed: {:?}", e))?;
        
        Ok(compiled_proof.into())
    }
    
    pub fn verify(
        root: &[u8; 32],
        key: &[u8],
        value: &[u8],
        proof_bytes: &[u8],
    ) -> Result<bool, String> {
        use sparse_merkle_tree::CompiledMerkleProof;
        
        let compiled_proof = CompiledMerkleProof(proof_bytes.to_vec());
        
        let root_h256 = H256::from(*root);
        let key_hash = Self::hash_to_h256(key);
        let value_hash = Self::hash_to_h256(value);
        
        compiled_proof.verify::<Blake2bHasher>(&root_h256, vec![(key_hash, value_hash)])
            .map_err(|e| format!("Verification failed: {:?}", e))
    }
    
    fn hash_to_h256(data: &[u8]) -> H256 {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(data);
        let result = hasher.finalize();
        
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(&result);
        H256::from(bytes)
    }
}

impl Default for MerkleTree {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::MerkleTree;

    #[test]
    fn test_smt_basic_operations() {
        let mut tree = MerkleTree::new();
        
        tree.update(b"key1", b"value1".to_vec()).unwrap();
        tree.update(b"key2", b"value2".to_vec()).unwrap();
        
        assert_eq!(tree.get(b"key1").unwrap(), b"value1");
        assert_eq!(tree.get(b"key2").unwrap(), b"value2");
        assert!(tree.get(b"key3").is_none());
    }

    #[test]
    fn test_smt_proof_verify() {
        let mut tree = MerkleTree::new();
        
        let key = b"test_key";
        let value = b"test_value";
        
        tree.update(key, value.to_vec()).unwrap();
        
        let root = tree.root();
        let proof = tree.prove(key).unwrap();
        
        assert!(MerkleTree::verify(&root, key, value, &proof).unwrap());
    }
    
    #[test]
    fn test_smt_deterministic() {
        let mut tree1 = MerkleTree::new();
        let mut tree2 = MerkleTree::new();
        
        tree1.update(b"a", b"1".to_vec()).unwrap();
        tree1.update(b"b", b"2".to_vec()).unwrap();
        
        tree2.update(b"a", b"1".to_vec()).unwrap();
        tree2.update(b"b", b"2".to_vec()).unwrap();
        
        assert_eq!(tree1.root(), tree2.root());
    }
    
    #[test]
    fn test_smt_root_changes() {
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
    fn test_smt_overwrite() {
        let mut tree = MerkleTree::new();
        
        tree.update(b"key", b"value1".to_vec()).unwrap();
        let root1 = tree.root();
        
        tree.update(b"key", b"value2".to_vec()).unwrap();
        let root2 = tree.root();
        
        assert_ne!(root1, root2);
        assert_eq!(tree.get(b"key").unwrap(), b"value2");
    }
}
