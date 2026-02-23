use anchor_lang::prelude::*;
#[allow(deprecated)]
use solana_program::borsh0_10::try_from_slice_unchecked;

use crate::constants::FACTOR;
use crate::errors::ErrorCodes;
use crate::state::schema::msol_pool::State;
use crate::state::Price;
use library::math::{casting::Cast, safe_math::SafeMath};

// Memberikan harga dari 1e15 LAMPORTS staked SOL dalam SOL
pub fn read_msol_pool_source(msol_pool: &AccountInfo) -> Result<Price> {
    // 8 bytes padding di awal account data adalah default padding Anchor untuk discriminator
    #[allow(deprecated)]
    // Melakukan deserialisasi data dari account menjadi struct State dengan skip 8 bytes padding
    let stake_pool = try_from_slice_unchecked::<State>(&msol_pool.data.borrow()[8..])?;

    // Membuat struct Price dengan harga yang sudah dihitung
    let price = Price {
        // Menghitung harga exchange rate dengan multiplier FACTOR (10^15)
        price: get_exchange_rate(&stake_pool, FACTOR)?,
        // Mengatur exponent menjadi None (tidak ada desimal tambahan)
        exponent: None,
    };

    // Mengembalikan Price struct yang sudah dibuat
    Ok(price)
}

// Fungsi untuk menghitung exchange rate dari mSOL pool
fn get_exchange_rate(stake_pool: &State, multiplier: u128) -> Result<u128> {
    // Menghitung jumlah lamports yang sedang dalam proses unstake (cooling down)
    let pending_unstake_lamports = stake_pool
        // Mengambil delayed_unstake_cooling_down dari stake_system
        .stake_system
        .delayed_unstake_cooling_down
        // Menambahkan dengan emergency_cooling_down
        .safe_add(stake_pool.emergency_cooling_down)?
        // Mengkonversi dari u64 ke u128
        .cast()?;

    // Menghitung total lamports yang dikontrol oleh pool
    let total_controlled_lamports = stake_pool
        // Mengambil total_active_balance dari validator_system
        .validator_system
        .total_active_balance
        // Menambahkan dengan pending_unstake_lamports
        .safe_add(pending_unstake_lamports)?
        // Menambahkan dengan available_reserve_balance
        .safe_add(stake_pool.available_reserve_balance)?;

    // Menghitung effective staked lamports (total dikurangi circulating ticket balance)
    let effective_staked_lamports = total_controlled_lamports
        // Mengurangi dengan circulating_ticket_balance (menggunakan saturating_sub untuk menghindari underflow)
        .saturating_sub(stake_pool.circulating_ticket_balance)
        // Mengkonversi dari u64 ke u128
        .cast::<u128>()?;

    // Menghitung scaled pool lamports dengan mengalikan effective_staked_lamports dengan multiplier
    let scaled_pool_lamports = effective_staked_lamports.safe_mul(multiplier)?;
    // Mengambil total supply mSOL dari stake pool dan mengkonversi ke u128
    let total_supply: u128 = stake_pool.msol_supply.cast()?;

    // Melakukan pattern matching untuk menangani hasil pembagian
    match scaled_pool_lamports.safe_div(total_supply) {
        // Jika pembagian berhasil, mengembalikan nilai hasil pembagian
        Ok(val) => Ok(val),
        // Jika pembagian gagal (misalnya total_supply adalah 0), mengembalikan error InvalidPrice
        Err(_) => err!(ErrorCodes::InvalidPrice),
    }
}
