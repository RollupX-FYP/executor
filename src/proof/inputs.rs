use crate::core::{Transaction, Account, Address, Hash, Receipt};
use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WitnessAccount {
    pub address: Address,
    pub account: Account,
    pub proof: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionWitness {
    pub pre_state_root: Hash,
    pub pre_accounts: Vec<WitnessAccount>,
    
    pub transactions: Vec<Transaction>,
    pub receipts: Vec<Receipt>,
    
    pub post_state_root: Hash,
    pub post_accounts: Vec<WitnessAccount>,
    
    pub block_number: u64,
    pub timestamp: u64,
}

impl ExecutionWitness {
    pub fn new(
        pre_root: Hash,
        block_number: u64,
        timestamp: u64,
    ) -> Self {
        Self {
            pre_state_root: pre_root,
            pre_accounts: Vec::new(),
            transactions: Vec::new(),
            receipts: Vec::new(),
            post_state_root: [0u8; 32],
            post_accounts: Vec::new(),
            block_number,
            timestamp,
        }
    }

    pub fn add_pre_account(&mut self, address: Address, account: Account, proof: Vec<u8>) {
        self.pre_accounts.push(WitnessAccount {
            address,
            account,
            proof,
        });
    }

    pub fn add_post_account(&mut self, address: Address, account: Account, proof: Vec<u8>) {
        self.post_accounts.push(WitnessAccount {
            address,
            account,
            proof,
        });
    }

    pub fn add_transaction(&mut self, tx: Transaction, receipt: Receipt) {
        self.transactions.push(tx);
        self.receipts.push(receipt);
    }

    pub fn finalize(&mut self, post_root: Hash) {
        self.post_state_root = post_root;
    }

    pub fn serialize(&self) -> Result<Vec<u8>, String> {
        bincode::serialize(self)
            .map_err(|e| format!("Serialization failed: {}", e))
    }

    pub fn deserialize(data: &[u8]) -> Result<Self, String> {
        bincode::deserialize(data)
            .map_err(|e| format!("Deserialization failed: {}", e))
    }

    pub fn verify_integrity(&self) -> Result<(), String> {
        if self.transactions.len() != self.receipts.len() {
            return Err("Transaction/receipt count mismatch".to_string());
        }

        if self.pre_accounts.is_empty() {
            return Err("No pre-state accounts".to_string());
        }

        if self.post_accounts.is_empty() {
            return Err("No post-state accounts".to_string());
        }

        if self.post_state_root == [0u8; 32] {
            return Err("Post-state root not finalized".to_string());
        }

        Ok(())
    }

    pub fn transaction_count(&self) -> usize {
        self.transactions.len()
    }

    pub fn total_gas_used(&self) -> u64 {
        self.receipts.iter().map(|r| r.gas_used).sum()
    }

    pub fn successful_transactions(&self) -> usize {
        self.receipts.iter()
            .filter(|r| r.status == crate::core::ExecutionStatus::Success)
            .count()
    }
}

impl WitnessAccount {
    pub fn new(address: Address, account: Account, proof: Vec<u8>) -> Self {
        Self {
            address,
            account,
            proof,
        }
    }

    pub fn verify_proof(&self, root: &Hash) -> Result<bool, String> {
        use crate::state::MerkleTree;
        
        let key = Self::account_key(&self.address);
        let value = bincode::serialize(&self.account)
            .map_err(|e| format!("Account serialization failed: {}", e))?;
        
        MerkleTree::verify(root, &key, &value, &self.proof)
    }

    fn account_key(addr: &Address) -> Vec<u8> {
        let mut key = vec![0x01];
        key.extend_from_slice(addr);
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{TransferTx, ExecutionStatus};

    fn test_address(byte: u8) -> Address {
        [byte; 20]
    }

    fn test_hash(byte: u8) -> Hash {
        [byte; 32]
    }

    fn test_account() -> Account {
        Account::new_eoa()
    }

    #[test]
    fn test_witness_creation() {
        let witness = ExecutionWitness::new(
            test_hash(0),
            100,
            1234567890,
        );

        assert_eq!(witness.pre_state_root, test_hash(0));
        assert_eq!(witness.block_number, 100);
        assert_eq!(witness.timestamp, 1234567890);
        assert_eq!(witness.transactions.len(), 0);
    }

    #[test]
    fn test_add_accounts() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);

        witness.add_pre_account(test_address(1), test_account(), vec![1, 2, 3]);
        witness.add_pre_account(test_address(2), test_account(), vec![4, 5, 6]);

        assert_eq!(witness.pre_accounts.len(), 2);
        assert_eq!(witness.pre_accounts[0].address, test_address(1));
        assert_eq!(witness.pre_accounts[1].address, test_address(2));
    }

    #[test]
    fn test_add_transaction() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);

        let tx = Transaction::Transfer(TransferTx {
            from: test_address(1),
            to: test_address(2),
            value: [0u8; 32],
            nonce: 0,
            signature: vec![0u8; 65],
        });

        let receipt = Receipt {
            tx_hash: test_hash(1),
            status: ExecutionStatus::Success,
            gas_used: 21_000,
            logs: vec![],
            output: vec![],
        };

        witness.add_transaction(tx, receipt);

        assert_eq!(witness.transactions.len(), 1);
        assert_eq!(witness.receipts.len(), 1);
    }

    #[test]
    fn test_finalize() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);
        witness.finalize(test_hash(1));

        assert_eq!(witness.post_state_root, test_hash(1));
    }

    #[test]
    fn test_serialization() {
        let witness = ExecutionWitness::new(test_hash(0), 1, 1234567890);

        let serialized = witness.serialize().unwrap();
        let deserialized = ExecutionWitness::deserialize(&serialized).unwrap();

        assert_eq!(deserialized.pre_state_root, witness.pre_state_root);
        assert_eq!(deserialized.block_number, witness.block_number);
        assert_eq!(deserialized.timestamp, witness.timestamp);
    }

    #[test]
    fn test_verify_integrity_empty() {
        let witness = ExecutionWitness::new(test_hash(0), 1, 0);
        
        let result = witness.verify_integrity();
        assert!(result.is_err());
    }

    #[test]
    fn test_verify_integrity_valid() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);
        
        witness.add_pre_account(test_address(1), test_account(), vec![1, 2, 3]);
        witness.add_post_account(test_address(1), test_account(), vec![4, 5, 6]);
        witness.finalize(test_hash(1));

        let result = witness.verify_integrity();
        assert!(result.is_ok());
    }

    #[test]
    fn test_transaction_count() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);

        let tx = Transaction::Transfer(TransferTx {
            from: test_address(1),
            to: test_address(2),
            value: [0u8; 32],
            nonce: 0,
            signature: vec![0u8; 65],
        });

        let receipt = Receipt {
            tx_hash: test_hash(1),
            status: ExecutionStatus::Success,
            gas_used: 21_000,
            logs: vec![],
            output: vec![],
        };

        witness.add_transaction(tx.clone(), receipt.clone());
        witness.add_transaction(tx, receipt);

        assert_eq!(witness.transaction_count(), 2);
    }

    #[test]
    fn test_total_gas_used() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);

        let tx = Transaction::Transfer(TransferTx {
            from: test_address(1),
            to: test_address(2),
            value: [0u8; 32],
            nonce: 0,
            signature: vec![0u8; 65],
        });

        witness.add_transaction(tx.clone(), Receipt {
            tx_hash: test_hash(1),
            status: ExecutionStatus::Success,
            gas_used: 21_000,
            logs: vec![],
            output: vec![],
        });

        witness.add_transaction(tx, Receipt {
            tx_hash: test_hash(2),
            status: ExecutionStatus::Success,
            gas_used: 50_000,
            logs: vec![],
            output: vec![],
        });

        assert_eq!(witness.total_gas_used(), 71_000);
    }

    #[test]
    fn test_successful_transactions() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);

        let tx = Transaction::Transfer(TransferTx {
            from: test_address(1),
            to: test_address(2),
            value: [0u8; 32],
            nonce: 0,
            signature: vec![0u8; 65],
        });

        witness.add_transaction(tx.clone(), Receipt {
            tx_hash: test_hash(1),
            status: ExecutionStatus::Success,
            gas_used: 21_000,
            logs: vec![],
            output: vec![],
        });

        witness.add_transaction(tx, Receipt {
            tx_hash: test_hash(2),
            status: ExecutionStatus::Revert,
            gas_used: 50_000,
            logs: vec![],
            output: vec![],
        });

        assert_eq!(witness.successful_transactions(), 1);
    }
}
