use anchor_lang::prelude::*;

use crate::invokes::*;
use crate::state::*;

use library::math::casting::*;
use library::structs::TokenTransferParams;
use library::token::*;

// Fungsi untuk melakukan rebalancing pada lending dengan amount tertentu
pub fn execute_rebalance(ctx: &Context<Rebalance>, amount: u64) -> Result<u64> {
    // Mengambil akun-akun yang diperlukan untuk operasi rebalance
    let accounts = ctx.accounts.get_rebalance_accounts();
    // Mengambil pubkey dari mint token yang akan di-rebalance
    let mint_key: Pubkey = ctx.accounts.mint.key();
    // Mengambil pubkey dari f_token mint yang akan di-rebalance
    let f_token_mint_key: Pubkey = ctx.accounts.f_token_mint.key();

    // Membuat signer seeds untuk PDA signing dengan LENDING_SEED, mint_key, f_token_mint_key, dan bump
    let signer_seeds: &[&[&[u8]]] = &[&[
        // Menggunakan LENDING_SEED sebagai seed pertama
        LENDING_SEED,
        // Menggunakan mint_key sebagai seed kedua
        mint_key.as_ref(),
        // Menggunakan f_token_mint_key sebagai seed ketiga
        f_token_mint_key.as_ref(),
        // Menggunakan bump dari lending account sebagai seed keempat
        &[ctx.accounts.lending.bump],
    ]];

    // Call pre-operate to set interacting protocol and timestamp
    // Memanggil pre_operate_with_signer untuk mempersiapkan operasi di liquidity program
    accounts
        // Meneruskan mint_key sebagai parameter pre-operate
        .pre_operate_with_signer(PreOperateInstructionParams { mint: mint_key }, signer_seeds)?;

    // Mentransfer token dari depositor ke vault (liquidity)
    transfer_spl_tokens(TokenTransferParams {
        // Mengatur akun sumber dari depositor_token_account
        source: ctx.accounts.depositor_token_account.to_account_info(), // msg.sender
        // Mengatur akun tujuan ke vault (liquidity PDA)
        destination: ctx.accounts.vault.to_account_info(), // vault, aka liquidity mint PDA
        // Mengatur authority adalah signer yang melakukan transfer
        authority: ctx.accounts.signer.to_account_info(),  // msg.sender
        // Mengatur jumlah token yang akan ditransfer
        amount,                                            // amount
        // Mengatur token_program untuk transfer
        token_program: ctx.accounts.token_program.to_account_info(), // token program
        // Tidak ada signer seeds karena signer menandatangani langsung
        signer_seeds: None,
        // Mengatur mint untuk verifikasi transfer
        mint: ctx.accounts.mint.clone(),
    })?;

    // During rebalance, we are not withdrawing or borrowing, so we can pass the lending PDA and their associated ATA
    // This let us save on two extra accounts, hence reusing existing to build the correct accounts context.
    // Memanggil operate_with_signer untuk melakukan operasi supply di liquidity program
    let (supply_ex_price, _) = ctx.accounts.get_rebalance_accounts().operate_with_signer(
        // Membuat parameter operasi dengan supply_amount positif dan borrow_amount 0
        OperateInstructionParams {
            // Mengatur supply_amount dengan amount yang di-cast ke i128
            supply_amount: amount.cast()?,
            // Mengatur borrow_amount menjadi 0 karena ini operasi rebalance
            borrow_amount: 0,
            // Mengatur withdraw_to ke liquidity address (tidak ada withdraw dalam rebalance)
            withdraw_to: ctx.accounts.liquidity.key(), // withdraw to liquidity address itself, as this is rebalance instruction
            // Mengatur borrow_to ke liquidity address (tidak ada borrow dalam rebalance)
            borrow_to: ctx.accounts.liquidity.key(), // default borrow_to will be liquidity address itself
        },
        // Meneruskan signer seeds untuk PDA signing
        signer_seeds,
    )?;

    // Mengembalikan harga exchange supply dari liquidity program dalam Ok
    Ok(supply_ex_price)
}
