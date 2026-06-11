
use {
    anchor_lang::solana_program::instruction::Instruction,
    litesvm::LiteSVM,
    sha2::{Digest, Sha256},
    solana_message::{Message, VersionedMessage},
    solana_signer::Signer,
    solana_keypair::Keypair,
    solana_transaction::versioned::VersionedTransaction,
};

#[test]
fn test_initialize() {
    let program_id = swap::id();
    let payer = Keypair::new();
    let mut svm = LiteSVM::new();
    let bytes = include_bytes!("../../../target/deploy/swap.so");
    svm.add_program(program_id, bytes).unwrap();
    svm.airdrop(&payer.pubkey(), 1_000_000_000).unwrap();

    // Anchor 1.0 discriminator = sha256("global:<instruction_name>")[..8]
    let mut disc = [0u8; 8];
    disc.copy_from_slice(&Sha256::digest(b"global:initialize")[..8]);

    let instruction = Instruction::new_with_bytes(
        program_id,
        &disc,
        vec![], // Initialize has no accounts
    );

    let blockhash = svm.latest_blockhash();
    let msg = Message::new_with_blockhash(&[instruction], Some(&payer.pubkey()), &blockhash);
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer]).unwrap();

    let res = svm.send_transaction(tx);
    assert!(res.is_ok());
}
