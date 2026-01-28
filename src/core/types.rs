use serde::{Deserialize, Serialize};

pub type Address = [u8; 20];
pub type Hash = [u8; 32];
pub type Signature = Vec<u8>;
pub type U256 = [u8; 32];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Transaction {
    Transfer(TransferTx),
    ContractCall(ContractCallTx),
    ContractCreate(ContractCreateTx),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransferTx {
    pub from: Address,
    pub to: Address,
    pub value: U256,
    pub nonce: u64,
    pub signature: Signature,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContractCallTx {
    pub caller: Address,
    pub contract: Address,
    pub calldata: Vec<u8>,
    pub value: U256,
    pub gas_limit: u64,
    pub nonce: u64,
    pub signature: Signature,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContractCreateTx {
    pub deployer: Address,
    pub bytecode: Vec<u8>,
    pub constructor_args: Vec<u8>,
    pub value: U256,
    pub nonce: u64,
    pub signature: Signature,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub balance: U256,
    pub nonce: u64,
    pub code_hash: Hash,
    pub storage_root: Hash,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub number: u64,
    pub timestamp: u64,
    pub transactions: Vec<Transaction>,
    pub state_root: Hash,
    pub prev_hash: Hash,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub tx_hash: Hash,
    pub status: ExecutionStatus,
    pub gas_used: u64,
    pub logs: Vec<Log>,
    pub output: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ExecutionStatus {
    Success,
    Revert,
    OutOfGas,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Log {
    pub address: Address,
    pub topics: Vec<Hash>,
    pub data: Vec<u8>,
}

impl Transaction {
    pub fn from(&self) -> Address {
        match self {
            Transaction::Transfer(tx) => tx.from,
            Transaction::ContractCall(tx) => tx.caller,
            Transaction::ContractCreate(tx) => tx.deployer,
        }
    }
    
    pub fn nonce(&self) -> u64 {
        match self {
            Transaction::Transfer(tx) => tx.nonce,
            Transaction::ContractCall(tx) => tx.nonce,
            Transaction::ContractCreate(tx) => tx.nonce,
        }
    }
    
    pub fn signature(&self) -> &Signature {
        match self {
            Transaction::Transfer(tx) => &tx.signature,
            Transaction::ContractCall(tx) => &tx.signature,
            Transaction::ContractCreate(tx) => &tx.signature,
        }
    }
    
    pub fn estimated_gas(&self) -> u64 {
        match self {
            Transaction::Transfer(_) => 21_000,
            Transaction::ContractCall(tx) => tx.gas_limit,
            Transaction::ContractCreate(tx) => {
                32_000 + (tx.bytecode.len() as u64 * 200)
            }
        }
    }
    
    pub fn complexity(&self) -> TxComplexity {
        match self {
            Transaction::Transfer(_) => TxComplexity::Simple,
            Transaction::ContractCall(tx) => {
                if tx.gas_limit < 100_000 {
                    TxComplexity::Medium
                } else {
                    TxComplexity::Complex
                }
            }
            Transaction::ContractCreate(_) => TxComplexity::Complex,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TxComplexity {
    Simple,
    Medium,
    Complex,
}

impl Account {
    pub fn new_eoa() -> Self {
        Self {
            balance: [0u8; 32],
            nonce: 0,
            code_hash: [0u8; 32],
            storage_root: [0u8; 32],
        }
    }
    
    pub fn new_contract(code_hash: Hash) -> Self {
        Self {
            balance: [0u8; 32],
            nonce: 0,
            code_hash,
            storage_root: [0u8; 32],
        }
    }
    
    pub fn is_contract(&self) -> bool {
        self.code_hash != [0u8; 32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    fn test_address(byte: u8) -> Address {
        [byte; 20]
    }
    
    fn test_u256(value: u64) -> U256 {
        let mut result = [0u8; 32];
        result[24..].copy_from_slice(&value.to_be_bytes());
        result
    }
    
    #[test]
    fn test_transfer_creation() {
        let tx = Transaction::Transfer(TransferTx {
            from: test_address(1),
            to: test_address(2),
            value: test_u256(100),
            nonce: 0,
            signature: vec![0u8; 65],
        });
        
        assert_eq!(tx.from(), test_address(1));
        assert_eq!(tx.nonce(), 0);
        assert_eq!(tx.estimated_gas(), 21_000);
        assert_eq!(tx.complexity(), TxComplexity::Simple);
    }
    
    #[test]
    fn test_contract_call_creation() {
        let calldata = vec![0x12, 0x34, 0x56, 0x78];
        
        let tx = Transaction::ContractCall(ContractCallTx {
            caller: test_address(1),
            contract: test_address(0xFF),
            calldata,
            value: test_u256(0),
            gas_limit: 150_000,
            nonce: 5,
            signature: vec![0u8; 65],
        });
        
        assert_eq!(tx.from(), test_address(1));
        assert_eq!(tx.nonce(), 5);
        assert_eq!(tx.estimated_gas(), 150_000);
        assert_eq!(tx.complexity(), TxComplexity::Complex);
    }
    
    #[test]
    fn test_account_types() {
        let eoa = Account::new_eoa();
        assert!(!eoa.is_contract());
        
        let contract = Account::new_contract([0xFF; 32]);
        assert!(contract.is_contract());
    }
}
