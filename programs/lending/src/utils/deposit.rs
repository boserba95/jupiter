use anchor_lang::prelude::*;

use crate::constant::*;
use crate::errors::*;
use crate::events::*;
use crate::invokes::*;
use crate::state::*;
use crate::utils::helpers::update_rates;

use library::{
    math::{casting::*, safe_math::*},
    structs::TokenTransferParams,
    token::*,
};

// Fungsi untuk melakukan deposit token ke liquidity program
fn deposit_to_liquidity(ctx: &Context<Deposit>, amount: u64) -> Result<u64> {
    // Mengambil pubkey dari mint token yang akan di-deposit
    let mint_key: Pubkey = ctx.accounts.mint.key();
    // Mengambil pubkey dari f_token mint yang akan di-mint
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

    // Mengambil akun-akun yang diperlukan untuk operasi deposit
    let accounts = ctx.accounts.get_deposit_accounts();

    // Call pre-operate to set interacting protocol and timestamp
    // Memanggil pre_operate_with_signer untuk mempersiapkan operasi di liquidity program
    accounts
        // Meneruskan mint_key sebagai parameter pre-operate
        .pre_operate_with_signer(PreOperateInstructionParams { mint: mint_key }, signer_seeds)?;

    // Transfer tokens to liquidity
    // Mentransfer token dari depositor ke vault (liquidity)
    transfer_spl_tokens(TokenTransferParams {
        // Mengatur akun sumber dari depositor_token_account
        source: ctx.accounts.depositor_token_account.to_account_info(), // depositor token account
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

    // Call operate
    // Memanggil operate_with_signer untuk melakukan operasi supply di liquidity program
    let (supply_ex_price, _) = accounts.operate_with_signer(
        // Membuat parameter operasi dengan supply_amount positif dan borrow_amount 0
        OperateInstructionParams {
            // Mengatur supply_amount dengan amount yang di-cast ke i128
            supply_amount: amount.cast()?,
            // Mengatur borrow_amount menjadi 0 karena ini operasi deposit
            borrow_amount: 0,
            // Mengatur withdraw_to ke liquidity address (tidak ada withdraw dalam deposit)
            withdraw_to: ctx.accounts.liquidity.key(), // withdraw to liquidity address itself, as this is deposit instruction
            // Mengatur borrow_to ke liquidity address (tidak ada borrow dalam deposit)
            borrow_to: ctx.accounts.liquidity.key(), // borrow to liquidity address itself, as this is deposit instruction
        },
        // Meneruskan signer seeds untuk PDA signing
        signer_seeds,
    )?;

    // Mengembalikan harga exchange supply dari liquidity program dalam Ok
    Ok(supply_ex_price)
}

// Fungsi untuk mengeksekusi deposit dan menghitung shares yang akan di-mint
fn execute_deposit(ctx: Context<Deposit>, amount: u64) -> Result<u64> {
    // Borrow is scoped within get_supply_position_amount() and immediately dropped
    // Mengambil jumlah aset awal yang terdaftar di supply position (borrow dijatuhkan setelah ini)
    let initial_amount = ctx.accounts.get_supply_position_amount()?; // raw amount registered in the supply position

    // CPI to liquidity - safe because previous borrow was dropped
    // Memanggil deposit_to_liquidity untuk melakukan deposit ke liquidity program
    let mut token_exchange_price: u64 = deposit_to_liquidity(&ctx, amount)?;

    // Fresh borrow after CPI completes - no conflicts
    // Mengambil jumlah aset akhir yang terdaftar di supply position setelah CPI
    let final_amount = ctx.accounts.get_supply_position_amount()?; // raw amount registered in the supply position

    // Menghitung selisih antara final_amount dan initial_amount
    let registered_amount_raw = final_amount.safe_sub(initial_amount)?.cast::<u128>()?;
    // Mengalikan registered_amount_raw dengan token_exchange_price dan membagi dengan EXCHANGE_PRICES_PRECISION
    let registered_amount = registered_amount_raw
        // Mengalikan dengan token_exchange_price dengan pengecekan overflow
        .safe_mul(token_exchange_price.cast::<u128>()?)?
        // Membagi dengan EXCHANGE_PRICES_PRECISION untuk mendapatkan nilai sebenarnya
        .safe_div(EXCHANGE_PRICES_PRECISION)?
        // Mengkonversi hasil ke u128
        .cast::<u128>()?;

    // Memperbarui harga exchange token dan liquidity di lending account
    token_exchange_price = update_rates(
        // Meneruskan lending untuk diperbarui
        &mut ctx.accounts.lending,
        // Meneruskan f_token_mint untuk perhitungan
        &ctx.accounts.f_token_mint,
        // Meneruskan rewards_rate_model untuk perhitungan
        &ctx.accounts.rewards_rate_model,
        // Meneruskan token_exchange_price yang baru
        token_exchange_price,
    )?;

    // calculate the shares to mint
    // not using previewDeposit here because we just got newTokenExchangePrice
    // Menghitung jumlah shares yang akan di-mint dengan registered_amount dan token_exchange_price terbaru
    let shares_minted: u64 = registered_amount
        // Mengalikan dengan EXCHANGE_PRICES_PRECISION untuk konversi
        .safe_mul(EXCHANGE_PRICES_PRECISION)?
        // Membagi dengan token_exchange_price untuk mendapatkan jumlah shares
        .safe_div(token_exchange_price.cast::<u128>()?)?
        // Mengkonversi hasil ke u64
        .cast::<u64>()?;

    // Memeriksa apakah shares_minted adalah 0 (deposit terlalu kecil)
    if shares_minted == 0 {
        // Mengembalikan error jika deposit tidak signifikan
        return Err(ErrorCodes::FTokenDepositInsignificant.into());
    }

    // Membuat signer seeds untuk PDA signing dengan LENDING_ADMIN_SEED dan bump
    let signer_seeds: &[&[&[u8]]] = &[&[LENDING_ADMIN_SEED, &[ctx.accounts.lending_admin.bump]]];

    // mint the shares to the user
    // Memanggil mint_with_signer untuk mint fToken shares ke recipient_token_account
    mint_with_signer(
        // Meneruskan token_program untuk operasi mint
        ctx.accounts.token_program.to_account_info(),
        // Meneruskan f_token_mint yang akan di-mint
        ctx.accounts.f_token_mint.to_account_info(),
        // Meneruskan lending_admin sebagai authority untuk mint
        ctx.accounts.lending_admin.to_account_info(),
        // Meneruskan recipient_token_account sebagai tujuan mint
        ctx.accounts.recipient_token_account.to_account_info(),
        // Meneruskan signer seeds untuk PDA signing
        signer_seeds,
        // Meneruskan jumlah shares yang akan di-mint
        shares_minted,
    )?;

    // Emit event LogDeposit untuk mencatat transaksi deposit
    emit!(LogDeposit {
        // Meneruskan signer sebagai sender
        sender: ctx.accounts.signer.key(),
        // Meneruskan signer sebagai receiver
        receiver: ctx.accounts.signer.key(),
        // Meneruskan amount sebagai jumlah aset yang di-deposit
        assets: amount,
        // Meneruskan shares_minted sebagai jumlah shares yang di-mint
        shares_minted,
    });

    // Mengembalikan jumlah shares yang di-mint dalam Ok
    Ok(shares_minted)
}

// Fungsi publik untuk melakukan deposit internal dengan handling u64::MAX
pub fn deposit_internal(ctx: Context<Deposit>, amount: u64) -> Result<u64> {
    // Menginisialisasi amount_to_deposit dengan amount yang diberikan
    let mut amount_to_deposit = amount;

    // Memeriksa apakah amount adalah u64::MAX (deposit seluruh balance)
    if amount == u64::MAX {
        // Mengambil balance dari depositor_token_account jika amount adalah u64::MAX
        amount_to_deposit = balance_of(&ctx.accounts.depositor_token_account.to_account_info())?;
    }

    // Memanggil execute_deposit dengan amount_to_deposit yang sudah ditentukan
    let shares_minted: u64 = execute_deposit(ctx, amount_to_deposit)?;

    // Mengembalikan jumlah shares yang di-mint dalam Ok
    Ok(shares_minted)
}

// Fungsi publik untuk melakukan mint internal dengan handling u64::MAX
pub fn mint_internal(ctx: Context<Deposit>, shares: u64) -> Result<u64> {
    // Menentukan assets berdasarkan apakah shares adalah u64::MAX atau tidak
    let assets = if shares == u64::MAX {
        // Mengambil balance dari depositor_token_account jika shares adalah u64::MAX
        balance_of(&ctx.accounts.depositor_token_account.to_account_info())?
    } else {
        // No need to check for rounding error, previewMint rounds up.
        // Memanggil preview_mint untuk menghitung assets yang diperlukan untuk mint shares
        ctx.accounts.preview_mint(shares)?
    };

    // Memanggil execute_deposit dengan assets yang sudah dihitung
    execute_deposit(ctx, assets)?;

    // Mengembalikan jumlah assets yang di-deposit dalam Ok
    Ok(assets)
}
