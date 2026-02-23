use anchor_lang::prelude::*;

use crate::{errors::ErrorCodes, state::*};

// Fungsi untuk mengambil harga exchange terbaru dari vault dan liquidity
pub fn get_exchange_prices(ctx: Context<GetExchangePrices>) -> Result<(u128, u128, u128, u128)> {
    // Memuat state vault dari akun context
    let vault_state = &ctx.accounts.vault_state.load()?;
    // Memuat config vault dari akun context
    let vault_config = &ctx.accounts.vault_config.load()?;
    // Mengambil referensi akun supply token reserves dari liquidity
    let supply_token_reserves = &ctx.accounts.supply_token_reserves;
    // Mengambil referensi akun borrow token reserves dari liquidity
    let borrow_token_reserves = &ctx.accounts.borrow_token_reserves;

    // Memeriksa apakah vault_id di config sesuai dengan vault_id di state
    if vault_config.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memuat supply token reserves dan memeriksa apakah mint sesuai dengan supply_token di config
    if supply_token_reserves.load()?.mint != vault_config.supply_token {
        // Mengembalikan error jika supply mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memuat borrow token reserves dan memeriksa apakah mint sesuai dengan borrow_token di config
    if borrow_token_reserves.load()?.mint != vault_config.borrow_token {
        // Mengembalikan error jika borrow mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Memanggil fungsi load_exchange_prices untuk menghitung dan mengembalikan harga exchange terbaru
    // Mengembalikan tuple (liquidity_supply_ex_price, liquidity_borrow_ex_price, vault_supply_ex_price, vault_borrow_ex_price)
    Ok(vault_state.load_exchange_prices(
        vault_config,
        supply_token_reserves,
        borrow_token_reserves,
    )?)
}
