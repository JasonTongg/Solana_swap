#[cfg(test)]
mod tests {
    use swap::ID as PROGRAM_ID;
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
    use swap::Offer;
    
    // use anchor_spl's IDs so the Pubkey type matches litesvm's expected Address type
    const SYSTEM_PROGRAM_ID: Pubkey = anchor_lang::system_program::ID;
    const TOKEN_PROGRAM_ID: Pubkey = anchor_spl::token::ID;
    const ASSOCIATED_TOKEN_PROGRAM_ID: Pubkey = anchor_spl::associated_token::ID;
    const LAMPORTS_PER_SOL: u64 = 1_000_000_000;
    const MINT_LEN: usize = 82;

    fn send_tx(svm: &mut LiteSVM, user: &Keypair, ix: Instruction) -> bool {
        let blockhash = svm.latest_blockhash();
        let msg = Message::new_with_blockhash(&[ix], Some(&user.pubkey()), &blockhash);
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[user]).unwrap();
        svm.send_transaction(tx).is_ok()
    }

    fn send_tx_multi(svm: &mut LiteSVM, payer: &Keypair, signers: &[&Keypair], ixs: &[Instruction]) -> bool {
        let blockhash = svm.latest_blockhash();
        let msg = Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &blockhash);
        let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), signers).unwrap();
        svm.send_transaction(tx).is_ok()
    }

    fn setup() -> (LiteSVM, Keypair) {
        let mut svm = LiteSVM::new();
        let program_bytes = include_bytes!("../../../target/deploy/swap.so");
        svm.add_program(PROGRAM_ID, program_bytes).unwrap();

        let user = Keypair::new();
        svm.airdrop(&user.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();

        (svm, user)
    }

    fn get_offer_pda(maker: &Pubkey, id: u64) -> (Pubkey, u8) {
        Pubkey::find_program_address(
            &[b"offer", maker.as_ref(), &id.to_le_bytes()],
            &PROGRAM_ID,
        )
    }

    // ATA address = PDA of [owner, token_program, mint] under associated token program
    fn get_ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
        Pubkey::find_program_address(
            &[owner.as_ref(), TOKEN_PROGRAM_ID.as_ref(), mint.as_ref()],
            &ASSOCIATED_TOKEN_PROGRAM_ID,
        ).0
    }

    // creates a token mint using InitializeMint2 (instruction 20, no rent sysvar needed)
    fn create_mint(svm: &mut LiteSVM, payer: &Keypair, decimals: u8) -> Keypair {
        let mint = Keypair::new();
        let rent = svm.minimum_balance_for_rent_exemption(MINT_LEN);

        // system program create_account: variant 0
        // data: [variant(4), lamports(8), space(8), owner(32)]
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

        // InitializeMint2 = tag 20
        // data: [tag(1), decimals(1), mint_authority(32), coption_freeze(4), freeze_pubkey(32)]
        let mut init_data = vec![20u8, decimals];
        init_data.extend_from_slice(payer.pubkey().as_ref());
        init_data.extend_from_slice(&0u32.to_le_bytes()); // COption::None
        init_data.extend_from_slice(&[0u8; 32]);

        let init_ix = Instruction {
            program_id: TOKEN_PROGRAM_ID,
            accounts: vec![AccountMeta::new(mint.pubkey(), false)],
            data: init_data,
        };

        send_tx_multi(svm, payer, &[payer, &mint], &[create_ix, init_ix]);
        mint
    }

    // creates an ATA using the Associated Token Program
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

    // mints tokens using MintTo (instruction tag 7)
    fn mint_to(svm: &mut LiteSVM, mint_authority: &Keypair, mint: &Pubkey, destination: &Pubkey, amount: u64) {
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

    // SPL token account layout: mint(32) + owner(32) + amount(8) at bytes 64-71
    fn get_token_balance(svm: &LiteSVM, ata: &Pubkey) -> u64 {
        match svm.get_account(ata) {
            Some(acc) if acc.data.len() >= 72 => {
                u64::from_le_bytes(acc.data[64..72].try_into().unwrap())
            }
            _ => 0,
        }
    }

    fn read_offer(svm: &LiteSVM, offer: &Pubkey) -> Offer {
        let account = svm.get_account(offer).unwrap();
        Offer::try_deserialize(&mut &account.data[..]).unwrap()
    }

    fn create_make_offer_ix(
        caller: &Pubkey,
        token_mint_a: &Pubkey,
        token_mint_b: &Pubkey,
        id: u64,
        token_a_offered_amount: u64,
        token_b_wanted_amount: u64,
    ) -> Instruction {
        let discriminator: [u8; 8] = [214, 98, 97, 35, 59, 12, 44, 178];
        let (offer, _) = get_offer_pda(caller, id);
        let maker_token_account_a = get_ata(caller, token_mint_a);
        let vault = get_ata(&offer, token_mint_a);

        let mut data = discriminator.to_vec();
        data.extend_from_slice(&id.to_le_bytes());
        data.extend_from_slice(&token_a_offered_amount.to_le_bytes());
        data.extend_from_slice(&token_b_wanted_amount.to_le_bytes());

        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*caller, true),
                AccountMeta::new_readonly(*token_mint_a, false),
                AccountMeta::new_readonly(*token_mint_b, false),
                AccountMeta::new(maker_token_account_a, false),
                AccountMeta::new(offer, false),
                AccountMeta::new(vault, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
                AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
                AccountMeta::new_readonly(ASSOCIATED_TOKEN_PROGRAM_ID, false),
            ],
            data,
        }
    }

    fn create_take_offer_ix(
        caller: &Pubkey,
        maker: &Pubkey,
        token_mint_a: &Pubkey,
        token_mint_b: &Pubkey,
        offer: &Pubkey,
    ) -> Instruction {
        let discriminator: [u8; 8] = [128, 156, 242, 207, 237, 192, 103, 240];
        let taker_account_a = get_ata(caller, token_mint_a);
        let taker_account_b = get_ata(caller, token_mint_b);
        let maker_account_b = get_ata(maker, token_mint_b);
        let vault = get_ata(offer, token_mint_a);

        Instruction {
            program_id: PROGRAM_ID,
            accounts: vec![
                AccountMeta::new(*caller, true),
                AccountMeta::new(*maker, false),
                AccountMeta::new_readonly(*token_mint_a, false),
                AccountMeta::new_readonly(*token_mint_b, false),
                AccountMeta::new(taker_account_a, false),
                AccountMeta::new(taker_account_b, false),
                AccountMeta::new(maker_account_b, false),
                AccountMeta::new(*offer, false),
                AccountMeta::new(vault, false),
                AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
                AccountMeta::new_readonly(TOKEN_PROGRAM_ID, false),
                AccountMeta::new_readonly(ASSOCIATED_TOKEN_PROGRAM_ID, false),
            ],
            data: discriminator.to_vec(),
        }
    }

    #[test]
    fn test_make_offer() {
        let (mut svm, maker) = setup();

        let mint_a = create_mint(&mut svm, &maker, 6);
        let mint_b = create_mint(&mut svm, &maker, 6);

        let maker_ata_a = create_ata(&mut svm, &maker, &maker.pubkey(), &mint_a.pubkey());
        mint_to(&mut svm, &maker, &mint_a.pubkey(), &maker_ata_a, 100);

        let id: u64 = 1;
        let ix = create_make_offer_ix(
            &maker.pubkey(),
            &mint_a.pubkey(),
            &mint_b.pubkey(),
            id,
            10,
            10,
        );
        assert!(send_tx(&mut svm, &maker, ix), "make_offer failed");

        let (offer_pda, _) = get_offer_pda(&maker.pubkey(), id);
        let offer = read_offer(&svm, &offer_pda);
        assert_eq!(offer.id, id);
        assert_eq!(offer.maker, maker.pubkey());
        assert_eq!(offer.token_mint_a, mint_a.pubkey());
        assert_eq!(offer.token_mint_b, mint_b.pubkey());
        assert_eq!(offer.token_b_wanted_amount, 10);

        let vault = get_ata(&offer_pda, &mint_a.pubkey());
        assert_eq!(get_token_balance(&svm, &vault), 10);
        assert_eq!(get_token_balance(&svm, &maker_ata_a), 90);
    }

    #[test]
    fn test_take_offer() {
        let (mut svm, maker) = setup();
        let taker = Keypair::new();
        svm.airdrop(&taker.pubkey(), 10 * LAMPORTS_PER_SOL).unwrap();

        let mint_a = create_mint(&mut svm, &maker, 6);
        let mint_b = create_mint(&mut svm, &maker, 6);

        let maker_ata_a = create_ata(&mut svm, &maker, &maker.pubkey(), &mint_a.pubkey());
        mint_to(&mut svm, &maker, &mint_a.pubkey(), &maker_ata_a, 100);

        let id: u64 = 1;
        let make_ix = create_make_offer_ix(
            &maker.pubkey(),
            &mint_a.pubkey(),
            &mint_b.pubkey(),
            id,
            10,
            10,
        );
        assert!(send_tx(&mut svm, &maker, make_ix), "make_offer failed");

        // taker gets 100 Token B (maker is mint authority so mints for taker)
        let taker_ata_b = create_ata(&mut svm, &taker, &taker.pubkey(), &mint_b.pubkey());
        mint_to(&mut svm, &maker, &mint_b.pubkey(), &taker_ata_b, 100);

        let (offer_pda, _) = get_offer_pda(&maker.pubkey(), id);
        let take_ix = create_take_offer_ix(
            &taker.pubkey(),
            &maker.pubkey(),
            &mint_a.pubkey(),
            &mint_b.pubkey(),
            &offer_pda,
        );
        assert!(send_tx(&mut svm, &taker, take_ix), "take_offer failed");

        let taker_ata_a = get_ata(&taker.pubkey(), &mint_a.pubkey());
        assert_eq!(get_token_balance(&svm, &taker_ata_a), 10);

        let maker_ata_b = get_ata(&maker.pubkey(), &mint_b.pubkey());
        assert_eq!(get_token_balance(&svm, &maker_ata_b), 10);

        assert!(svm.get_account(&offer_pda).is_none(), "offer should be closed");
    }
}
