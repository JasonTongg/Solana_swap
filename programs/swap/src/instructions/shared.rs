use anchor_lang::prelude::*;
use anchor_spl::token_interface::{
    transfer_checked,TransferChecked,Mint, TokenAccount,TokenInterface
};

pub fn transfer_token<'info>(from: &InterfaceAccount<'info, TokenAccount>, mint: &InterfaceAccount<'info, Mint>, to: &InterfaceAccount<'info, TokenAccount>, authority: &Signer<'info>, amount: u64, program: &Interface<'info, TokenInterface>) -> Result<()> {
    let transfer = TransferChecked {
        from: from.to_account_info(),
        mint: mint.to_account_info(),
        to: to.to_account_info(),
        authority: authority.to_account_info()
    };

    let cpi_context = CpiContext::new(program.key(), transfer);

    transfer_checked(cpi_context, amount, mint.decimals)?;
    Ok(())
}