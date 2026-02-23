use anchor_lang::prelude::*;

use anchor_spl::token_interface::Mint;

use lending_reward_rate_model::state::LendingRewardsRateModel;

use crate::constant::*;
use crate::errors::*;
use crate::events::*;
use crate::state::state::*;

use library::math::{casting::*, safe_math::*};
use liquidity::state::TokenReserve;

// Fungsi untuk mengkonversi jumlah shares menjadi jumlah aset dengan harga exchange terbaru
pub fn convert_to_assets(
    // Referensi ke akun lending yang berisi data harga exchange
    lending: &Account<Lending>,
    // Referensi ke akun mint fToken untuk mendapatkan total supply
    f_token_mint: &InterfaceAccount<Mint>,
    // Referensi ke akun rate model untuk perhitungan rewards
    current_rate_model: &Account<LendingRewardsRateModel>,
    // Harga exchange liquidity terbaru dari liquidity program
    liquidity_exchange_price: u64,
    // Jumlah shares yang akan dikonversi menjadi aset
    shares: u64,
    // Flag untuk menentukan apakah pembulatan ke atas atau ke bawah
    round_up: bool,
) -> Result<u64> {
    // Menghitung harga exchange token terbaru berdasarkan rewards dan liquidity gains
    let token_exchange_price = calculate_new_token_exchange_price(
        // Meneruskan liquidity_exchange_price untuk perhitungan
        liquidity_exchange_price,
        // Meneruskan lending untuk mendapatkan data harga exchange lama
        lending,
        // Meneruskan current_rate_model untuk perhitungan rewards
        current_rate_model,
        // Meneruskan total supply fToken untuk perhitungan total aset
        f_token_mint.supply,
    )?;

    // Mengkonversi shares menjadi aset dengan mempertimbangkan pembulatan
    let assets = if round_up {
        // Jika round_up true, lakukan pembulatan ke atas
        shares
            // Mengkonversi shares dari u64 ke u128 untuk menghindari overflow
            .cast::<u128>()?
            // Mengalikan dengan token_exchange_price untuk mendapatkan nilai aset
            .safe_mul(token_exchange_price.cast()?)?
            // Membagi dengan EXCHANGE_PRICES_PRECISION dan membulatkan ke atas
            .safe_div_ceil(EXCHANGE_PRICES_PRECISION)?
            // Mengkonversi hasil kembali ke u64
            .cast::<u64>()?
    } else {
        // Jika round_up false, lakukan pembulatan ke bawah
        shares
            // Mengkonversi shares dari u64 ke u128 untuk menghindari overflow
            .cast::<u128>()?
            // Mengalikan dengan token_exchange_price untuk mendapatkan nilai aset
            .safe_mul(token_exchange_price.cast()?)?
            // Membagi dengan EXCHANGE_PRICES_PRECISION dan membulatkan ke bawah
            .safe_div(EXCHANGE_PRICES_PRECISION)?
            // Mengkonversi hasil kembali ke u64
            .cast::<u64>()?
    };

    // Mengembalikan jumlah aset dalam Ok
    Ok(assets)
}

// Fungsi untuk menghitung total aset yang ada dalam lending protocol
pub fn total_assets(
    // Referensi ke akun mint fToken untuk mendapatkan total supply
    f_token_mint: &InterfaceAccount<Mint>,
    // Harga exchange liquidity terbaru dari liquidity program
    liquidity_exchange_price: u64,
    // Referensi ke akun lending yang berisi data harga exchange
    lending: &Account<Lending>,
    // Referensi ke akun rate model untuk perhitungan rewards
    current_rate_model: &Account<LendingRewardsRateModel>,
) -> Result<u64> {
    // Mengambil total supply dari fToken mint
    let total_supply = f_token_mint.supply;

    // Menghitung harga exchange token terbaru berdasarkan rewards dan liquidity gains
    let token_exchange_price = calculate_new_token_exchange_price(
        // Meneruskan liquidity_exchange_price untuk perhitungan
        liquidity_exchange_price,
        // Meneruskan lending untuk mendapatkan data harga exchange lama
        lending,
        // Meneruskan current_rate_model untuk perhitungan rewards
        current_rate_model,
        // Meneruskan total supply fToken untuk perhitungan total aset
        f_token_mint.supply,
    )?;

    // totalAssets = (tokenExchangePrice * totalSupply) / EXCHANGE_PRICES_PRECISION
    // Menghitung total aset dengan mengalikan harga exchange dengan total supply
    let total_assets: u64 = token_exchange_price
        // Mengkonversi token_exchange_price dari u64 ke u128 untuk menghindari overflow
        .cast::<u128>()?
        // Mengalikan dengan total_supply untuk mendapatkan total aset
        .safe_mul(total_supply.cast()?)?
        // Membagi dengan EXCHANGE_PRICES_PRECISION untuk mendapatkan nilai sebenarnya
        .safe_div(EXCHANGE_PRICES_PRECISION)?
        // Mengkonversi hasil kembali ke u64
        .cast::<u64>()?;

    // Mengembalikan total aset dalam Ok
    Ok(total_assets)
}

// Fungsi untuk menghitung saldo liquidity dari jumlah supply position
pub fn get_liquidity_balance(
    // Jumlah aset yang terdaftar di supply position di liquidity program
    user_supply_position_amount: u64,
    // Harga exchange liquidity dari liquidity program
    liquidity_exchange_price: u64,
) -> Result<u64> {
    // Convert to actual balance using exchange price
    // Menghitung saldo liquidity dengan mengalikan supply position amount dengan harga exchange
    let balance: u64 = user_supply_position_amount
        // Mengkonversi user_supply_position_amount dari u64 ke u128 untuk menghindari overflow
        .cast::<u128>()?
        // Mengalikan dengan liquidity_exchange_price untuk mendapatkan saldo sebenarnya
        .safe_mul(liquidity_exchange_price.cast()?)?
        // Membagi dengan EXCHANGE_PRICES_PRECISION untuk mendapatkan nilai sebenarnya
        .safe_div(EXCHANGE_PRICES_PRECISION)?
        // Mengkonversi hasil kembali ke u64
        .cast::<u64>()?;

    // Mengembalikan saldo liquidity dalam Ok
    Ok(balance)
}

// Fungsi untuk mengambil harga exchange liquidity dari token reserve di liquidity program
pub fn get_liquidity_exchange_price<'info>(
    // Referensi ke AccountLoader yang berisi data token reserve
    token_reserve: &AccountLoader<'info, TokenReserve>,
) -> Result<u64> {
    // Memuat data dari AccountLoader untuk mengakses token reserve
    let token_reserve = token_reserve.load()?;
    // Memanggil calculate_exchange_prices untuk mendapatkan harga exchange supply dan borrow
    let (supply_exchange_price, _) = token_reserve.calculate_exchange_prices()?;
    // Mengkonversi supply_exchange_price ke u64 dan mengembalikan dalam Ok
    Ok(supply_exchange_price.cast()?)
}

// Fungsi untuk menghitung harga exchange token terbaru dengan mempertimbangkan rewards dan liquidity gains
pub fn calculate_new_token_exchange_price(
    // Harga exchange liquidity terbaru dari liquidity program
    new_liquidity_exchange_price: u64,
    // Referensi ke akun lending yang berisi data harga exchange lama
    lending: &Lending,
    // Referensi ke akun rate model untuk mendapatkan rewards rate
    current_rate_model: &LendingRewardsRateModel,
    // Total supply fToken untuk perhitungan total aset
    f_token_total_supply: u64,
) -> Result<u64> {
    // Mengambil harga exchange token lama dari lending account
    let old_token_exchange_price: u64 = lending.token_exchange_price;
    // Mengambil harga exchange liquidity lama dari lending account
    let old_liquidity_exchange_price: u64 = lending.liquidity_exchange_price;

    // Memeriksa apakah harga exchange liquidity baru lebih kecil dari yang lama (tidak boleh turun)
    if new_liquidity_exchange_price < old_liquidity_exchange_price {
        // Mengembalikan error jika harga exchange liquidity tidak sesuai
        return Err(ErrorCodes::FTokenLiquidityExchangePriceUnexpected.into());
    }

    // Mengambil timestamp Unix saat ini dari Clock sysvar
    let curr_timestamp: u128 = Clock::get()?.unix_timestamp.cast()?;
    // Menghitung total aset dengan mengalikan harga exchange token lama dengan total supply
    let total_assets = old_token_exchange_price
        // Mengkonversi old_token_exchange_price dari u64 ke u128 untuk menghindari overflow
        .cast::<u128>()?
        // Mengalikan dengan f_token_total_supply untuk mendapatkan total aset
        .safe_mul(f_token_total_supply.cast()?)?
        // Membagi dengan EXCHANGE_PRICES_PRECISION untuk mendapatkan nilai sebenarnya
        .safe_div(EXCHANGE_PRICES_PRECISION)?
        // Mengkonversi hasil ke u128
        .cast()?;

    // Mengambil informasi rewards rate dari rate model berdasarkan total aset
    let (
        // Rewards rate untuk periode rewards saat ini
        mut current_rewards_rate,
        // Waktu mulai periode rewards saat ini
        current_start_time,
        // Waktu akhir periode rewards saat ini
        current_end_time,
        // Waktu mulai periode rewards berikutnya
        next_start_time,
        // Waktu akhir periode rewards berikutnya
        next_end_time,
        // Rewards rate untuk periode rewards berikutnya
        mut next_rewards_rate,
    ) = current_rate_model.get_rate(total_assets)?;

    // Menginisialisasi last_update_timestamp dengan timestamp terakhir update dari lending
    let mut last_update_timestamp: u64 = lending.last_update_timestamp;
    // Menginisialisasi total_rewards_return untuk menyimpan total return dari rewards
    let mut total_rewards_return: u128 = 0;

    // Process current rewards period if applicable
    // Memeriksa apakah periode rewards saat ini valid dan perlu diproses
    if current_start_time > 0
        // Memeriksa apakah rewards rate saat ini lebih besar dari 0
        && current_rewards_rate > 0
        // Memeriksa apakah last_update_timestamp lebih kecil dari akhir periode rewards saat ini
        && last_update_timestamp < current_end_time
    {
        // Memeriksa apakah current_rewards_rate melebihi batas maksimal
        if current_rewards_rate > MAX_REWARDS_RATE {
            // Mengatur current_rewards_rate menjadi 0 jika melebihi batas maksimal
            current_rewards_rate = 0;
        }

        // Ensure we don't start before the actual rewards start time
        // Memeriksa apakah last_update_timestamp lebih kecil dari waktu mulai rewards
        if last_update_timestamp < current_start_time {
            // Mengatur last_update_timestamp ke current_start_time untuk memastikan tidak dimulai sebelum rewards dimulai
            last_update_timestamp = current_start_time;
        }

        // Menentukan akhir periode rewards saat ini yang perlu diproses
        let current_period_end = if curr_timestamp < current_end_time.cast()? {
            // Jika timestamp saat ini masih dalam periode rewards, gunakan timestamp saat ini
            curr_timestamp // Still in current rewards period
        } else {
            // Jika periode rewards sudah berakhir, gunakan waktu akhir periode
            current_end_time.cast()? // Current rewards have ended, but we process up to end_time
        };

        // Only process if there's actually time to account for
        // Memeriksa apakah ada waktu yang perlu diproses (current_period_end > last_update_timestamp)
        if current_period_end > last_update_timestamp.cast()? {
            // Menghitung selisih waktu antara current_period_end dan last_update_timestamp
            let time_diff: u128 = current_period_end - last_update_timestamp.cast::<u128>()?;
            // Menghitung rewards return untuk periode saat ini
            let current_rewards_return = current_rewards_rate
                // Mengkonversi current_rewards_rate dari u64 ke u128 untuk menghindari overflow
                .cast::<u128>()?
                // Mengalikan dengan time_diff untuk mendapatkan total rewards untuk periode ini
                .safe_mul(time_diff)?
                // Membagi dengan SECONDS_PER_YEAR untuk mendapatkan rewards rate per detik
                .safe_div(SECONDS_PER_YEAR)?;

            // Menambahkan current_rewards_return ke total_rewards_return
            total_rewards_return = total_rewards_return.safe_add(current_rewards_return)?;

            // Update the tracking timestamp
            // Mengatur last_update_timestamp ke current_period_end untuk tracking periode berikutnya
            last_update_timestamp = current_period_end.cast()?;
        }
    }

    // Process next rewards period if applicable
    // This handles the case where current rewards ended and next rewards have started
    // Memeriksa apakah periode rewards berikutnya valid dan perlu diproses
    if next_start_time > 0
        // Memeriksa apakah next_end_time lebih besar dari 0
        && next_end_time > 0
        // Memeriksa apakah rewards rate berikutnya lebih besar dari 0
        && next_rewards_rate > 0
        // Memeriksa apakah timestamp saat ini sudah melampaui waktu mulai periode rewards berikutnya
        && curr_timestamp > next_start_time.cast()?
    {
        // Memeriksa apakah next_rewards_rate melebihi batas maksimal
        if next_rewards_rate > MAX_REWARDS_RATE.cast()? {
            // Mengatur next_rewards_rate menjadi 0 jika melebihi batas maksimal
            next_rewards_rate = 0;
        }

        // Determine the start of the next period we need to process
        // Menentukan awal periode rewards berikutnya yang perlu diproses
        let next_period_start = if last_update_timestamp < next_start_time {
            // Jika last_update_timestamp lebih kecil dari next_start_time, gunakan next_start_time
            next_start_time.cast()?
        } else {
            // Jika last_update_timestamp sudah melampaui next_start_time, gunakan last_update_timestamp
            last_update_timestamp.cast()?
        };

        // Determine the end of the next period we need to process
        // Menentukan akhir periode rewards berikutnya yang perlu diproses
        let next_period_end = if curr_timestamp < next_end_time.cast()? {
            // Jika timestamp saat ini masih dalam periode rewards berikutnya, gunakan timestamp saat ini
            curr_timestamp // Still in next rewards period
        } else {
            // Jika periode rewards berikutnya sudah berakhir, gunakan waktu akhir periode
            next_end_time.cast()? // Next rewards have also ended
        };

        // Only process if there's actually time to account for
        // Memeriksa apakah ada waktu yang perlu diproses (next_period_end > next_period_start)
        if next_period_end > next_period_start {
            // Menghitung selisih waktu antara next_period_end dan next_period_start
            let time_diff = next_period_end - next_period_start;
            // Menghitung rewards return untuk periode berikutnya
            let next_rewards_return = next_rewards_rate
                // Mengkonversi next_rewards_rate dari u64 ke u128 untuk menghindari overflow
                .cast::<u128>()?
                // Mengalikan dengan time_diff untuk mendapatkan total rewards untuk periode ini
                .safe_mul(time_diff)?
                // Membagi dengan SECONDS_PER_YEAR untuk mendapatkan rewards rate per detik
                .safe_div(SECONDS_PER_YEAR)?;

            // Menambahkan next_rewards_return ke total_rewards_return
            total_rewards_return = total_rewards_return.safe_add(next_rewards_return)?;
        }
    }

    // Calculate total return including both liquidity gains and rewards
    // Menghitung return dari liquidity gains (selisih harga exchange liquidity)
    let liquidity_return_percent = new_liquidity_exchange_price
        // Menghitung selisih antara harga exchange liquidity baru dan lama
        .safe_sub(old_liquidity_exchange_price)?
        // Mengkonversi hasil ke u128 untuk menghindari overflow
        .cast::<u128>()?
        // Mengalikan dengan RETURN_PERCENT_PRECISION untuk mendapatkan persentase
        .safe_mul(RETURN_PERCENT_PRECISION)?
        // Membagi dengan harga exchange liquidity lama untuk mendapatkan persentase return
        .safe_div(old_liquidity_exchange_price.cast()?)?;

    // Menambahkan total_rewards_return dengan liquidity_return_percent untuk mendapatkan total return
    let total_return_in_percent = total_rewards_return.safe_add(liquidity_return_percent)?;

    // Calculate new token exchange price
    // Menghitung harga exchange token baru dengan menambahkan return ke harga exchange token lama
    let new_token_exchange_price: u64 = old_token_exchange_price.safe_add(
        // Menghitung penambahan harga exchange token berdasarkan total return
        old_token_exchange_price
            // Mengkonversi old_token_exchange_price dari u64 ke u128 untuk menghindari overflow
            .cast::<u128>()?
            // Mengalikan dengan total_return_in_percent untuk mendapatkan penambahan harga
            .safe_mul(total_return_in_percent)?
            // Membagi dengan RETURN_PERCENT_PRECISION untuk mendapatkan nilai sebenarnya
            .safe_div(RETURN_PERCENT_PRECISION)?
            // Mengkonversi hasil kembali ke u64
            .cast()?,
    )?;

    // Mengembalikan harga exchange token baru dalam Ok
    Ok(new_token_exchange_price)
}

// Fungsi untuk memperbarui harga exchange token dan liquidity di lending account
pub fn update_rates(
    // Referensi mutable ke akun lending yang akan diperbarui
    lending: &mut Account<Lending>,
    // Referensi ke akun mint fToken untuk mendapatkan total supply
    f_token_mint: &InterfaceAccount<Mint>,
    // Referensi ke akun rate model untuk perhitungan rewards
    current_rate_model: &Account<LendingRewardsRateModel>,
    // Harga exchange liquidity terbaru dari liquidity program
    liquidity_exchange_price: u64,
) -> Result<u64> {
    // Menghitung harga exchange token terbaru berdasarkan rewards dan liquidity gains
    let token_exchange_price = calculate_new_token_exchange_price(
        // Meneruskan liquidity_exchange_price untuk perhitungan
        liquidity_exchange_price,
        // Meneruskan lending untuk mendapatkan data harga exchange lama
        lending,
        // Meneruskan current_rate_model untuk perhitungan rewards
        current_rate_model,
        // Meneruskan total supply fToken untuk perhitungan total aset
        f_token_mint.supply,
    )?;

    // Mengatur token_exchange_price di lending account dengan nilai yang baru
    lending.token_exchange_price = token_exchange_price;
    // Mengatur liquidity_exchange_price di lending account dengan nilai yang baru
    lending.liquidity_exchange_price = liquidity_exchange_price;
    // Mengatur last_update_timestamp di lending account dengan timestamp Unix saat ini
    lending.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;

    // Emit event LogUpdateRates untuk mencatat perubahan harga exchange
    emit!(LogUpdateRates {
        // Meneruskan token_exchange_price ke event
        token_exchange_price,
        // Meneruskan liquidity_exchange_price ke event
        liquidity_exchange_price,
    });

    // Mengembalikan harga exchange token baru dalam Ok
    Ok(token_exchange_price)
}
