// ============================================================
// LiteSVM + Anchor Test Template -- Native SOL only (no SPL tokens)
// Compatible with: litesvm 0.10.0, anchor-lang 1.x
//
// Use this when your program only transfers SOL (lamports),
// not SPL token accounts (ATAs).
//
// HOW TO USE:
//   1. Copy this file to programs/<your_program>/tests/test_<name>.rs
//   2. Replace every line marked with // [CHANGE] below
//   3. Add your own helper functions and test functions at the bottom
// ============================================================

#[cfg(test)]
mod tests {
    // [CHANGE] Replace `your_program` with your crate name (matches `name` in Cargo.toml [package])
    use your_program::ID as PROGRAM_ID;
    use your_program::YourAccountStruct; // [CHANGE] import each on-chain account struct you want to read

    use litesvm::LiteSVM;
    use anchor_lang::{
        prelude::Pubkey,
        solana_program::instruction::{AccountMeta, Instruction},
        AccountDeserialize,
    };
    use solana_keypair::Keypair;
    use solana_signer::Signer;
    use solana_message::{Message, VersionedMessage};
    use solana_transaction::versioned::VersionedTransaction;

    // -- Constants
    const SYSTEM_PROGRAM_ID: Pubkey = anchor_lang::system_program::ID;
    const LAMPORTS_PER_SOL: u64 = 1_000_000_000;

    // -- Core helpers (never need to change these)

    // Send a single instruction signed by one keypair.
    fn send_tx(svm: &mut LiteSVM, user: &Keypair, ix: Instruction) -> bool {
        let blockhash = svm.latest_blockhash();
        let msg = Message::new_with_blockhash(&[ix], Some(&user.pubkey()), &blockhash);
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[user]).unwrap();
        svm.send_transaction(tx).is_ok()
    }

    // -- Setup

    // [CHANGE] Add/remove keypairs returned here based on how many wallets your tests need.
    fn setup() -> (LiteSVM, Keypair) {
        let mut svm = LiteSVM::new();

        // [CHANGE] Update path to match your program name
        let program_bytes = include_bytes!("../../../target/deploy/your_program.so");
        svm.add_program(PROGRAM_ID, program_bytes).unwrap();

        let user = Keypair::new();
        svm.airdrop(&user.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();

        (svm, user)
    }

    // -- SOL balance reader (keep as-is)

    // Read how many lamports an account holds.
    fn get_sol_balance(svm: &LiteSVM, address: &Pubkey) -> u64 {
        svm.get_account(address)
            .map(|acc| acc.lamports)
            .unwrap_or(0)
    }

    // -- PDA helpers
    // [CHANGE] Replace seeds to match your program's PDA seeds.
    fn get_my_pda(owner: &Pubkey, id: u64) -> (Pubkey, u8) {
        Pubkey::find_program_address(
            &[b"my_seed", owner.as_ref(), &id.to_le_bytes()], // [CHANGE] seeds
            &PROGRAM_ID,
        )
    }

    // -- Account reader
    // [CHANGE] One function per on-chain account struct you want to inspect.
    fn read_my_account(svm: &LiteSVM, address: &Pubkey) -> YourAccountStruct {
        let account = svm.get_account(address).unwrap();
        YourAccountStruct::try_deserialize(&mut &account.data[..]).unwrap()
    }

    // -- Instruction builders
    // [CHANGE] One function per instruction in your program.
    //
    // discriminator: found in target/idl/<program>.json under instructions[n].discriminator
    // accounts order: must match exactly the order in your #[derive(Accounts)] struct
    // args: serialize each arg as little-endian bytes after the discriminator
    fn create_my_instruction(
        caller: &Pubkey,
        // [CHANGE] add remaining accounts your instruction needs
        id: u64,
        amount: u64,
        // [CHANGE] add remaining args your instruction takes
    ) -> Instruction {
        let discriminator: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 0]; // [CHANGE] from IDL

        let mut data = discriminator.to_vec();
        data.extend_from_slice(&id.to_le_bytes());     // [CHANGE] serialize each arg in order
        data.extend_from_slice(&amount.to_le_bytes()); // [CHANGE]

        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                // [CHANGE] list all accounts in the exact same order as your Accounts struct
                // writable + signer:  AccountMeta::new(address, true)
                // writable only:      AccountMeta::new(address, false)
                // read-only:          AccountMeta::new_readonly(address, false)
                AccountMeta::new(*caller, true),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
            ],
            data,
        }
    }

    // -- Tests

    #[test]
    fn test_my_instruction() {
        let (mut svm, user) = setup();

        let before = get_sol_balance(&svm, &user.pubkey());

        let ix = create_my_instruction(&user.pubkey(), 1, LAMPORTS_PER_SOL); // [CHANGE] args
        assert!(send_tx(&mut svm, &user, ix), "instruction failed");

        // Assert on-chain state
        // let state = read_my_account(&svm, &some_pda);
        // assert_eq!(state.some_field, expected_value);
        // assert!(get_sol_balance(&svm, &user.pubkey()) < before);
    }
}