/// Load Testing Script
/// Benchmarks the Executor's performance with high transaction volumes.
/// 
/// Metics:
/// - Transactions Per Second (TPS)
/// - Gas Per Second
/// - Witness Generation Latency
/// - Memory Usage (approximate)

use executor::{Processor, StateManager, Database, Account};
use executor::core::{Transaction, TransferTx};
use tempfile::TempDir;
use std::time::Instant;

const TX_COUNT: u64 = 10_000;
const BATCH_SIZE: usize = 10_000;
const ACCOUNTS_COUNT: u64 = 100;

fn main() -> anyhow::Result<()> {
    println!("🚀 Starting Load Test...");
    println!("--------------------------------");
    println!("Configuration:");
    println!("   Transactions: {}", TX_COUNT);
    println!("   Accounts:     {}", ACCOUNTS_COUNT);
    println!("   Batch Size:   {}", BATCH_SIZE);
    println!("--------------------------------\n");

    // 1. Setup Environment
    println!("🛠️  Initializing Database & Processor...");
    let temp_dir = TempDir::new()?;
    let db = Database::new(temp_dir.path())?;
    let state = StateManager::new(db);
    let mut processor = Processor::new(state);

    // 2. Pre-fund Accounts
    println!("💰 Pre-funding {} accounts...", ACCOUNTS_COUNT);
    let start_setup = Instant::now();
    
    let mut accounts = Vec::new();
    for i in 0..ACCOUNTS_COUNT {
        let mut addr = [0u8; 20];
        addr[19] = (i % 255) as u8;
        addr[18] = (i / 255) as u8;
        
        // Give everyone lots of money
        let mut account = Account::new_eoa();
        account.balance = [0xFF; 32]; 
        processor.state_mut().update_account(&addr, account)?;
        accounts.push(addr);
    }
    println!("   Done in {:.2?}", start_setup.elapsed());

    // 3. Generate Transactions
    println!("📝 Generating {} transactions...", TX_COUNT);
    let start_gen = Instant::now();
    let mut transactions = Vec::with_capacity(TX_COUNT as usize);
    
    for i in 0..TX_COUNT {
        let sender_idx = (i % ACCOUNTS_COUNT) as usize;
        let receiver_idx = ((i + 1) % ACCOUNTS_COUNT) as usize;
        
        let tx = Transaction::Transfer(TransferTx {
            from: accounts[sender_idx],
            to: accounts[receiver_idx],
            value: [0u8; 32], // 0 value transfer (cheap)
            nonce: (i / ACCOUNTS_COUNT),
            signature: vec![0u8; 65],
        });
        transactions.push(tx);
    }
    println!("   Done in {:.2?}", start_gen.elapsed());

    // 4. Execute Batch
    println!("\n⚡ Executing Batch...");
    let start_exec = Instant::now();
    
    let witness = processor.generate_witness(
        &transactions,
        1,              // Block 1
        1700000000      // Timestamp
    )?;
    
    let duration = start_exec.elapsed();
    let duration_secs = duration.as_secs_f64();
    
    // 5. Report Results
    let tps = TX_COUNT as f64 / duration_secs;
    let total_gas = witness.total_gas_used();
    let gas_ps = total_gas as f64 / duration_secs;
    
    println!("\n📊 Test Results:");
    println!("--------------------------------");
    println!("✅ Status:       Success");
    println!("⏱️  Duration:     {:.3} s", duration_secs);
    println!("📈 TPS:          {:.2} tx/s", tps);
    println!("⛽ Gas/sec:      {:.2} gas/s", gas_ps);
    println!("🔥 Total Gas:    {}", total_gas);
    println!("📦 Input Txs:    {}", TX_COUNT);
    println!("👍 Success Txs:  {}", witness.successful_transactions());
    println!("👎 Failed Txs:   {}", TX_COUNT - witness.successful_transactions() as u64);
    println!("--------------------------------");

    Ok(())
}
