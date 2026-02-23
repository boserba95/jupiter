use anchor_lang::prelude::*;
use anchor_lang::solana_program::program_pack::Pack;
use spl_token::state::Mint;

use crate::constants::JUP_LEND_ACCOUNTS_COUNT;
use crate::errors::ErrorCodes;
use crate::state::{Price, Sources};

use lending::state::Lending;
use lending::utils::calculate_new_token_exchange_price;
use lending_reward_rate_model::state::LendingRewardsRateModel;
use liquidity::state::TokenReserve;

use library::math::casting::Cast;

// JupLend prices stores exchange_price in 12 decimals of precision.
// Konstanta untuk jumlah desimal presisi harga exchange dari JupLend (12 desimal)
const JUP_LEND_DECIMALS: u8 = 12;

// 4 consecutive accounts for JupLend Sources
// Fungsi untuk memvalidasi bahwa 4 account JupLend berturut-turut valid
pub fn validate_jup_lend_sources(sources: &[Sources]) -> Result<()> {
    // Memeriksa apakah jumlah sumber adalah JUP_LEND_ACCOUNTS_COUNT (4)
    if sources.len() != JUP_LEND_ACCOUNTS_COUNT {
        // Mengembalikan error jika jumlah sumber tidak sesuai
        return err!(ErrorCodes::InvalidSourcesLength);
    }

    // Loop untuk memvalidasi setiap sumber dalam daftar
    for source in sources.iter() {
        // Memeriksa apakah sumber valid (pubkey, divisor, multiplier tidak 0, dll)
        if !source.is_valid() {
            // Mengembalikan error jika sumber tidak valid
            return err!(ErrorCodes::InvalidParams);
        }
        // Memeriksa apakah tipe sumber adalah JupLend
        if !source.is_jup_lend_source() {
            // Mengembalikan error jika tipe sumber bukan JupLend
            return err!(ErrorCodes::InvalidSource);
        }
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

/// Reads and calculates fresh exchange rate from JupLend
// Fungsi untuk membaca dan menghitung harga exchange terbaru dari JupLend
pub fn read_jup_lend_source(
    // Account info dari Lending account yang berisi data lending protocol
    lending_account: &AccountInfo,
    // Account info dari TokenReserve yang berisi data reserve token
    token_reserve_account: &AccountInfo,
    // Account info dari RateModel yang berisi data model suku bunga
    rate_model_account: &AccountInfo,
    // Account info dari fToken Mint yang berisi data mint token
    f_token_mint_account: &AccountInfo,
) -> Result<Price> {
    // Melakukan deserialisasi data dari lending account menjadi struct Lending
    let lending = Lending::try_deserialize(&mut lending_account.data.borrow().as_ref())?;

    // Melakukan deserialisasi data dari rate model account menjadi struct LendingRewardsRateModel
    let rate_model =
        LendingRewardsRateModel::try_deserialize(&mut rate_model_account.data.borrow().as_ref())?;

    // Melakukan deserialisasi data dari token reserve account menjadi struct TokenReserve
    let token_reserve =
        TokenReserve::try_deserialize(&mut token_reserve_account.data.borrow().as_ref())?;

    // Memeriksa apakah token_reserves_liquidity dalam lending sesuai dengan token_reserve_account
    if lending.token_reserves_liquidity != *token_reserve_account.key {
        // Mengembalikan error jika account tidak sesuai
        return err!(ErrorCodes::JupLendAccountMismatch);
    }
    // Memeriksa apakah rewards_rate_model dalam lending sesuai dengan rate_model_account
    if lending.rewards_rate_model != *rate_model_account.key {
        // Mengembalikan error jika account tidak sesuai
        return err!(ErrorCodes::JupLendAccountMismatch);
    }
    // Memeriksa apakah f_token_mint dalam lending sesuai dengan f_token_mint_account
    if lending.f_token_mint != *f_token_mint_account.key {
        // Mengembalikan error jika account tidak sesuai
        return err!(ErrorCodes::JupLendAccountMismatch);
    }

    // Meminjam data dari f_token_mint_account untuk membaca mint data
    let mint_data = f_token_mint_account.try_borrow_data()?;
    // Melakukan unpacking data mint dari slice menjadi struct Mint
    let f_token_mint = Mint::unpack_from_slice(&mint_data)?;
    // Mengambil total supply dari fToken mint
    let f_token_total_supply = f_token_mint.supply;

    // Menghitung harga exchange liquidity dari token reserve
    let (liquidity_exchange_price, _) = token_reserve.calculate_exchange_prices()?;

    // Menghitung harga exchange token baru berdasarkan liquidity exchange price dan lending data
    let token_exchange_price = calculate_new_token_exchange_price(
        // Mengkonversi liquidity_exchange_price dari u128 ke u64
        liquidity_exchange_price.cast()?,
        // Meneruskan referensi dari lending struct
        &lending,
        // Meneruskan referensi dari rate_model struct
        &rate_model,
        // Meneruskan total supply dari fToken
        f_token_total_supply,
    )?;

    // Memeriksa apakah token_exchange_price adalah 0 (tidak valid)
    if token_exchange_price == 0 {
        // Mengembalikan error jika harga exchange adalah 0
        return err!(ErrorCodes::InvalidPrice);
    }

    // Mengembalikan Price struct dengan harga exchange dan desimal presisi
    Ok(Price {
        // Mengkonversi token_exchange_price dari u64 ke u128 sebagai harga
        price: token_exchange_price as u128,
        // Mengatur exponent ke JUP_LEND_DECIMALS (12 desimal)
        exponent: Some(JUP_LEND_DECIMALS),
    })
}
