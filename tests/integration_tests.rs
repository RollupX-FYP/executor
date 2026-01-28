use executor::{Database, StateManager, Processor, ExecutionWitness};
use executor::core::{Transaction, TransferTx, Account};
use tempfile::TempDir;

fn create_test_setup() -> (Processor, TempDir) {
    let temp_dir = TempDir::new().unwrap();
    let db = Database::new(temp_dir.path()).unwrap();
    let state = StateManager::new(db);
    let processor = Processor::new(state);
    (processor, temp_dir)
}

fn test_address(byte: u8) -> [u8; 20] {
    [byte; 20]
}

fn test_u256(value: u64) -> [u8; 32] {
    let mut result = [0u8; 32];
    result[24..].copy_from_slice(&value.to_be_bytes());
    result
}

#[test]
fn test_end_to_end_single_transfer() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    let receiver = test_address(2);

    let mut sender_account = Account::new_eoa();
    sender_account.balance = test_u256(1_000_000);
    processor.state_mut().update_account(&sender, sender_account).unwrap();

    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: receiver,
        value: test_u256(100),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 1234567890).unwrap();

    witness.verify_integrity().unwrap();
    assert_eq!(witness.transaction_count(), 1);
    assert_eq!(witness.successful_transactions(), 1);
    assert_eq!(witness.block_number, 1);
    assert_eq!(witness.timestamp, 1234567890);
    
    assert!(witness.pre_accounts.len() >= 2);
    assert!(witness.post_accounts.len() >= 2);
    assert_ne!(witness.pre_state_root, witness.post_state_root);
}

#[test]
fn test_end_to_end_multi_transfer() {
    let (mut processor, _temp) = create_test_setup();

    let addr1 = test_address(1);
    let addr2 = test_address(2);
    let addr3 = test_address(3);

    let mut acc1 = Account::new_eoa();
    acc1.balance = test_u256(1_000_000);
    processor.state_mut().update_account(&addr1, acc1).unwrap();

    let txs = vec![
        Transaction::Transfer(TransferTx {
            from: addr1,
            to: addr2,
            value: test_u256(100),
            nonce: 0,
            signature: vec![0u8; 65],
        }),
        Transaction::Transfer(TransferTx {
            from: addr1,
            to: addr3,
            value: test_u256(200),
            nonce: 1,
            signature: vec![0u8; 65],
        }),
    ];

    let witness = processor.generate_witness(&txs, 10, 9999999999).unwrap();

    witness.verify_integrity().unwrap();
    assert_eq!(witness.transaction_count(), 2);
    assert_eq!(witness.successful_transactions(), 2);
    assert_eq!(witness.total_gas_used(), 42_000);

    let final_sender = processor.state_mut().get_account(&addr1).unwrap();
    assert_eq!(final_sender.nonce, 2);
}

#[test]
fn test_witness_serialization_roundtrip() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    let mut account = Account::new_eoa();
    account.balance = test_u256(1_000_000);
    processor.state_mut().update_account(&sender, account).unwrap();

    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: test_address(2),
        value: test_u256(100),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    let serialized = witness.serialize().unwrap();
    let deserialized = ExecutionWitness::deserialize(&serialized).unwrap();

    assert_eq!(deserialized.pre_state_root, witness.pre_state_root);
    assert_eq!(deserialized.post_state_root, witness.post_state_root);
    assert_eq!(deserialized.transaction_count(), witness.transaction_count());
    assert_eq!(deserialized.block_number, witness.block_number);
}

#[test]
fn test_witness_with_failed_transaction() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    let mut account = Account::new_eoa();
    account.balance = test_u256(100);
    processor.state_mut().update_account(&sender, account).unwrap();

    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: test_address(2),
        value: test_u256(1_000_000),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    assert_eq!(witness.transaction_count(), 1);
    assert_eq!(witness.successful_transactions(), 0);
}

#[test]
fn test_state_consistency() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    let receiver = test_address(2);

    let mut sender_account = Account::new_eoa();
    sender_account.balance = test_u256(1_000_000);
    processor.state_mut().update_account(&sender, sender_account).unwrap();

    let initial_root = processor.state().root();

    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: receiver,
        value: test_u256(500),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    assert_eq!(witness.pre_state_root, initial_root);
    assert_eq!(witness.post_state_root, processor.state().root());
    assert_ne!(witness.pre_state_root, witness.post_state_root);
}
