/// Complete end-to-end integration tests
/// Tests the full pipeline: Execution → Witness → Proof → Verification

use executor::{Database, StateManager, Processor, ProofGenerator, PublicOutputs, ExecutionWitness};
use executor::core::{Transaction, TransferTx, ContractCallTx, ContractCreateTx, Account, ExecutionStatus};
use tempfile::TempDir;

// ============================================================================
// Test Helpers
// ============================================================================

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

fn setup_account(processor: &mut Processor, addr: &[u8; 20], balance: u64) {
    let mut account = Account::new_eoa();
    account.balance = test_u256(balance);
    processor.state_mut().update_account(addr, account).unwrap();
}

// ============================================================================
// End-to-End Pipeline Tests
// ============================================================================

#[test]
fn test_e2e_single_transfer_complete_pipeline() {
    let (mut processor, _temp) = create_test_setup();

    // Setup: Fund sender
    let sender = test_address(1);
    let receiver = test_address(2);
    setup_account(&mut processor, &sender, 1_000_000);

    // Create transaction
    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: receiver,
        value: test_u256(100),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    // Step 1: Generate witness
    let witness = processor.generate_witness(&[tx], 100, 1234567890).unwrap();

    // Verify witness properties
    assert_eq!(witness.transaction_count(), 1);
    assert_eq!(witness.successful_transactions(), 1);
    assert_eq!(witness.block_number, 100);
    assert_eq!(witness.timestamp, 1234567890);

    // Step 2: Generate proof
    let generator = ProofGenerator::new();
    let (journal, proof) = generator.generate_proof(&witness).unwrap();

    // Verify journal size
    assert_eq!(journal.len(), 64);

    // Step 3: Parse public outputs
    let outputs = PublicOutputs::from_journal(&journal).unwrap();
    assert_eq!(outputs.post_state_root, witness.post_state_root);
    assert_eq!(outputs.block_number, 100);
    assert_eq!(outputs.transaction_count, 1);
    assert_eq!(outputs.total_gas_used, 21_000);
    assert_eq!(outputs.successful_transactions, 1);

    // Step 4: Verify proof
    let image_id = [0u8; 32];
    let verified_outputs = generator.verify_proof(&proof, &image_id).unwrap();
    
    // Step 5: Validate outputs match
    assert_eq!(verified_outputs.post_state_root, outputs.post_state_root);
    verified_outputs.verify_against_witness(&witness).unwrap();
}

#[test]
fn test_e2e_multi_transaction_block() {
    let (mut processor, _temp) = create_test_setup();

    let addr1 = test_address(1);
    let addr2 = test_address(2);
    let addr3 = test_address(3);
    let addr4 = test_address(4);

    // Setup multiple funded accounts
    setup_account(&mut processor, &addr1, 1_000_000);
    setup_account(&mut processor, &addr2, 500_000);

    // Create multiple transactions
    let txs = vec![
        Transaction::Transfer(TransferTx {
            from: addr1,
            to: addr2,
            value: test_u256(1000),
            nonce: 0,
            signature: vec![0u8; 65],
        }),
        Transaction::Transfer(TransferTx {
            from: addr1,
            to: addr3,
            value: test_u256(2000),
            nonce: 1,
            signature: vec![0u8; 65],
        }),
        Transaction::Transfer(TransferTx {
            from: addr2,
            to: addr4,
            value: test_u256(500),
            nonce: 0,
            signature: vec![0u8; 65],
        }),
    ];

    // Generate witness
    let witness = processor.generate_witness(&txs, 200, 9999999999).unwrap();

    // Verify witness
    assert_eq!(witness.transaction_count(), 3);
    assert_eq!(witness.successful_transactions(), 3);
    assert_eq!(witness.total_gas_used(), 63_000); // 3 * 21_000

    // Generate and verify proof
    let generator = ProofGenerator::new();
    let outputs = generator.prove_and_verify(&witness, &[0u8; 32]).unwrap();

    assert_eq!(outputs.transaction_count, 3);
    assert_eq!(outputs.successful_transactions, 3);
    assert_eq!(outputs.total_gas_used, 63_000);
}

#[test]
fn test_e2e_mixed_success_and_failure() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    setup_account(&mut processor, &sender, 50_000);

    // Transaction 1: Success (affordable)
    // Transaction 2: Failure (insufficient balance)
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
            value: test_u256(1_000_000), // Too much!
            nonce: 1,
            signature: vec![0u8; 65],
        }),
    ];

    let witness = processor.generate_witness(&txs, 1, 0).unwrap();

    // Verify mixed results
    assert_eq!(witness.transaction_count(), 2);
    assert_eq!(witness.successful_transactions(), 1); // Only first tx succeeds

    // Generate proof
    let generator = ProofGenerator::new();
    let outputs = generator.prove_and_verify(&witness, &[0u8; 32]).unwrap();

    assert_eq!(outputs.successful_transactions, 1);
}

#[test]
fn test_e2e_contract_deployment() {
    let (mut processor, _temp) = create_test_setup();

    let deployer = test_address(1);
    setup_account(&mut processor, &deployer, 10_000_000);

    let bytecode = vec![0x60, 0x80, 0x60, 0x40, 0x52]; // Mock EVM bytecode

    let tx = Transaction::ContractCreate(ContractCreateTx {
        deployer,
        bytecode: bytecode.clone(),
        constructor_args: vec![],
        value: [0u8; 32],
        nonce: 0,
        signature: vec![0u8; 65],
    });

    // Execute and generate witness
    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    // Verify contract deployment
    assert_eq!(witness.successful_transactions(), 1);
    let gas_used = 32_000 + (bytecode.len() as u64 * 200);
    assert_eq!(witness.total_gas_used(), gas_used);

    // Verify proof
    let generator = ProofGenerator::new();
    let outputs = generator.prove_and_verify(&witness, &[0u8; 32]).unwrap();
    
    assert_eq!(outputs.successful_transactions, 1);
}

#[test]
fn test_e2e_contract_call() {
    let (mut processor, _temp) = create_test_setup();

    let caller = test_address(1);
    let contract = test_address(2);

    setup_account(&mut processor, &caller, 10_000_000);

    // Create contract account
    let contract_account = Account::new_contract([0xFF; 32]);
    processor.state_mut().update_account(&contract, contract_account).unwrap();

    let tx = Transaction::ContractCall(ContractCallTx {
        caller,
        contract,
        calldata: vec![0x12, 0x34, 0x56, 0x78], // Function selector + args
        value: [0u8; 32],
        gas_limit: 100_000,
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    assert_eq!(witness.successful_transactions(), 1);
    assert_eq!(witness.total_gas_used(), 100_000);

    // Verify proof
    let generator = ProofGenerator::new();
    let outputs = generator.prove_and_verify(&witness, &[0u8; 32]).unwrap();
    
    assert_eq!(outputs.total_gas_used, 100_000);
}

// ============================================================================
// State Consistency Tests
// ============================================================================

#[test]
fn test_state_roots_change_on_successful_tx() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    setup_account(&mut processor, &sender, 1_000_000);

    let pre_root = processor.state().root();

    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: test_address(2),
        value: test_u256(100),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    // Roots should be different
    assert_ne!(witness.pre_state_root, witness.post_state_root);
    assert_eq!(witness.pre_state_root, pre_root);
    assert_eq!(witness.post_state_root, processor.state().root());
}

#[test]
fn test_nonce_increments_correctly() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    setup_account(&mut processor, &sender, 1_000_000);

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

    let witness = processor.generate_witness(&txs, 1, 0).unwrap();

    // Both should succeed
    assert_eq!(witness.successful_transactions(), 2);

    // Check final nonce
    let final_account = processor.state_mut().get_account(&sender).unwrap();
    assert_eq!(final_account.nonce, 2);
}

// ============================================================================
// Serialization Tests
// ============================================================================

#[test]
fn test_witness_serialization_roundtrip() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    setup_account(&mut processor, &sender, 1_000_000);

    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: test_address(2),
        value: test_u256(1000),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    // Serialize
    let serialized = witness.serialize().unwrap();

    // Deserialize
    let deserialized = ExecutionWitness::deserialize(&serialized).unwrap();

    // Verify all fields match
    assert_eq!(deserialized.pre_state_root, witness.pre_state_root);
    assert_eq!(deserialized.post_state_root, witness.post_state_root);
    assert_eq!(deserialized.block_number, witness.block_number);
    assert_eq!(deserialized.timestamp, witness.timestamp);
    assert_eq!(deserialized.transaction_count(), witness.transaction_count());
    assert_eq!(deserialized.total_gas_used(), witness.total_gas_used());
}

#[test]
fn test_public_outputs_roundtrip() {
    let outputs = PublicOutputs::new(
        [0xAB; 32],
        12345,
        10,
        210_000,
        9,
    );

    let bytes = outputs.to_bytes();
    let parsed = PublicOutputs::from_journal(&bytes).unwrap();

    assert_eq!(parsed.post_state_root, outputs.post_state_root);
    assert_eq!(parsed.block_number, outputs.block_number);
    assert_eq!(parsed.transaction_count, outputs.transaction_count);
    assert_eq!(parsed.total_gas_used, outputs.total_gas_used);
    assert_eq!(parsed.successful_transactions, outputs.successful_transactions);
}

// ============================================================================
// Error Handling Tests
// ============================================================================

#[test]
fn test_invalid_witness_rejected_by_proof_generator() {
    let mut witness = ExecutionWitness::new([0u8; 32], 1, 0);
    // Don't finalize or add required data

    let generator = ProofGenerator::new();
    let result = generator.generate_proof(&witness);

    assert!(result.is_err());
}

#[test]
fn test_outputs_validation_detects_mismatch() {
    let (mut processor, _temp) = create_test_setup();

    let sender = test_address(1);
    setup_account(&mut processor, &sender, 1_000_000);

    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: test_address(2),
        value: test_u256(100),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let witness = processor.generate_witness(&[tx], 1, 0).unwrap();

    // Create outputs with wrong values
    let bad_outputs = PublicOutputs::new(
        [0xFF; 32], // Wrong root
        witness.block_number,
        witness.transaction_count() as u64,
        witness.total_gas_used(),
        witness.successful_transactions() as u64,
    );

    // Should fail validation
    assert!(bad_outputs.verify_against_witness(&witness).is_err());
}

// ============================================================================
// Performance/Stress Tests
// ============================================================================

#[test]
fn test_large_block_processing() {
    let (mut processor, _temp) = create_test_setup();

    // Setup 10 funded accounts
    for i in 1..=10 {
        setup_account(&mut processor, &test_address(i), 10_000_000);
    }

    // Create 50 transactions
    let mut txs = Vec::new();
    for i in 0..50 {
        let sender = test_address((i % 10) + 1);
        let receiver = test_address(((i + 1) % 10) + 11);
        let nonce = i / 10;

        txs.push(Transaction::Transfer(TransferTx {
            from: sender,
            to: receiver,
            value: test_u256(100),
            nonce: nonce as u64,
            signature: vec![0u8; 65],
        }));
    }

    // Generate witness
    let witness = processor.generate_witness(&txs, 1, 0).unwrap();

    // Verify processing
    assert_eq!(witness.transaction_count(), 50);
    assert!(witness.successful_transactions() > 0);

    // Generate proof
    let generator = ProofGenerator::new();
    let outputs = generator.prove_and_verify(&witness, &[0u8; 32]).unwrap();

    assert_eq!(outputs.transaction_count, 50);
}
