use executor::{Batch, SubmitterPayload, Transaction, TransferTx};

fn test_u256(value: u64) -> [u8; 32] {
    let mut result = [0u8; 32];
    result[24..].copy_from_slice(&value.to_be_bytes());
    result
}

#[test]
fn test_batch_serialization() {
    let tx = Transaction::Transfer(TransferTx {
        from: [1u8; 20],
        to: [2u8; 20],
        value: test_u256(100),
        nonce: 0,
        signature: vec![0u8; 65],
    });

    let batch = Batch::new(
        123,
        4567890,
        vec![tx.clone(), tx.clone()],
    );

    let bytes = batch.to_bytes().unwrap();
    let deserialized = Batch::from_bytes(&bytes).unwrap();

    assert_eq!(batch, deserialized);
    assert_eq!(batch.id, 123);
    assert_eq!(batch.transactions.len(), 2);
}

#[test]
fn test_submitter_payload_serialization() {
    let payload = SubmitterPayload::new(
        vec![1, 2, 3],       // proof
        vec![4, 5, 6],       // journal
        vec![7, 8, 9],       // batch_data
        100,                 // block_number
        50,                  // tx_count
    );

    let bytes = bincode::serialize(&payload).unwrap();
    let deserialized: SubmitterPayload = bincode::deserialize(&bytes).unwrap();

    assert_eq!(payload, deserialized);
    assert_eq!(payload.block_number, 100);
    assert_eq!(payload.tx_count, 50);
}
