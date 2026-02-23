use anchor_lang::prelude::*;
#[allow(deprecated)]
use solana_program::borsh0_10::try_from_slice_unchecked;

use crate::constants::{FACTOR, MAX_FEE_CEILING, SECONDS_PER_HOUR};
use crate::errors::ErrorCodes;
use crate::events::LogStakePoolHighFeeDetected;
use crate::state::schema::stake_pool::{Fee, FutureEpoch, StakePool};
use crate::state::Price;
use library::math::{casting::Cast, safe_math::SafeMath};

// Memberikan harga dari 1e15 LAMPORTS staked SOL dalam SOL
pub fn read_stake_pool_source(stake_pool: &AccountInfo) -> Result<Price> {
    // Macro untuk mengizinkan penggunaan fungsi deprecated try_from_slice_unchecked
    #[allow(deprecated)]
    // Melakukan deserialisasi data dari account menjadi struct StakePool
    let stake_pool_data = try_from_slice_unchecked::<StakePool>(&stake_pool.data.borrow())?;

    // Mengambil timestamp Unix saat ini dari blockchain dan mengkonversi ke u64
    let now_ts = Clock::get()?.unix_timestamp as u64;
    // Mengambil timestamp Unix saat epoch dimulai dari blockchain dan mengkonversi ke u64
    let epoch_begin_ts = Clock::get()?.epoch_start_timestamp as u64;
    // Mengambil nomor epoch saat ini dari blockchain
    let epoch_num = Clock::get()?.epoch;

    // Menghitung waktu yang telah berlalu sejak awal epoch dalam detik
    let elapsed_since_epoch_start = now_ts.saturating_sub(epoch_begin_ts);

    // Menghitung epoch berikutnya yang perlu di-update (last_update_epoch + 1)
    let next_epoch_to_update = stake_pool_data.last_update_epoch + 1;
    // Memeriksa apakah stake pool belum di-refresh dengan harga terbaru
    if (next_epoch_to_update < epoch_num)
        // Jika epoch berikutnya sama dengan epoch saat ini dan waktu elapsed >= 1 jam
        || (next_epoch_to_update == epoch_num && elapsed_since_epoch_start >= SECONDS_PER_HOUR)
    {
        // Mengembalikan error jika stake pool belum di-refresh
        return err!(ErrorCodes::StakePoolNotRefreshed);
    }

    // Memeriksa apakah fee dari stake pool terlalu tinggi
    is_fee_too_high(&stake_pool_data, &stake_pool.key(), epoch_num)?;

    // Membuat struct Price dengan harga yang sudah dihitung
    let price = Price {
        // Menghitung harga exchange rate dengan multiplier FACTOR (10^15)
        price: get_exchange_rate(&stake_pool_data, FACTOR)?,
        // Mengatur exponent menjadi None (tidak ada desimal tambahan)
        exponent: None,
    };

    // Mengembalikan Price struct yang sudah dibuat
    Ok(price)
}

// Fungsi untuk menghitung exchange rate dari stake pool
fn get_exchange_rate(stake_pool: &StakePool, multiplier: u128) -> Result<u128> {
    // Menghitung jumlah lamports yang diskalakan dengan mengalikan total_lamports dengan multiplier
    let scaled_pool_lamports: u128 = multiplier.safe_mul(stake_pool.total_lamports.cast()?)?;
    // Mengambil total supply dari pool token dan mengkonversi ke u128
    let total_supply: u128 = stake_pool.pool_token_supply.cast()?;

    // Melakukan pattern matching untuk menangani hasil pembagian
    match scaled_pool_lamports.safe_div(total_supply) {
        // Jika pembagian berhasil, mengembalikan nilai hasil pembagian
        Ok(val) => Ok(val),
        // Jika pembagian gagal (misalnya total_supply adalah 0), mengembalikan error InvalidPrice
        Err(_) => err!(ErrorCodes::InvalidPrice),
    }
}

// Fungsi untuk memeriksa apakah fee saat ini terlalu tinggi
fn check_fee(fee: &Fee) -> Result<u64> {
    // Memeriksa apakah denominator adalah 0
    if fee.denominator == 0 {
        // Jika denominator adalah 0, maka fee adalah 0
        return Ok(0);
    }

    // Menghitung fee yang diskalakan dengan mengalikan numerator dengan 1000 dan membagi dengan denominator
    let fee_scaled = fee.numerator.safe_mul(1000)?.safe_div(fee.denominator)?;

    // Memeriksa apakah fee yang diskalakan melebihi batas maksimal (MAX_FEE_CEILING)
    if fee_scaled > MAX_FEE_CEILING {
        // Mengembalikan error jika fee terlalu tinggi
        return err!(ErrorCodes::FeeTooHigh);
    }

    // Mengembalikan fee yang sudah diskalakan jika valid
    Ok(fee_scaled)
}

// Fungsi untuk memeriksa apakah future fee terlalu tinggi
fn check_future_fee(
    // Future fee yang akan diterapkan di epoch berikutnya
    future_fee: &FutureEpoch<Fee>,
    // Alamat pubkey dari stake pool
    stake_pool_key: &Pubkey,
    // Nomor epoch saat ini
    epoch: u64,
) -> Result<()> {
    // Melakukan pattern matching berdasarkan status future_fee
    match future_fee {
        // Jika tidak ada future fee yang dijadwalkan
        FutureEpoch::None => Ok(()),
        // Jika ada future fee yang dijadwalkan (One atau Two)
        FutureEpoch::One(fee) | FutureEpoch::Two(fee) => {
            // Memeriksa apakah denominator adalah 0
            if fee.denominator == 0 {
                // Jika denominator adalah 0, maka fee adalah 0 (valid)
                return Ok(());
            }

            // Menghitung future fee yang diskalakan dengan mengalikan numerator dengan 1000 dan membagi dengan denominator
            let fee_scaled: u64 = fee.numerator.safe_mul(1000)?.safe_div(fee.denominator)?;

            // Memeriksa apakah future fee yang diskalakan melebihi batas maksimal
            if fee_scaled > MAX_FEE_CEILING {
                // Emit event untuk mencatat bahwa future fee terlalu tinggi terdeteksi
                emit!(LogStakePoolHighFeeDetected {
                    // Meneruskan alamat stake pool
                    stake_pool: *stake_pool_key,
                    // Meneruskan nomor epoch saat ini
                    epoch,
                });
            }

            // Mengembalikan Ok meskipun future fee terlalu tinggi (hanya emit event, tidak error)
            Ok(())
        }
    }
}

// Fungsi untuk memeriksa apakah semua fee dari stake pool terlalu tinggi
fn is_fee_too_high(stake_pool: &StakePool, stake_pool_key: &Pubkey, epoch: u64) -> Result<()> {
    // Memeriksa current fee untuk sol withdrawal
    check_fee(&stake_pool.sol_withdrawal_fee)?;
    // Memeriksa current fee untuk stake withdrawal
    check_fee(&stake_pool.stake_withdrawal_fee)?;
    // Memeriksa current fee untuk sol deposit
    check_fee(&stake_pool.sol_deposit_fee)?;
    // Memeriksa current fee untuk stake deposit
    check_fee(&stake_pool.stake_deposit_fee)?;

    // Memeriksa future fee untuk sol withdrawal yang dijadwalkan di epoch berikutnya
    check_future_fee(&stake_pool.next_sol_withdrawal_fee, stake_pool_key, epoch)?;
    // Memeriksa future fee untuk stake withdrawal yang dijadwalkan di epoch berikutnya
    check_future_fee(&stake_pool.next_stake_withdrawal_fee, stake_pool_key, epoch)?;

    // Mengembalikan Ok jika semua fee valid
    Ok(())
}
