use crate::proof::ExecutionWitness;
use anyhow::{Result, Context};
use serde::{Serialize, Deserialize};

/// Public outputs committed by the guest program
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicOutputs {
    pub post_state_root: [u8; 32],
    pub block_number: u64,
    pub transaction_count: u64,
    pub total_gas_used: u64,
    pub successful_transactions: u64,
}

impl PublicOutputs {
    pub fn new(
        post_state_root: [u8; 32],
        block_number: u64,
        transaction_count: u64,
        total_gas_used: u64,
        successful_transactions: u64,
    ) -> Self {
        Self {
            post_state_root,
            block_number,
            transaction_count,
            total_gas_used,
            successful_transactions,
        }
    }

    /// Parse public outputs from journal bytes
    pub fn from_journal(journal: &[u8]) -> Result<Self> {
        if journal.len() < 64 {
            anyhow::bail!("Journal too short: expected at least 64 bytes, got {}", journal.len());
        }

        let mut post_state_root = [0u8; 32];
        post_state_root.copy_from_slice(&journal[0..32]);

        let block_number = u64::from_le_bytes(
            journal[32..40].try_into().context("Invalid block number")?
        );

        let transaction_count = u64::from_le_bytes(
            journal[40..48].try_into().context("Invalid transaction count")?
        );

        let total_gas_used = u64::from_le_bytes(
            journal[48..56].try_into().context("Invalid gas used")?
        );

        let successful_transactions = u64::from_le_bytes(
            journal[56..64].try_into().context("Invalid success count")?
        );

        Ok(Self {
            post_state_root,
            block_number,
            transaction_count,
            total_gas_used,
            successful_transactions,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(64);
        bytes.extend_from_slice(&self.post_state_root);
        bytes.extend_from_slice(&self.block_number.to_le_bytes());
        bytes.extend_from_slice(&self.transaction_count.to_le_bytes());
        bytes.extend_from_slice(&self.total_gas_used.to_le_bytes());
        bytes.extend_from_slice(&self.successful_transactions.to_le_bytes());
        bytes
    }

    pub fn verify_against_witness(&self, witness: &ExecutionWitness) -> Result<()> {
        if self.post_state_root != witness.post_state_root {
            anyhow::bail!("Post-state root mismatch");
        }

        if self.block_number != witness.block_number {
            anyhow::bail!("Block number mismatch");
        }

        if self.transaction_count != witness.transactions.len() as u64 {
            anyhow::bail!("Transaction count mismatch");
        }

        let expected_gas: u64 = witness.receipts.iter().map(|r| r.gas_used).sum();
        if self.total_gas_used != expected_gas {
            anyhow::bail!("Total gas mismatch: expected {}, got {}", expected_gas, self.total_gas_used);
        }

        let expected_success = witness.successful_transactions() as u64;
        if self.successful_transactions != expected_success {
            anyhow::bail!("Success count mismatch: expected {}, got {}", expected_success, self.successful_transactions);
        }

        Ok(())
    }
}

/// Mock proof generator for development/testing
/// In production, this would use risc0_zkvm::default_prover()
pub struct ProofGenerator {
    // In production: prover: Box<dyn risc0_zkvm::Prover>
}

impl ProofGenerator {
    pub fn new() -> Self {
        Self {}
    }

    /// Generate a proof for the given witness
    /// Returns (journal, proof_bytes)
    pub fn generate_proof(&self, witness: &ExecutionWitness) -> Result<(Vec<u8>, Vec<u8>)> {
        // Verify witness integrity first
        witness.verify_integrity()
            .map_err(|e| anyhow::anyhow!("Witness integrity check failed: {}", e))?;

        // In production, this would:
        // 1. Build ExecutorEnv with witness
        // 2. Call prover.prove(env, GUEST_ELF)
        // 3. Extract receipt and journal
        
        // For now, return mock outputs
        let outputs = PublicOutputs::new(
            witness.post_state_root,
            witness.block_number,
            witness.transactions.len() as u64,
            witness.total_gas_used(),
            witness.successful_transactions() as u64,
        );

        let journal = outputs.to_bytes();
        
        // Mock proof (in production, this would be the actual zkVM receipt)
        let proof = bincode::serialize(witness)
            .context("Failed to serialize witness as mock proof")?;

        Ok((journal, proof))
    }

    /// Verify a proof and extract public outputs
    pub fn verify_proof(&self, proof: &[u8], _image_id: &[u8; 32]) -> Result<PublicOutputs> {
        // In production, this would:
        // 1. Deserialize receipt
        // 2. Call receipt.verify(image_id)
        // 3. Extract and return journal

        // For now, deserialize mock proof (witness) and extract outputs
        let witness: ExecutionWitness = bincode::deserialize(proof)
            .context("Failed to deserialize mock proof")?;

        witness.verify_integrity()
            .map_err(|e| anyhow::anyhow!("Witness integrity check failed: {}", e))?;

        let outputs = PublicOutputs::new(
            witness.post_state_root,
            witness.block_number,
            witness.transactions.len() as u64,
            witness.total_gas_used(),
            witness.successful_transactions() as u64,
        );

        Ok(outputs)
    }

    /// Generate proof and verify it in one step
    pub fn prove_and_verify(
        &self,
        witness: &ExecutionWitness,
        image_id: &[u8; 32],
    ) -> Result<PublicOutputs> {
        let (_journal, proof) = self.generate_proof(witness)?;
        self.verify_proof(&proof, image_id)
    }
}

impl Default for ProofGenerator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{Transaction, TransferTx, Receipt, ExecutionStatus};

    fn test_hash(byte: u8) -> [u8; 32] {
        [byte; 32]
    }

    fn test_address(byte: u8) -> [u8; 20] {
        [byte; 20]
    }

    fn create_test_witness() -> ExecutionWitness {
        let mut witness = ExecutionWitness::new(test_hash(0), 100, 1234567890);

        // Add pre-account
        witness.add_pre_account(
            test_address(1),
            crate::core::Account::new_eoa(),
            vec![1, 2, 3],
        );

        // Add transaction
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

        // Add post-account
        witness.add_post_account(
            test_address(1),
            crate::core::Account::new_eoa(),
            vec![4, 5, 6],
        );

        witness.finalize(test_hash(1));

        witness
    }

    #[test]
    fn test_public_outputs_serialization() {
        let outputs = PublicOutputs::new(
            test_hash(1),
            100,
            5,
            105_000,
            4,
        );

        let bytes = outputs.to_bytes();
        assert_eq!(bytes.len(), 64);

        let parsed = PublicOutputs::from_journal(&bytes).unwrap();
        assert_eq!(parsed.post_state_root, outputs.post_state_root);
        assert_eq!(parsed.block_number, outputs.block_number);
        assert_eq!(parsed.transaction_count, outputs.transaction_count);
        assert_eq!(parsed.total_gas_used, outputs.total_gas_used);
        assert_eq!(parsed.successful_transactions, outputs.successful_transactions);
    }

    #[test]
    fn test_public_outputs_verify_against_witness() {
        let witness = create_test_witness();

        let outputs = PublicOutputs::new(
            witness.post_state_root,
            witness.block_number,
            witness.transactions.len() as u64,
            witness.total_gas_used(),
            witness.successful_transactions() as u64,
        );

        outputs.verify_against_witness(&witness).unwrap();
    }

    #[test]
    fn test_public_outputs_verify_mismatch() {
        let witness = create_test_witness();

        let outputs = PublicOutputs::new(
            test_hash(99), // Wrong root
            witness.block_number,
            witness.transactions.len() as u64,
            witness.total_gas_used(),
            witness.successful_transactions() as u64,
        );

        assert!(outputs.verify_against_witness(&witness).is_err());
    }

    #[test]
    fn test_proof_generator_generate() {
        let witness = create_test_witness();
        let generator = ProofGenerator::new();

        let (journal, proof) = generator.generate_proof(&witness).unwrap();

        assert_eq!(journal.len(), 64);
        assert!(!proof.is_empty());

        let outputs = PublicOutputs::from_journal(&journal).unwrap();
        assert_eq!(outputs.post_state_root, witness.post_state_root);
    }

    #[test]
    fn test_proof_generator_verify() {
        let witness = create_test_witness();
        let generator = ProofGenerator::new();

        let (_journal, proof) = generator.generate_proof(&witness).unwrap();

        let image_id = test_hash(0);
        let outputs = generator.verify_proof(&proof, &image_id).unwrap();

        assert_eq!(outputs.post_state_root, witness.post_state_root);
        assert_eq!(outputs.block_number, witness.block_number);
    }

    #[test]
    fn test_prove_and_verify() {
        let witness = create_test_witness();
        let generator = ProofGenerator::new();
        let image_id = test_hash(0);

        let outputs = generator.prove_and_verify(&witness, &image_id).unwrap();

        assert_eq!(outputs.post_state_root, witness.post_state_root);
        assert_eq!(outputs.transaction_count, 1);
        assert_eq!(outputs.total_gas_used, 21_000);
        assert_eq!(outputs.successful_transactions, 1);
    }

    #[test]
    fn test_invalid_witness_rejected() {
        let mut witness = ExecutionWitness::new(test_hash(0), 1, 0);
        // Don't finalize - witness is incomplete

        let generator = ProofGenerator::new();
        let result = generator.generate_proof(&witness);

        assert!(result.is_err());
    }
}
