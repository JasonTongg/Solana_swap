pub mod constants;
pub mod error;
pub mod instructions;
pub mod state;

use anchor_lang::prelude::*;

pub use constants::*;
pub use instructions::*;
pub use state::*;

declare_id!("4dLj6Ryjtzbo8D5xVnvsJmUK2w4SJBpT672VjhC5xkk9");

#[program]
pub mod swap {
    use super::*;

    pub fn make_offer(ctx: Context<MakeOffer>) -> Result<()> {
        instruction::make_offer::send_offered_tokens_to_vault()?;
        instruction::make_offer::save_offer();
    }
}
