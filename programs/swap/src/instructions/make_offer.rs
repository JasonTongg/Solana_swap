use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};
use crate::Offer;
use crate::ANCHOR_DISCRIMINATOR;
use crate::transfer_token;

pub fn save_offer(ctx: Context<MakeOffer>, id: u64, token_b_wanted_amount: u64, token_a_offered_amount: u64) -> Result<()> {
    ctx.accounts.offer.id = id;
    ctx.accounts.offer.maker = ctx.accounts.caller.key();
    ctx.accounts.offer.token_mint_a = ctx.accounts.token_mint_a.key();
    ctx.accounts.offer.token_mint_b = ctx.accounts.token_mint_b.key();
    ctx.accounts.offer.token_b_wanted_amount = token_b_wanted_amount;
    ctx.accounts.offer.bump = ctx.bumps.offer;

    transfer_token(
        &ctx.accounts.token_program,
        &ctx.accounts.maker_token_account_a,
        &ctx.accounts.token_mint_a,
        &ctx.accounts.vault,
         &ctx.accounts.caller,
        &token_a_offered_amount
    )
}

#[derive(Accounts)]
#[instruction(id: u64)]
pub struct MakeOffer<'info> {
    #[account(mut)]
    pub caller: Signer<'info>,

    #[account(mint::token_program = token_program)]
    pub token_mint_a: InterfaceAccount<'info, Mint>,

    #[account(mint::token_program = token_program)]
    pub token_mint_b: InterfaceAccount<'info, Mint>,

    #[account(
        mut,
        associated_token::mint = token_mint_a,
        associated_token::authority = caller,
        associated_token::token_program = token_program,
    )]
    pub maker_token_account_a: Box<InterfaceAccount<'info, TokenAccount>>,

    #[account(
        init,
        payer = caller,
        seeds = [b"offer", caller.key().as_ref(), id.to_le_bytes().as_ref()],
        bump,
        space = ANCHOR_DISCRIMINATOR + Offer::INIT_SPACE
    )]
    pub offer: Account<'info, Offer>,

    #[account(
        init,
        payer = caller,
        associated_token::mint = token_mint_a,
        associated_token::authority = offer,
        associated_token::token_program = token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,

    pub system_program: Program<'info, System>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>
}