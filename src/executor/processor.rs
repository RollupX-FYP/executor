use crate::core::{
    Transaction, TransferTx, ContractCallTx, ContractCreateTx,
    Receipt, ExecutionStatus, Log, Account, Address, Hash,
};
use crate::state::StateManager;
use anyhow::{Result, Context, bail};

pub struct Processor {
    state: StateManager,
}

impl Processor {
    pub fn new(state: StateManager) -> Self {
        Self { state }
    }

    pub fn execute_transaction(&mut self, tx: &Transaction) -> Result<Receipt> {
        self.validate_transaction(tx)?;

        let tx_hash = Self::compute_tx_hash(tx);
        
        let (status, gas_used, logs, output) = match tx {
            Transaction::Transfer(t) => self.apply_transfer(t)?,
            Transaction::ContractCall(t) => self.apply_contract_call(t)?,
            Transaction::ContractCreate(t) => self.apply_contract_create(t)?,
        };

        let mut sender = self.state.get_account(&tx.from())?;
        sender.nonce += 1;
        self.state.update_account(&tx.from(), sender)?;

        self.state.commit()?;

        Ok(Receipt {
            tx_hash,
            status,
            gas_used,
            logs,
            output,
        })
    }

    pub fn execute_block(&mut self, transactions: &[Transaction]) -> Result<Vec<Receipt>> {
        let mut receipts = Vec::new();

        for tx in transactions {
            match self.execute_transaction(tx) {
                Ok(receipt) => receipts.push(receipt),
                Err(e) => {
                    let tx_hash = Self::compute_tx_hash(tx);
                    receipts.push(Receipt {
                        tx_hash,
                        status: ExecutionStatus::Revert,
                        gas_used: tx.estimated_gas(),
                        logs: vec![],
                        output: format!("Error: {}", e).into_bytes(),
                    });
                }
            }
        }

        Ok(receipts)
    }

    fn validate_transaction(&mut self, tx: &Transaction) -> Result<()> {
        self.check_nonce(tx)?;
        self.check_balance(tx)?;
        self.verify_signature(tx)?;
        self.check_gas_limit(tx)?;
        Ok(())
    }

    fn check_nonce(&mut self, tx: &Transaction) -> Result<()> {
        let account = self.state.get_account(&tx.from())?;
        
        if account.nonce != tx.nonce() {
            bail!("Invalid nonce: expected {}, got {}", account.nonce, tx.nonce());
        }
        
        Ok(())
    }

    fn check_balance(&mut self, tx: &Transaction) -> Result<()> {
        let account = self.state.get_account(&tx.from())?;
        
        let required_balance = match tx {
            Transaction::Transfer(t) => {
                let mut total = t.value;
                let gas_cost = Self::u256_from_u64(21_000);
                Self::u256_add(&mut total, &gas_cost);
                total
            }
            Transaction::ContractCall(t) => {
                let mut total = t.value;
                let gas_cost = Self::u256_from_u64(t.gas_limit);
                Self::u256_add(&mut total, &gas_cost);
                total
            }
            Transaction::ContractCreate(t) => {
                let mut total = t.value;
                let gas_cost = Self::u256_from_u64(
                    32_000 + (t.bytecode.len() as u64 * 200)
                );
                Self::u256_add(&mut total, &gas_cost);
                total
            }
        };

        if Self::u256_less_than(&account.balance, &required_balance) {
            bail!("Insufficient balance");
        }

        Ok(())
    }

    fn verify_signature(&self, _tx: &Transaction) -> Result<()> {
        Ok(())
    }

    fn check_gas_limit(&self, tx: &Transaction) -> Result<()> {
        let gas = tx.estimated_gas();
        
        if gas > 10_000_000 {
            bail!("Gas limit too high: {}", gas);
        }
        
        Ok(())
    }

    fn apply_transfer(&mut self, tx: &TransferTx) -> Result<(ExecutionStatus, u64, Vec<Log>, Vec<u8>)> {
        let mut sender = self.state.get_account(&tx.from)?;
        let mut receiver = self.state.get_account(&tx.to)?;

        Self::u256_sub(&mut sender.balance, &tx.value)?;
        Self::u256_add(&mut receiver.balance, &tx.value);

        let gas_cost = Self::u256_from_u64(21_000);
        Self::u256_sub(&mut sender.balance, &gas_cost)?;

        self.state.update_account(&tx.from, sender)?;
        self.state.update_account(&tx.to, receiver)?;

        Ok((ExecutionStatus::Success, 21_000, vec![], vec![]))
    }

    fn apply_contract_call(&mut self, tx: &ContractCallTx) -> Result<(ExecutionStatus, u64, Vec<Log>, Vec<u8>)> {
        let mut caller = self.state.get_account(&tx.caller)?;
        let contract = self.state.get_account(&tx.contract)?;

        if !contract.is_contract() {
            bail!("Target is not a contract");
        }

        if tx.value != [0u8; 32] {
            let mut contract_account = contract;
            Self::u256_sub(&mut caller.balance, &tx.value)?;
            Self::u256_add(&mut contract_account.balance, &tx.value);
            self.state.update_account(&tx.contract, contract_account)?;
        }

        let gas_cost = Self::u256_from_u64(tx.gas_limit);
        Self::u256_sub(&mut caller.balance, &gas_cost)?;
        self.state.update_account(&tx.caller, caller)?;

        let output = vec![0x01; 32];

        Ok((ExecutionStatus::Success, tx.gas_limit, vec![], output))
    }

    fn apply_contract_create(&mut self, tx: &ContractCreateTx) -> Result<(ExecutionStatus, u64, Vec<Log>, Vec<u8>)> {
        let mut deployer = self.state.get_account(&tx.deployer)?;

        let contract_addr = Self::compute_contract_address(&tx.deployer, deployer.nonce);

        let code_hash = Self::compute_code_hash(&tx.bytecode);
        let contract_account = Account::new_contract(code_hash);

        let gas_used = 32_000 + (tx.bytecode.len() as u64 * 200);
        let gas_cost = Self::u256_from_u64(gas_used);
        Self::u256_sub(&mut deployer.balance, &gas_cost)?;

        if tx.value != [0u8; 32] {
            Self::u256_sub(&mut deployer.balance, &tx.value)?;
        }

        self.state.update_account(&tx.deployer, deployer)?;
        self.state.update_account(&contract_addr, contract_account)?;
        self.state.set_code(&contract_addr, tx.bytecode.clone())?;

        Ok((ExecutionStatus::Success, gas_used, vec![], contract_addr.to_vec()))
    }

    fn compute_tx_hash(tx: &Transaction) -> Hash {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        
        match tx {
            Transaction::Transfer(t) => {
                hasher.update(&t.from);
                hasher.update(&t.to);
                hasher.update(&t.value);
                hasher.update(&t.nonce.to_le_bytes());
            }
            Transaction::ContractCall(t) => {
                hasher.update(&t.caller);
                hasher.update(&t.contract);
                hasher.update(&t.calldata);
                hasher.update(&t.nonce.to_le_bytes());
            }
            Transaction::ContractCreate(t) => {
                hasher.update(&t.deployer);
                hasher.update(&t.bytecode);
                hasher.update(&t.nonce.to_le_bytes());
            }
        }
        
        let result = hasher.finalize();
        let mut hash = [0u8; 32];
        hash.copy_from_slice(&result);
        hash
    }

    fn compute_contract_address(deployer: &Address, nonce: u64) -> Address {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(deployer);
        hasher.update(&nonce.to_le_bytes());
        
        let result = hasher.finalize();
        let mut addr = [0u8; 20];
        addr.copy_from_slice(&result[0..20]);
        addr
    }

    fn compute_code_hash(code: &[u8]) -> Hash {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(code);
        
        let result = hasher.finalize();
        let mut hash = [0u8; 32];
        hash.copy_from_slice(&result);
        hash
    }

    fn u256_from_u64(val: u64) -> [u8; 32] {
        let mut result = [0u8; 32];
        result[24..].copy_from_slice(&val.to_be_bytes());
        result
    }

    fn u256_add(a: &mut [u8; 32], b: &[u8; 32]) {
        let mut carry = 0u16;
        for i in (0..32).rev() {
            let sum = a[i] as u16 + b[i] as u16 + carry;
            a[i] = sum as u8;
            carry = sum >> 8;
        }
    }

    fn u256_sub(a: &mut [u8; 32], b: &[u8; 32]) -> Result<()> {
        if Self::u256_less_than(a, b) {
            bail!("Underflow in subtraction");
        }

        let mut borrow = 0i16;
        for i in (0..32).rev() {
            let diff = a[i] as i16 - b[i] as i16 - borrow;
            if diff < 0 {
                a[i] = (diff + 256) as u8;
                borrow = 1;
            } else {
                a[i] = diff as u8;
                borrow = 0;
            }
        }

        Ok(())
    }

    fn u256_less_than(a: &[u8; 32], b: &[u8; 32]) -> bool {
        for i in 0..32 {
            if a[i] < b[i] {
                return true;
            } else if a[i] > b[i] {
                return false;
            }
        }
        false
    }

    pub fn state(&self) -> &StateManager {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut StateManager {
        &mut self.state
    }

    pub fn generate_witness(
        &mut self,
        transactions: &[Transaction],
        block_number: u64,
        timestamp: u64,
    ) -> Result<crate::proof::ExecutionWitness> {
        use crate::proof::{ExecutionWitness, WitnessAccount};

        let pre_root = self.state.root();
        let mut witness = ExecutionWitness::new(pre_root, block_number, timestamp);

        let affected_addresses = self.collect_affected_addresses(transactions);

        for addr in &affected_addresses {
            let account = self.state.get_account(addr)?;
            let proof = self.state.prove_account(addr)?;
            witness.add_pre_account(*addr, account, proof);
        }

        for tx in transactions {
            match self.execute_transaction(tx) {
                Ok(receipt) => {
                    witness.add_transaction(tx.clone(), receipt);
                }
                Err(e) => {
                    let error_receipt = Receipt {
                        tx_hash: Self::compute_tx_hash(tx),
                        status: ExecutionStatus::Revert,
                        gas_used: tx.estimated_gas(),
                        logs: vec![],
                        output: format!("Error: {}", e).into_bytes(),
                    };
                    witness.add_transaction(tx.clone(), error_receipt);
                }
            }
        }

        let post_root = self.state.root();

        for addr in &affected_addresses {
            let account = self.state.get_account(addr)?;
            let proof = self.state.prove_account(addr)?;
            witness.add_post_account(*addr, account, proof);
        }

        witness.finalize(post_root);

        Ok(witness)
    }

    fn collect_affected_addresses(&self, transactions: &[Transaction]) -> Vec<Address> {
        use std::collections::HashSet;

        let mut addresses = HashSet::new();

        for tx in transactions {
            addresses.insert(tx.from());

            match tx {
                Transaction::Transfer(t) => {
                    addresses.insert(t.to);
                }
                Transaction::ContractCall(t) => {
                    addresses.insert(t.contract);
                }
                Transaction::ContractCreate(t) => {
                    let deployer_nonce = 0;
                    let contract_addr = Self::compute_contract_address(&t.deployer, deployer_nonce);
                    addresses.insert(contract_addr);
                }
            }
        }

        addresses.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Database;
    use tempfile::TempDir;

    fn create_test_processor() -> (Processor, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let db = Database::new(temp_dir.path()).unwrap();
        let state = StateManager::new(db);
        let processor = Processor::new(state);
        (processor, temp_dir)
    }

    fn test_address(byte: u8) -> Address {
        [byte; 20]
    }

    fn test_u256(value: u64) -> [u8; 32] {
        let mut result = [0u8; 32];
        result[24..].copy_from_slice(&value.to_be_bytes());
        result
    }

    #[test]
    fn test_execute_simple_transfer() {
        let (mut processor, _temp) = create_test_processor();

        let sender = test_address(1);
        let receiver = test_address(2);

        let mut sender_account = Account::new_eoa();
        sender_account.balance = test_u256(100_000);
        sender_account.nonce = 0;
        processor.state.update_account(&sender, sender_account).unwrap();

        let tx = Transaction::Transfer(TransferTx {
            from: sender,
            to: receiver,
            value: test_u256(100),
            nonce: 0,
            signature: vec![0u8; 65],
        });

        let receipt = processor.execute_transaction(&tx).unwrap();

        assert_eq!(receipt.status, ExecutionStatus::Success);
        assert_eq!(receipt.gas_used, 21_000);

        let sender_after = processor.state.get_account(&sender).unwrap();
        let receiver_after = processor.state.get_account(&receiver).unwrap();

        assert_eq!(receiver_after.balance, test_u256(100));
        assert_eq!(sender_after.nonce, 1);
    }

    #[test]
    fn test_validate_nonce() {
        let (mut processor, _temp) = create_test_processor();

        let sender = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(1000);
        account.nonce = 5;
        processor.state.update_account(&sender, account).unwrap();

        let tx = Transaction::Transfer(TransferTx {
            from: sender,
            to: test_address(2),
            value: test_u256(100),
            nonce: 3,
            signature: vec![0u8; 65],
        });

        let result = processor.execute_transaction(&tx);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("nonce"));
    }

    #[test]
    fn test_insufficient_balance() {
        let (mut processor, _temp) = create_test_processor();

        let sender = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(10);
        account.nonce = 0;
        processor.state.update_account(&sender, account).unwrap();

        let tx = Transaction::Transfer(TransferTx {
            from: sender,
            to: test_address(2),
            value: test_u256(1000),
            nonce: 0,
            signature: vec![0u8; 65],
        });

        let result = processor.execute_transaction(&tx);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("balance"));
    }

    #[test]
    fn test_gas_deduction() {
        let (mut processor, _temp) = create_test_processor();

        let sender = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(100_000);
        account.nonce = 0;
        processor.state.update_account(&sender, account).unwrap();

        let tx = Transaction::Transfer(TransferTx {
            from: sender,
            to: test_address(2),
            value: test_u256(50_000),
            nonce: 0,
            signature: vec![0u8; 65],
        });

        processor.execute_transaction(&tx).unwrap();

        let sender_after = processor.state.get_account(&sender).unwrap();
        let expected_balance = 100_000 - 50_000 - 21_000;
        assert_eq!(sender_after.balance, test_u256(expected_balance));
    }

    #[test]
    fn test_receipt_generation() {
        let (mut processor, _temp) = create_test_processor();

        let sender = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(100_000);
        processor.state.update_account(&sender, account).unwrap();

        let tx = Transaction::Transfer(TransferTx {
            from: sender,
            to: test_address(2),
            value: test_u256(100),
            nonce: 0,
            signature: vec![0u8; 65],
        });

        let receipt = processor.execute_transaction(&tx).unwrap();

        assert_eq!(receipt.status, ExecutionStatus::Success);
        assert_eq!(receipt.gas_used, 21_000);
        assert_eq!(receipt.tx_hash.len(), 32);
    }

    #[test]
    fn test_execute_block() {
        let (mut processor, _temp) = create_test_processor();

        let sender = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(1_000_000);
        processor.state.update_account(&sender, account).unwrap();

        let txs = vec![
            Transaction::Transfer(TransferTx {
                from: sender,
                to: test_address(2),
                value: test_u256(100),
                nonce: 0,
                signature: vec![0u8; 65],
            }),
            Transaction::Transfer(TransferTx {
                from: sender,
                to: test_address(3),
                value: test_u256(200),
                nonce: 1,
                signature: vec![0u8; 65],
            }),
        ];

        let receipts = processor.execute_block(&txs).unwrap();

        assert_eq!(receipts.len(), 2);
        assert!(receipts.iter().all(|r| r.status == ExecutionStatus::Success));
    }

    #[test]
    fn test_contract_create() {
        let (mut processor, _temp) = create_test_processor();

        let deployer = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(1_000_000);
        processor.state.update_account(&deployer, account).unwrap();

        let bytecode = vec![0x60, 0x80, 0x60, 0x40];

        let tx = Transaction::ContractCreate(ContractCreateTx {
            deployer,
            bytecode: bytecode.clone(),
            constructor_args: vec![],
            value: [0u8; 32],
            nonce: 0,
            signature: vec![0u8; 65],
        });

        let receipt = processor.execute_transaction(&tx).unwrap();

        assert_eq!(receipt.status, ExecutionStatus::Success);
        assert_eq!(receipt.output.len(), 20);

        let contract_addr: Address = receipt.output[..20].try_into().unwrap();
        let code = processor.state.get_code(&contract_addr).unwrap();
        assert_eq!(code, bytecode);
    }

    #[test]
    fn test_contract_call() {
        let (mut processor, _temp) = create_test_processor();

        let caller = test_address(1);
        let contract_addr = test_address(2);

        let mut caller_account = Account::new_eoa();
        caller_account.balance = test_u256(1_000_000);
        processor.state.update_account(&caller, caller_account).unwrap();

        let contract_account = Account::new_contract([0xFF; 32]);
        processor.state.update_account(&contract_addr, contract_account).unwrap();

        let tx = Transaction::ContractCall(ContractCallTx {
            caller,
            contract: contract_addr,
            calldata: vec![0x12, 0x34, 0x56, 0x78],
            value: [0u8; 32],
            gas_limit: 100_000,
            nonce: 0,
            signature: vec![0u8; 65],
        });

        let receipt = processor.execute_transaction(&tx).unwrap();

        assert_eq!(receipt.status, ExecutionStatus::Success);
        assert!(receipt.output.len() > 0);
    }

    #[test]
    fn test_nonce_increment() {
        let (mut processor, _temp) = create_test_processor();

        let sender = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(100_000);
        account.nonce = 0;
        processor.state.update_account(&sender, account).unwrap();

        let tx = Transaction::Transfer(TransferTx {
            from: sender,
            to: test_address(2),
            value: test_u256(100),
            nonce: 0,
            signature: vec![0u8; 65],
        });

        processor.execute_transaction(&tx).unwrap();

        let sender_after = processor.state.get_account(&sender).unwrap();
        assert_eq!(sender_after.nonce, 1);
    }

    #[test]
    fn test_state_commitment() {
        let (mut processor, _temp) = create_test_processor();

        let root_before = processor.state.root();

        let sender = test_address(1);
        let mut account = Account::new_eoa();
        account.balance = test_u256(100_000);
        processor.state.update_account(&sender, account).unwrap();

        let tx = Transaction::Transfer(TransferTx {
            from: sender,
            to: test_address(2),
            value: test_u256(100),
            nonce: 0,
            signature: vec![0u8; 65],
        });

        processor.execute_transaction(&tx).unwrap();

        let root_after = processor.state.root();
        assert_ne!(root_before, root_after);
    }

    #[test]
    fn test_u256_arithmetic() {
        let mut a = test_u256(100);
        let b = test_u256(50);

        Processor::u256_add(&mut a, &b);
        assert_eq!(a, test_u256(150));

        Processor::u256_sub(&mut a, &b).unwrap();
        assert_eq!(a, test_u256(100));

        let result = Processor::u256_sub(&mut a, &test_u256(200));
        assert!(result.is_err());
    }
}
