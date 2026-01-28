use crate::core::{Account, Address, Hash};
use super::{Database, MerkleTree};
use anyhow::{Result, Context};
use std::collections::HashMap;

const PREFIX_ACCOUNT: u8 = 0x01;
const PREFIX_STORAGE: u8 = 0x02;
const PREFIX_CODE: u8 = 0x03;
const KEY_STATE_ROOT: &[u8] = b"state_root";

pub struct StateManager {
    db: Database,
    account_tree: MerkleTree,
    account_cache: HashMap<[u8; 20], Account>,
    storage_cache: HashMap<([u8; 20], [u8; 32]), Vec<u8>>,
    dirty_accounts: Vec<[u8; 20]>,
}

impl StateManager {
    pub fn new(db: Database) -> Self {
        Self {
            db,
            account_tree: MerkleTree::new(),
            account_cache: HashMap::new(),
            storage_cache: HashMap::new(),
            dirty_accounts: Vec::new(),
        }
    }

    pub fn get_account(&mut self, addr: &Address) -> Result<Account> {
        if let Some(account) = self.account_cache.get(addr) {
            return Ok(account.clone());
        }

        let key = Self::account_key(addr);
        match self.db.get(&key).context("Failed to read account from DB")? {
            Some(data) => {
                let account: Account = bincode::deserialize(&data)
                    .context("Failed to deserialize account")?;
                self.account_cache.insert(*addr, account.clone());
                Ok(account)
            }
            None => {
                let account = Account::new_eoa();
                self.account_cache.insert(*addr, account.clone());
                Ok(account)
            }
        }
    }

    pub fn update_account(&mut self, addr: &Address, account: Account) -> Result<()> {
        self.account_cache.insert(*addr, account.clone());
        
        if !self.dirty_accounts.contains(addr) {
            self.dirty_accounts.push(*addr);
        }
        
        let key = Self::account_key(addr);
        let value = bincode::serialize(&account)
            .context("Failed to serialize account")?;
        
        self.db.put(&key, &value)
            .context("Failed to write account to DB")?;
        
        self.account_tree.update(&key, value)
            .map_err(|e| anyhow::anyhow!("Failed to update account tree: {}", e))?;
        
        Ok(())
    }

    pub fn account_exists(&mut self, addr: &Address) -> Result<bool> {
        if self.account_cache.contains_key(addr) {
            return Ok(true);
        }

        let key = Self::account_key(addr);
        Ok(self.db.get(&key)?.is_some())
    }

    pub fn get_storage(&mut self, addr: &Address, key: &Hash) -> Result<Vec<u8>> {
        let cache_key = (*addr, *key);
        
        if let Some(value) = self.storage_cache.get(&cache_key) {
            return Ok(value.clone());
        }

        let storage_key = Self::storage_key(addr, key);
        match self.db.get(&storage_key).context("Failed to read storage from DB")? {
            Some(data) => {
                self.storage_cache.insert(cache_key, data.clone());
                Ok(data)
            }
            None => Ok(Vec::new()),
        }
    }

    pub fn set_storage(&mut self, addr: &Address, key: &Hash, value: Vec<u8>) -> Result<()> {
        let cache_key = (*addr, *key);
        self.storage_cache.insert(cache_key, value.clone());

        let storage_key = Self::storage_key(addr, key);
        self.db.put(&storage_key, &value)
            .context("Failed to write storage to DB")?;
        
        Ok(())
    }

    pub fn get_code(&self, addr: &Address) -> Result<Vec<u8>> {
        let key = Self::code_key(addr);
        match self.db.get(&key).context("Failed to read code from DB")? {
            Some(data) => Ok(data),
            None => Ok(Vec::new()),
        }
    }

    pub fn set_code(&mut self, addr: &Address, code: Vec<u8>) -> Result<()> {
        let key = Self::code_key(addr);
        self.db.put(&key, &code)
            .context("Failed to write code to DB")?;
        Ok(())
    }

    pub fn commit(&mut self) -> Result<Hash> {
        for addr in &self.dirty_accounts {
            let account = self.account_cache.get(addr)
                .ok_or_else(|| anyhow::anyhow!("Dirty account not in cache"))?;
            
            let key = Self::account_key(addr);
            let value = bincode::serialize(account)
                .context("Failed to serialize account for commit")?;
            
            self.account_tree.update(&key, value)
                .map_err(|e| anyhow::anyhow!("Failed to update account tree: {}", e))?;
        }

        let root = self.account_tree.root();
        
        self.db.put(KEY_STATE_ROOT, &root)
            .context("Failed to persist state root")?;
        
        self.dirty_accounts.clear();
        
        Ok(root)
    }

    pub fn root(&self) -> Hash {
        self.account_tree.root()
    }

    pub fn prove_account(&self, addr: &Address) -> Result<Vec<u8>> {
        let key = Self::account_key(addr);
        self.account_tree.prove(&key)
            .map_err(|e| anyhow::anyhow!("Failed to generate account proof: {}", e))
    }

    pub fn prove_storage(&self, addr: &Address, storage_key: &Hash) -> Result<Vec<u8>> {
        let key = Self::storage_key(addr, storage_key);
        self.account_tree.prove(&key)
            .map_err(|e| anyhow::anyhow!("Failed to generate storage proof: {}", e))
    }

    pub fn clear_cache(&mut self) {
        self.account_cache.clear();
        self.storage_cache.clear();
        self.dirty_accounts.clear();
    }

    fn account_key(addr: &Address) -> Vec<u8> {
        let mut key = vec![PREFIX_ACCOUNT];
        key.extend_from_slice(addr);
        key
    }

    fn storage_key(addr: &Address, storage_key: &Hash) -> Vec<u8> {
        let mut key = vec![PREFIX_STORAGE];
        key.extend_from_slice(addr);
        key.extend_from_slice(storage_key);
        key
    }

    fn code_key(addr: &Address) -> Vec<u8> {
        let mut key = vec![PREFIX_CODE];
        key.extend_from_slice(addr);
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_test_state_manager() -> (StateManager, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let db = Database::new(temp_dir.path()).unwrap();
        let manager = StateManager::new(db);
        (manager, temp_dir)
    }

    fn test_address(byte: u8) -> Address {
        [byte; 20]
    }

    #[test]
    fn test_create_account() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = [1u8; 32];
        account.nonce = 1;
        
        manager.update_account(&addr, account.clone()).unwrap();
        
        let retrieved = manager.get_account(&addr).unwrap();
        assert_eq!(retrieved.balance, account.balance);
        assert_eq!(retrieved.nonce, account.nonce);
    }

    #[test]
    fn test_get_nonexistent_account() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(99);
        let account = manager.get_account(&addr).unwrap();
        
        assert_eq!(account.balance, [0u8; 32]);
        assert_eq!(account.nonce, 0);
        assert!(!account.is_contract());
    }

    #[test]
    fn test_account_exists() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        assert!(!manager.account_exists(&addr).unwrap());
        
        let account = Account::new_eoa();
        manager.update_account(&addr, account).unwrap();
        
        assert!(manager.account_exists(&addr).unwrap());
    }

    #[test]
    fn test_update_account_balance() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        let mut account = manager.get_account(&addr).unwrap();
        
        account.balance = [5u8; 32];
        manager.update_account(&addr, account).unwrap();
        
        let retrieved = manager.get_account(&addr).unwrap();
        assert_eq!(retrieved.balance, [5u8; 32]);
    }

    #[test]
    fn test_update_account_nonce() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        let mut account = manager.get_account(&addr).unwrap();
        
        account.nonce = 10;
        manager.update_account(&addr, account).unwrap();
        
        let retrieved = manager.get_account(&addr).unwrap();
        assert_eq!(retrieved.nonce, 10);
    }

    #[test]
    fn test_set_storage() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        let key = [1u8; 32];
        let value = vec![0xFF; 32];
        
        manager.set_storage(&addr, &key, value.clone()).unwrap();
        
        let retrieved = manager.get_storage(&addr, &key).unwrap();
        assert_eq!(retrieved, value);
    }

    #[test]
    fn test_get_empty_storage() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        let key = [1u8; 32];
        
        let value = manager.get_storage(&addr, &key).unwrap();
        assert_eq!(value, Vec::<u8>::new());
    }

    #[test]
    fn test_storage_isolation() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr1 = test_address(1);
        let addr2 = test_address(2);
        let key = [1u8; 32];
        
        manager.set_storage(&addr1, &key, vec![1, 2, 3]).unwrap();
        manager.set_storage(&addr2, &key, vec![4, 5, 6]).unwrap();
        
        assert_eq!(manager.get_storage(&addr1, &key).unwrap(), vec![1, 2, 3]);
        assert_eq!(manager.get_storage(&addr2, &key).unwrap(), vec![4, 5, 6]);
    }

    #[test]
    fn test_commit_updates_root() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let root_before = manager.root();
        
        let addr = test_address(1);
        let account = Account::new_eoa();
        manager.update_account(&addr, account).unwrap();
        
        let root_after_commit = manager.commit().unwrap();
        
        assert_ne!(root_before, root_after_commit);
    }

    #[test]
    fn test_deterministic_root() {
        let (mut manager1, _temp1) = create_test_state_manager();
        let (mut manager2, _temp2) = create_test_state_manager();
        
        let addr = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = [1u8; 32];
        account.nonce = 5;
        
        manager1.update_account(&addr, account.clone()).unwrap();
        manager2.update_account(&addr, account).unwrap();
        
        let root1 = manager1.commit().unwrap();
        let root2 = manager2.commit().unwrap();
        
        assert_eq!(root1, root2);
    }

    #[test]
    fn test_multiple_commits() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr1 = test_address(1);
        manager.update_account(&addr1, Account::new_eoa()).unwrap();
        let root1 = manager.commit().unwrap();
        
        let addr2 = test_address(2);
        manager.update_account(&addr2, Account::new_eoa()).unwrap();
        let root2 = manager.commit().unwrap();
        
        assert_ne!(root1, root2);
    }

    #[test]
    fn test_cache_works() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        let mut account = Account::new_eoa();
        account.nonce = 1;
        
        manager.update_account(&addr, account.clone()).unwrap();
        
        let retrieved1 = manager.get_account(&addr).unwrap();
        let retrieved2 = manager.get_account(&addr).unwrap();
        
        assert_eq!(retrieved1.nonce, 1);
        assert_eq!(retrieved2.nonce, 1);
    }

    #[test]
    fn test_prove_account() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        manager.update_account(&addr, Account::new_eoa()).unwrap();
        manager.commit().unwrap();
        
        let proof = manager.prove_account(&addr);
        assert!(proof.is_ok());
        assert!(!proof.unwrap().is_empty());
    }

    #[test]
    fn test_contract_code() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        let code = vec![0x60, 0x80, 0x60, 0x40];
        
        manager.set_code(&addr, code.clone()).unwrap();
        
        let retrieved = manager.get_code(&addr).unwrap();
        assert_eq!(retrieved, code);
    }

    #[test]
    fn test_clear_cache() {
        let (mut manager, _temp) = create_test_state_manager();
        
        let addr = test_address(1);
        manager.update_account(&addr, Account::new_eoa()).unwrap();
        
        manager.clear_cache();
        
        assert_eq!(manager.account_cache.len(), 0);
        assert_eq!(manager.dirty_accounts.len(), 0);
    }
}
