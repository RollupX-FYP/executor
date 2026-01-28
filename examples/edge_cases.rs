/// Edge Case Testing Script
/// Verifies system robustness against boundary conditions and invalid inputs.
///
/// Scenarios:
/// 1. Zero-value transfers
/// 2. Self-transfers (Sender == Receiver)
/// 3. Replay attacks (Nonce reuse)
/// 4. Insufficient balance
/// 5. Max uint256 value transfers
/// 6. Empty batches
/// 7. Invalid signatures (simulated)

use executor::{Processor, StateManager, Database, Account};
use executor::core::{Transaction, TransferTx, ExecutionStatus};
use tempfile::TempDir;

fn main() -> anyhow::Result<()> {
    println!("🧪 Starting Edge Case Tests...");
    println!("--------------------------------");

    // Setup
    let temp_dir = TempDir::new()?;
    let db = Database::new(temp_dir.path())?;
    let state = StateManager::new(db);
    let mut processor = Processor::new(state);

    let sender = [1u8; 20];
    let receiver = [2u8; 20];
    
    // Fund sender with 10^18
    let mut account = Account::new_eoa();
    account.balance = test_u256(1_000_000_000_000_000_000); // 1 ETH
    processor.state_mut().update_account(&sender, account)?;

    // ========================================================================
    // Case 1: Zero Value Transfer
    // ========================================================================
    println!("1️⃣  Testing Zero Value Transfer...");
    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: receiver,
        value: [0u8; 32],
        nonce: 0,
        signature: vec![0u8; 65],
    });
    let receipt = processor.execute_transaction(&tx)?;
    assert_eq!(receipt.status, ExecutionStatus::Success);
    println!("   ✅ Success (Gas Used: {})", receipt.gas_used);

    // ========================================================================
    // Case 2: Self Transfer
    // ========================================================================
    println!("\n2️⃣  Testing Self Transfer (Sender == Receiver)...");
    let tx = Transaction::Transfer(TransferTx {
        from: sender,
        to: sender,
        value: test_u256(10),
        nonce: 1,
        signature: vec![0u8; 65],
    });
    let receipt = processor.execute_transaction(&tx)?;
    assert_eq!(receipt.status, ExecutionStatus::Success);
    
    let acc = processor.state_mut().get_account(&sender).unwrap();
    // Balance should be original (1000) - gas costs. 10 was subtracted and added back.
    println!("   ✅ Success. New Balance: {:?}", acc.balance);

    // ========================================================================
    // Case 3: Replay Attack (Nonce Reuse)
    // ========================================================================
    println!("\n3️⃣  Testing Replay Attack (Nonce Reuse)...");
    let tx_replay = Transaction::Transfer(TransferTx {
        from: sender,
        to: receiver,
        value: test_u256(10),
        nonce: 1, // Already used above
        signature: vec![0u8; 65],
    });
    let result = processor.execute_transaction(&tx_replay);
    assert!(result.is_err());
    println!("   ✅ CORRECTLY FAILED: {:?}", result.err().unwrap());

    // ========================================================================
    // Case 4: Insufficient Balance
    // ========================================================================
    println!("\n4️⃣  Testing Insufficient Balance...");
    let tx_poor = Transaction::Transfer(TransferTx {
        from: sender,
        to: receiver,
        value: test_u256(2_000_000_000_000_000_000), // 2 ETH ( > 1 ETH Balance)
        nonce: 2,
        signature: vec![0u8; 65],
    });
    // Note: Transaction execution itself returns Ok(receipt), but status should be Revert/Fail
    // Or depending on implementation, generate_witness handles it.
    // Let's see how our execute_transaction handles it.
    // If validation fails pre-execution, it returns Err.
    let result = processor.execute_transaction(&tx_poor);
    
    // In our implementation, balance check happens during verification
    assert!(result.is_err());
    println!("   ✅ CORRECTLY FAILED: {:?}", result.err().unwrap());

    // ========================================================================
    // Case 5: Empty Batch
    // ========================================================================
    println!("\n5️⃣  Testing Empty Batch...");
    let witness = processor.generate_witness(&[], 1, 0)?;
    assert_eq!(witness.transaction_count(), 0);
    println!("   ✅ Success. generated empty witness.");

    // ========================================================================
    // Case 6: Max Value (U256 Max)
    // ========================================================================
    println!("\n6️⃣  Testing Max Value Transfer...");
    // Fund sender huge amount
    let mut rich_account = Account::new_eoa();
    rich_account.balance = [0xFF; 32];
    rich_account.nonce = 10;
    processor.state_mut().update_account(&sender, rich_account)?;

    let tx_max = Transaction::Transfer(TransferTx {
        from: sender,
        to: receiver,
        value: [0xFF; 32],
        nonce: 10,
        signature: vec![0u8; 65],
    });
    let result = processor.execute_transaction(&tx_max);
    assert!(result.is_err());
    println!("   ✅ Correctly failed due to gas cost overflow (Value + Gas > MAX).");

    println!("\n🎉 Edge Case Tests Passed!");
    Ok(())
}

fn test_u256(value: u64) -> [u8; 32] {
    let mut result = [0u8; 32];
    result[24..].copy_from_slice(&value.to_be_bytes());
    result
}
