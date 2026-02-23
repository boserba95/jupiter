use anchor_lang::prelude::*;

use crate::constant::*;
use crate::events::*;
use crate::invokes::*;
use crate::state::*;
use crate::utils::helpers::{get_liquidity_exchange_price, update_rates};

use library::{
    math::{casting::*, safe_math::*},
    token::*,
};

// Fungsi untuk melakukan withdraw dari liquidity program
fn withdraw_from_liquidity(ctx: &Context<Withdraw>, amount: u64) -> Result<u64> {
    // Mengambil pubkey dari mint token yang akan di-withdraw
    let mint_key: Pubkey = ctx.accounts.mint.key();
    // Mengambil pubkey dari f_token mint yang akan di-burn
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

    // Memanggil operate_with_signer untuk melakukan operasi withdraw di liquidity program
    let (supply_ex_price, _) = ctx.accounts.get_withdraw_accounts().operate_with_signer(
        // Membuat parameter operasi dengan supply_amount negatif untuk withdraw
        OperateInstructionParams {
            // Mengatur supply_amount dengan amount negatif (untuk withdraw)
            supply_amount: -(amount.cast()?), // Negative for withdrawing
            // Mengatur borrow_amount menjadi 0 karena ini operasi withdraw
            borrow_amount: 0,
            // Mengatur withdraw_to ke signer address (penerima token yang di-withdraw)
            withdraw_to: ctx.accounts.signer.key(), // withdraw to signer address itself, as this is withdraw instruction
            // Mengatur borrow_to ke liquidity address (tidak ada borrow dalam withdraw)
            borrow_to: ctx.accounts.liquidity.key(), // default borrow_to will be liquidity address itself
        },
        // Meneruskan signer seeds untuk PDA signing
        signer_seeds,
    )?;

    // Mengembalikan harga exchange supply dari liquidity program dalam Ok
    Ok(supply_ex_price)
}

// Fungsi untuk mengeksekusi withdraw dan menghitung shares yang akan di-burn
fn execute_withdraw(ctx: Context<Withdraw>, assets: u64) -> Result<u64> {
    // Mendapatkan referensi mutable ke akun lending
    let lending = &mut ctx.accounts.lending;

    // Mengambil harga exchange liquidity dari token reserve
    let liquidity_exchange_price =
        get_liquidity_exchange_price(&ctx.accounts.supply_token_reserves_liquidity)?;

    // Update rates and get current token exchange price
    // Memperbarui harga exchange token dan liquidity di lending account
    let token_exchange_price = update_rates(
        // Meneruskan lending untuk diperbarui
        lending,
        // Meneruskan f_token_mint untuk perhitungan
        &ctx.accounts.f_token_mint,
        // Meneruskan rewards_rate_model untuk perhitungan
        &ctx.accounts.rewards_rate_model,
        // Meneruskan liquidity_exchange_price untuk perhitungan
        liquidity_exchange_price,
    )?;

    // Burn shares for assets amount: assets * EXCHANGE_PRICES_PRECISION / token_exchange_price. Rounded up.
    // Note to be extra safe we do the shares burn before the withdrawFromLiquidity, even though that would return the
    // updated liquidityExchangePrice and thus save gas.
    // Menghitung jumlah shares yang akan di-burn dengan pembulatan ke atas
    let shares_to_burn: u64 = assets
        // Mengkonversi assets dari u64 ke u128 untuk menghindari overflow
        .cast::<u128>()?
        // Mengalikan dengan EXCHANGE_PRICES_PRECISION untuk konversi
        .safe_mul(EXCHANGE_PRICES_PRECISION)?
        // Membagi dengan token_exchange_price dan membulatkan ke atas
        .safe_div_ceil(token_exchange_price.cast()?)?
        // Mengkonversi hasil kembali ke u64
        .cast::<u64>()?;

    /*
        The `safe_div_ceil` function is designed to round up the result of multiplication followed by division.
        Given non-zero `assets` and the rounding-up behavior of this function, `shares_to_burn` will always
        be at least 1 if there's any remainder in the division.
        Thus, if `assets` is non-zero, `shares_to_burn` can never be 0. The nature of the function ensures
        that even the smallest fractional result (greater than 0) will be rounded up to 1. Hence, there's no need
        to check for a rounding error that results in 0.
    */

    // Burn the shares from the signer or owner
    // Memanggil burn untuk membakar shares dari owner_token_account
    burn(
        // Meneruskan f_token_mint yang akan di-burn
        ctx.accounts.f_token_mint.to_account_info(),
        // Meneruskan owner_token_account yang akan di-burn
        ctx.accounts.owner_token_account.to_account_info(),
        // Meneruskan signer sebagai authority untuk burn
        ctx.accounts.signer.to_account_info(),
        // Meneruskan token_program untuk operasi burn
        ctx.accounts.token_program.to_account_info(),
        // Meneruskan jumlah shares yang akan di-burn
        shares_to_burn,
    )?;

    // Withdraw from liquidity directly to receiver
    // Memanggil withdraw_from_liquidity untuk melakukan withdraw dari liquidity program
    withdraw_from_liquidity(&ctx, assets)?;

    // Emit event LogWithdraw untuk mencatat transaksi withdraw
    emit!(LogWithdraw {
        // Meneruskan signer sebagai sender
        sender: ctx.accounts.signer.key(),
        // Meneruskan signer sebagai receiver
        receiver: ctx.accounts.signer.key(),
        // Meneruskan signer sebagai owner
        owner: ctx.accounts.signer.key(),
        // Meneruskan assets sebagai jumlah aset yang di-withdraw
        assets,
        // Meneruskan shares_to_burn sebagai jumlah shares yang di-burn
        shares_burned: shares_to_burn,
    });

    // Mengembalikan jumlah shares yang di-burn dalam Ok
    Ok(shares_to_burn)
}

// Fungsi publik untuk melakukan withdraw internal dengan handling u64::MAX
pub fn withdraw_internal(ctx: Context<Withdraw>, assets: u64) -> Result<u64> {
    // Menginisialisasi assets_to_withdraw dengan assets yang diberikan
    let mut assets_to_withdraw = assets;

    // Memeriksa apakah assets adalah u64::MAX (withdraw seluruh balance)
    if assets == u64::MAX {
        // Mengambil balance dari owner_token_account jika assets adalah u64::MAX
        let f_token_balance = balance_of(&ctx.accounts.owner_token_account.to_account_info())?;

        // Memanggil preview_redeem untuk menghitung assets dari f_token_balance
        assets_to_withdraw = ctx.accounts.preview_redeem(f_token_balance)?;
    }

    // Memanggil execute_withdraw dengan assets_to_withdraw yang sudah ditentukan
    let shares_burned = execute_withdraw(ctx, assets_to_withdraw)?;

    // Mengembalikan jumlah shares yang di-burn dalam Ok
    Ok(shares_burned)
}

// Fungsi publik untuk melakukan redeem internal dengan handling u64::MAX
pub fn redeem_internal(ctx: Context<Withdraw>, shares: u64) -> Result<u64> {
    // Menginisialisasi shares_to_redeem dengan shares yang diberikan
    let mut shares_to_redeem = shares;

    // Memeriksa apakah shares adalah u64::MAX (redeem seluruh balance)
    if shares == u64::MAX {
        // Mengambil balance dari owner_token_account jika shares adalah u64::MAX
        shares_to_redeem = balance_of(&ctx.accounts.owner_token_account.to_account_info())?;
    }

    // Memanggil preview_redeem untuk menghitung assets dari shares_to_redeem
    let assets = ctx.accounts.preview_redeem(shares_to_redeem)?;
    // Memanggil withdraw_internal untuk melakukan withdraw dengan assets yang dihitung
    withdraw_internal(ctx, assets)?;

    // Mengembalikan jumlah assets yang diterima dalam Ok
    Ok(assets)
}
