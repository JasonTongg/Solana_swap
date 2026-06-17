use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{
        close_account, transfer_checked, CloseAccount, Mint, TokenAccount, TokenInterface,
        TransferChecked,
    },
};

use crate::{Offer, transfer_token};

#[derive(Accounts)]
pub struct TakeOffer<'info> {
    #[account(mut)]
    pub caller: Signer<'info>,
    
    #[account(mut)]
    pub maker: SystemAccount<'info>,

    #[account(mint::token_program = token_program)]
    pub token_mint_a: InterfaceAccount<'info, Mint>,

    #[account(mint::token_program = token_program)]
    pub token_mint_b: InterfaceAccount<'info, Mint>,

    #[account(
        init,
        payer = caller,
        associated_token::mint = token_mint_a,
        associated_token::authority = caller,
        associated_token::token_program = token_program,
    )]
    pub taker_associated_account_a: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        associated_token::mint = token_mint_b,
        associated_token::authority = caller,
        associated_token::token_program = token_program,
    )]
    pub taker_associated_account_b: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init,
        payer = caller,
        associated_token::mint = token_mint_b,
        associated_token::authority = maker,
        associated_token::token_program = token_program,
    )]
    pub maker_associated_account_b: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        mut,
        close = maker,
        has_one = maker,
        has_one = token_mint_a,
        has_one = token_mint_b,
        seeds = [b"offer", maker.key().as_ref(), offer.id.to_le_bytes().as_ref()],
        bump
    )]
    pub offer: Account<'info, Offer>,

    #[account(
        mut,
        associated_token::mint = token_mint_a,
        associated_token::authority = offer,
        associated_token::token_program = token_program,
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>
}

pub fn withdraw_and_close(ctx: Context<TakeOffer>) -> Result<()> {
    transfer_token(&ctx.accounts.taker_associated_account_b, &ctx.accounts.token_mint_b, &ctx.accounts.maker_associated_account_b, &ctx.accounts.caller, ctx.accounts.offer.token_b_wanted_amount, &ctx.accounts.token_program)?;

    let seeds = &[
        b"offer" as &[u8],
        ctx.accounts.maker.key.as_ref(),
        &ctx.accounts.offer.id.to_le_bytes()[..],
        &[ctx.accounts.offer.bump]
    ];

    let signer_seeds = [&seeds[..]];

    let accounts = TransferChecked{
        from: ctx.accounts.vault.to_account_info(),
        to: ctx.accounts.taker_associated_account_a.to_account_info(),
        mint: ctx.accounts.token_mint_a.to_account_info(),
        authority: ctx.accounts.offer.to_account_info()
    };

    let cpi_context = CpiContext::new_with_signer(ctx.accounts.token_program.key(), accounts, &signer_seeds);

    transfer_checked(cpi_context, ctx.accounts.vault.amount, ctx.accounts.token_mint_a.decimals)?;

    let close_accounts = CloseAccount{
        account: ctx.accounts.vault.to_account_info(),
        destination: ctx.accounts.caller.to_account_info(),
        authority: ctx.accounts.offer.to_account_info()
    };

    let close_cpi_context = CpiContext::new_with_signer(ctx.accounts.token_program.key(), close_accounts, &signer_seeds);

    close_account(close_cpi_context)
}