use anchor_lang::prelude::*;

use crate::constants::{
    LOWER_DECIMALS_OPERATE, MAX_TOKEN_DECIMALS, MINIMUM_BRANCH_DEBT,
    MINIMUM_BRANCH_DEBT_LOWER_DECIMALS, MINIMUM_TICK_DEBT, MINIMUM_TICK_DEBT_LOWER_DECIMALS,
    MIN_DEBT, MIN_DEBT_LOWER_DECIMALS,
};
use crate::errors::ErrorCodes;

use library::math::casting::*;
use library::math::safe_math::*;

// Fungsi untuk mengambil minimum debt tick berdasarkan jumlah desimal token
pub fn get_minimum_tick_debt(decimals: u8) -> Result<u128> {
    // Memilih minimum tick debt berdasarkan apakah desimal >= LOWER_DECIMALS_OPERATE (4)
    let minimum_tick_debt = if decimals >= LOWER_DECIMALS_OPERATE {
        // Jika desimal >= 4, gunakan MINIMUM_TICK_DEBT standar
        MINIMUM_TICK_DEBT
    } else {
        // Jika desimal < 4, gunakan MINIMUM_TICK_DEBT_LOWER_DECIMALS yang lebih besar
        MINIMUM_TICK_DEBT_LOWER_DECIMALS
    };

    // Menskalakan minimum tick debt sesuai dengan jumlah desimal token dan mengembalikannya
    Ok(scale_amounts(minimum_tick_debt.cast()?, decimals)?.cast()?)
}

// Fungsi untuk mengambil minimum debt berdasarkan jumlah desimal token
pub fn get_minimum_debt(decimals: u8) -> Result<u128> {
    // Memilih minimum debt berdasarkan apakah desimal >= LOWER_DECIMALS_OPERATE (4)
    let minimum_debt = if decimals >= LOWER_DECIMALS_OPERATE {
        // Jika desimal >= 4, gunakan MIN_DEBT standar
        MIN_DEBT
    } else {
        // Jika desimal < 4, gunakan MIN_DEBT_LOWER_DECIMALS yang lebih besar
        MIN_DEBT_LOWER_DECIMALS
    };

    // Menskalakan minimum debt sesuai dengan jumlah desimal token dan mengembalikannya
    Ok(scale_amounts(minimum_debt.cast()?, decimals)?.cast()?)
}

// Fungsi untuk mengambil minimum branch debt berdasarkan jumlah desimal token
pub fn get_minimum_branch_debt(decimals: u8) -> Result<u128> {
    // Memilih minimum branch debt berdasarkan apakah desimal >= LOWER_DECIMALS_OPERATE (4)
    let minimum_branch_debt = if decimals >= LOWER_DECIMALS_OPERATE {
        // Jika desimal >= 4, gunakan MINIMUM_BRANCH_DEBT standar
        MINIMUM_BRANCH_DEBT
    } else {
        // Jika desimal < 4, gunakan MINIMUM_BRANCH_DEBT_LOWER_DECIMALS yang lebih besar
        MINIMUM_BRANCH_DEBT_LOWER_DECIMALS
    };

    // Menskalakan minimum branch debt sesuai dengan jumlah desimal token dan mengembalikannya
    Ok(scale_amounts(minimum_branch_debt.cast()?, decimals)?.cast()?)
}

// Fungsi private untuk menghitung faktor skala berdasarkan jumlah desimal token
fn get_scale(decimals: u8) -> Result<u128> {
    // Memeriksa apakah jumlah desimal tidak melebihi maksimum yang diizinkan (9 desimal)
    if decimals <= MAX_TOKEN_DECIMALS {
        // Menghitung skala sebagai 10^(MAX_TOKEN_DECIMALS - decimals)
        // Contoh: jika decimals=6, skala = 10^(9-6) = 10^3 = 1000
        Ok(10u128.pow((MAX_TOKEN_DECIMALS - decimals).cast()?))
    } else {
        // Mengembalikan error jika desimal melebihi maksimum
        return Err(error!(ErrorCodes::VaultInvalidDecimals));
    }
}

// Fungsi untuk menskalakan jumlah sesuai dengan jumlah desimal token (perkalian)
pub fn scale_amounts(amount: i128, decimals: u8) -> Result<i128> {
    // Mengambil faktor skala berdasarkan jumlah desimal
    let scale: u128 = get_scale(decimals)?;
    // Mengalikan jumlah dengan faktor skala dan mengembalikannya
    Ok(amount.safe_mul(scale.cast()?)?)
}

// Fungsi untuk membatalkan skala jumlah sesuai dengan jumlah desimal token (pembagian ke bawah)
pub fn unscale_amounts(amount: i128, decimals: u8) -> Result<i128> {
    // Mengambil faktor skala berdasarkan jumlah desimal
    let scale: u128 = get_scale(decimals)?;
    // Membagi jumlah dengan faktor skala (pembulatan ke bawah) dan mengembalikannya
    Ok(amount.safe_div(scale.cast()?)?)
}

// Fungsi untuk membatalkan skala jumlah sesuai dengan jumlah desimal token (pembagian ke atas)
pub fn unscale_amounts_up(amount: i128, decimals: u8) -> Result<i128> {
    // Mengambil faktor skala berdasarkan jumlah desimal
    let scale: u128 = get_scale(decimals)?;
    // Membagi jumlah dengan faktor skala (pembulatan ke atas) dan mengembalikannya
    Ok(amount.safe_div_ceil(scale.cast()?)?)
}