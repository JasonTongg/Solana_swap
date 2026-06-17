// ============================================================
// LiteSVM + Anchor Test Template
// Compatible with: litesvm 0.10.0, anchor-lang 1.x, anchor-spl 1.x
//
// HOW TO USE:
//   1. Copy this file to programs/<your_program>/tests/test_<name>.rs
//   2. Replace every line marked with // [CHANGE] below
//   3. Add your own helper functions and test functions at the bottom
// ============================================================

#[cfg(test)]
mod tests {
    // [CHANGE] Replace `your_program` with your crate name (matches `name` in Cargo.toml [package])
    use swap::ID as PROGRAM_ID;
    use swap::Offer; // [CHANGE] import each on-chain account struct you want to read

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

    // ── Program IDs ──────────────────────────────────────────
    // Keep these as-is. anchor_spl's Pubkey type is compatible with litesvm.
    const SYSTEM_PROGRAM_ID: Pubkey = anchor_lang::system_program::ID;
    const TOKEN_PROGRAM_ID: Pubkey = anchor_spl::token::ID;
    const ASSOCIATED_TOKEN_PROGRAM_ID: Pubkey = anchor_spl::associated_token::ID;

    // ── Constants ────────────────────────────────────────────
    const LAMPORTS_PER_SOL: u64 = 1_000_000_000;
    const MINT_LEN: usize = 82; // fixed size of an SPL token mint account

    // ── Core helpers (never need to change these) ─────────────

    // Send a single instruction signed by one keypair.
    fn send_tx(svm: &mut LiteSVM, user: &Keypair, ix: Instruction) -> bool {
        let blockhash = svm.latest_blockhash();
        let msg = Message::new_with_blockhash(&[ix], Some(&user.pubkey()), &blockhash);
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[user]).unwrap();
        svm.send_transaction(tx).is_ok()
    }

    // Send multiple instructions with multiple signers (e.g. payer + new mint keypair).
    fn send_tx_multi(svm: &mut LiteSVM, payer: &Keypair, signers: &[&Keypair], ixs: &[Instruction]) -> bool {
        let blockhash = svm.latest_blockhash();
        let msg = Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &blockhash);
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
        svm.send_transaction(tx).is_ok()
    }

    // ── Setup ────────────────────────────────────────────────

    // [CHANGE] Add/remove keypairs returned here based on how many wallets your tests need.
    // This function returns (svm, user1). Add more Keypairs if needed.
    fn setup() -> (LiteSVM, Keypair) {
        let mut svm = LiteSVM::new();

        // [CHANGE] Update path to match your program name
        let program_bytes = include_bytes!("../../../target/deploy/swap.so");
        svm.add_program(PROGRAM_ID, program_bytes).unwrap();

        let user = Keypair::new();
        svm.airdrop(&user.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();

        (svm, user)
    }

    // ── PDA helpers ───────────────────────────────────────────
    // [CHANGE] Replace seeds to match your program's PDA seeds.
    // Pattern: [b"seed_string", some_pubkey.as_ref(), &some_u64.to_le_bytes()]
    fn get_my_pda(owner: &Pubkey, id: u64) -> (Pubkey, u8) {
        Pubkey::find_program_address(
            &[b"my_seed", owner.as_ref(), &id.to_le_bytes()], // [CHANGE] seeds
            &PROGRAM_ID,
        )
    }

    // ── ATA helpers (keep as-is) ──────────────────────────────

    // Derive the Associated Token Account address for (owner, mint).
    fn get_ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
        Pubkey::find_program_address(
            &[owner.as_ref(), TOKEN_PROGRAM_ID.as_ref(), mint.as_ref()],
            &ASSOCIATED_TOKEN_PROGRAM_ID,
        ).0
    }

    // Create a new SPL token mint. Returns a Keypair for the mint account.
    fn create_mint(svm: &mut LiteSVM, payer: &Keypair, decimals: u8) -> Keypair {
        let mint = Keypair::new();
        let rent = svm.minimum_balance_for_rent_exemption(MINT_LEN);

        // System program: create_account instruction (variant 0)
        let mut create_data = 0u32.to_le_bytes().to_vec();
        create_data.extend_from_slice(&rent.to_le_bytes());
        create_data.extend_from_slice(&(MINT_LEN as u64).to_le_bytes());
        create_data.extend_from_slice(TOKEN_PROGRAM_ID.as_ref());
        let create_ix = Instruction {
            program_id: SYSTEM_PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(payer.pubkey(), true),
                AccountMeta::new(mint.pubkey(), true),
            ],
            data: create_data,
        };

        // Token program: InitializeMint2 (tag 20) — no rent sysvar needed
        let mut init_data = vec![20u8, decimals];
        init_data.extend_from_slice(payer.pubkey().as_ref()); // mint authority = payer
        init_data.extend_from_slice(&0u32.to_le_bytes());     // no freeze authority
        init_data.extend_from_slice(&[0u8; 32]);
        let init_ix = Instruction {
            program_id: TOKEN_PROGRAM_ID,
            accounts: vec![AccountMeta::new(mint.pubkey(), false)],
            data: init_data,
        };

        send_tx_multi(svm, payer, &[payer, &mint], &[create_ix, init_ix]);
        mint
    }

    // Create an Associated Token Account for (owner, mint). Returns the ATA address.
    fn create_ata(svm: &mut LiteSVM, payer: &Keypair, owner: &Pubkey, mint: &Pubkey) -> Pubkey {
        let ata = get_ata(owner, mint);
        let ix = Instruction {
            program_id: ASSOCIATED_TOKEN_PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(payer.pubkey(), true),
                AccountMeta::new(ata, false),
                AccountMeta::new_readonly(*owner, false),
                AccountMeta::new_readonly(*mint, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
                AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
            ],
            data: vec![],
        };
        send_tx(svm, payer, ix);
        ata
    }

    // Mint tokens to a destination ATA. mint_authority must be the payer of the TX.
    fn mint_to(svm: &mut LiteSVM, mint_authority: &Keypair, mint: &Pubkey, destination: &Pubkey, amount: u64) {
        // Token program: MintTo (tag 7)
        let mut data = vec![7u8];
        data.extend_from_slice(&amount.to_le_bytes());
        let ix = Instruction {
            program_id: TOKEN_PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*mint, false),
                AccountMeta::new(*destination, false),
                AccountMeta::new_readonly(mint_authority.pubkey(), true),
            ],
            data,
        };
        send_tx(svm, mint_authority, ix);
    }

    // Read token balance from an ATA directly from raw account bytes.
    // SPL token account layout: mint(32) + owner(32) + amount(8) starting at byte 64.
    fn get_token_balance(svm: &LiteSVM, ata: &Pubkey) -> u64 {
        match svm.get_account(ata) {
            Some(acc) if acc.data.len() >= 72 => {
                u64::from_le_bytes(acc.data[64..72].try_into().unwrap())
            }
            _ => 0,
        }
    }

    // ── Account reader ────────────────────────────────────────
    // [CHANGE] One function per on-chain account struct you want to inspect in tests.
    // Pattern: read the raw bytes and use try_deserialize (skips the 8-byte discriminator).
    fn read_my_account(svm: &LiteSVM, address: &Pubkey) -> Offer {
        let account = svm.get_account(address).unwrap();
        Offer::try_deserialize(&mut &account.data[..]).unwrap()
    }

    // ── Instruction builders ──────────────────────────────────
    // [CHANGE] One function per instruction in your program.
    //
    // discriminator: found in target/idl/<program>.json under instructions[n].discriminator
    // accounts order: must match exactly the order in your #[derive(Accounts)] struct
    // args: serialize each arg as little-endian bytes after the discriminator
    fn create_my_instruction(
        caller: &Pubkey,
        // [CHANGE] add remaining accounts your instruction needs
        id: u64,
        // [CHANGE] add remaining args your instruction takes
    ) -> Instruction {
        let discriminator: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 0]; // [CHANGE] from IDL

        let mut data = discriminator.to_vec();
        data.extend_from_slice(&id.to_le_bytes()); // [CHANGE] serialize each arg in order

        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                // [CHANGE] list all accounts in the exact same order as your Accounts struct
                // writable + signer:  AccountMeta::new(address, true)
                // writable only:      AccountMeta::new(address, false)
                // read-only:          AccountMeta::new_readonly(address, false)
                AccountMeta::new(*caller, true),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
                AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
                AccountMeta::new_readonly(ASSOCIATED_TOKEN_PROGRAM_ID, false),
            ],
            data,
        }
    }

    // ── Tests ─────────────────────────────────────────────────

    #[test]
    fn test_my_instruction() {
        let (mut svm, user) = setup();

        // 1. Create mints
        let mint_a = create_mint(&mut svm, &user, 6);

        // 2. Create ATAs and fund them
        let user_ata_a = create_ata(&mut svm, &user, &user.pubkey(), &mint_a.pubkey());
        mint_to(&mut svm, &user, &mint_a.pubkey(), &user_ata_a, 1000);

        // 3. Build and send instruction
        let ix = create_my_instruction(&user.pubkey(), 1); // [CHANGE] pass your args
        assert!(send_tx(&mut svm, &user, ix), "instruction failed");

        // 4. Assert on-chain state
        // let state = read_my_account(&svm, &some_pda);
        // assert_eq!(state.some_field, expected_value);
        // assert_eq!(get_token_balance(&svm, &user_ata_a), 900);
    }
}
