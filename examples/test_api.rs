/// API Integration Test
/// This script demonstrates how external components (Sequencer and Submitter) 
/// interact with the Executor API.

use executor::{Batch, SubmitterPayload, Transaction};
use executor::core::TransferTx;

fn main() -> anyhow::Result<()> {
    println!("🔌 Testing Executor API Integration...\n");

    // ========================================================================
    // 1. INPUT: Sequencer -> Executor
    // ========================================================================
    println!("1️⃣  Testing Sequencer Input (Batch API)");

    // Define a transaction
    let tx = Transaction::Transfer(TransferTx {
        from: [1u8; 20],
        to: [2u8; 20],
        value: [0u8; 32],
        nonce: 1,
        signature: vec![0u8; 65],
    });

    // Create a Batch
    let batch = Batch::new(
        1001,               // Batch ID
        1700000000,         // Timestamp
        vec![tx],           // Transactions
    );

    // Simulate serialization (sending over network)
    let batch_bytes = batch.to_bytes()?;
    println!("   ✅ Batch Serialized: {} bytes", batch_bytes.len());

    // Simulate Executor receiving it
    let received_batch = Batch::from_bytes(&batch_bytes)?;
    println!("   ✅ Executor Received Batch #{}", received_batch.id);
    println!("   ✅ Transaction Count: {}", received_batch.transactions.len());

    assert_eq!(batch.id, received_batch.id);

    // ========================================================================
    // 2. OUTPUT: Executor -> Submitter
    // ========================================================================
    println!("\n2️⃣  Testing Submitter Output (Payload API)");

    // Create a mock payload (what the Executor produces)
    let payload = SubmitterPayload::new(
        vec![0xAA; 128],    // ZK Proof (dummy)
        vec![0xBB; 64],     // Journal (dummy)
        batch_bytes.clone(),// DA Data (raw batch)
        1001,               // Block Number
        1,                  // Tx Count
    );

    // Simulate serialization (sending to Submitter)
    let payload_bytes = bincode::serialize(&payload)?;
    println!("   ✅ Payload Serialized: {} bytes", payload_bytes.len());

    // Simulate Submitter receiving it
    let received_payload: SubmitterPayload = bincode::deserialize(&payload_bytes)?;
    println!("   ✅ Submitter Received Payload");
    println!("   ✅ Block Number: {}", received_payload.block_number);
    println!("   ✅ Proof Size: {} bytes", received_payload.proof.len());
    println!("   ✅ DA Data Size: {} bytes", received_payload.batch_data.len());

    assert_eq!(payload.block_number, received_payload.block_number);
    assert_eq!(payload.proof, received_payload.proof);

    println!("\n🎉 API Test Passed! Integration structures are working correctly.");
    Ok(())
}
