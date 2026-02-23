use anchor_lang::prelude::*;
#[allow(deprecated)]
use solana_program::borsh0_10::try_from_slice_unchecked;

use pyth_solana_receiver_sdk::{
    error::GetPriceError,
    price_update::{Price as PythPrice, PriceUpdateV2, VerificationLevel},
};

use crate::constants::*;
use crate::errors::ErrorCodes;
use crate::state::Price;

use library::math::casting::Cast;
use library::math::safe_math::SafeMath;

// Fungsi untuk membaca harga dari sumber Pyth oracle
pub fn read_pyth_source(
    // Account info dari Pyth price update yang berisi data harga terbaru
    pyth_price_update: &AccountInfo,
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<Price> {
    // Meminjam data dari account Pyth price update
    let price_update_data = pyth_price_update.data.borrow();

    // Macro untuk mengizinkan penggunaan fungsi deprecated try_from_slice_unchecked
    #[allow(deprecated)]
    // Melakukan deserialisasi data dari account menjadi struct PriceUpdateV2 dengan skip 8 bytes padding
    let price_update = try_from_slice_unchecked::<PriceUpdateV2>(&price_update_data.as_ref()[8..])?;

    // Memeriksa apakah verification level dari price update adalah Full atau lebih tinggi
    if !price_update.verification_level.gte(VerificationLevel::Full) {
        // Mengembalikan error jika verification level tidak cukup
        return err!(ErrorCodes::PriceNotValid);
    }

    // Menentukan maximum age berdasarkan flag is_liquidate
    let maximum_age = if is_liquidate.is_some() && is_liquidate.unwrap() {
        // Jika operasi liquidate, gunakan MAX_AGE_LIQUIDATE (2 jam)
        MAX_AGE_LIQUIDATE
    } else {
        // Jika operasi normal, gunakan MAX_AGE_OPERATE (10 menit)
        MAX_AGE_OPERATE
    };

    // Mengambil harga dari price update yang tidak lebih lama dari maximum_age
    let sdk_price = price_update
        // Memanggil method get_price_no_older_than dengan parameter clock, maximum_age, dan feed_id
        .get_price_no_older_than(
            // Mengambil clock saat ini dari blockchain
            &Clock::get()?,
            // Meneruskan maximum_age yang sudah ditentukan
            maximum_age,
            // Mengambil feed_id dari price_message
            &price_update.price_message.feed_id,
        )
        // Menangani error dengan map_err dan mengkonversi ke ProgramError
        .map_err(|err| -> ProgramError { map_pyth_get_price_error(err).into() })?;

    // Melakukan destructuring pada sdk_price untuk mengambil field-field yang diperlukan
    let PythPrice {
        // Harga dari Pyth oracle
        price,
        // Confidence interval dari harga
        conf,
        // Timestamp Unix ketika harga dipublikasikan
        publish_time,
        // Exponent yang menunjukkan jumlah desimal harga
        exponent,
    } = sdk_price;

    // if price is 0 or exponent is greater than 0, return error
    // Memeriksa apakah harga adalah 0 atau lebih kecil atau exponent lebih besar dari 0
    if price <= 0 || exponent > 0 {
        // Mengembalikan error jika harga tidak valid
        return err!(ErrorCodes::PriceNotValid);
    }

    // Memeriksa apakah ini operasi liquidate atau normal untuk validasi confidence
    if is_liquidate.is_some() && is_liquidate.unwrap() {
        // Jika operasi liquidate, gunakan CONFIDENCE_SCALE_FACTOR_LIQUIDATE (25)
        if conf.safe_mul(CONFIDENCE_SCALE_FACTOR_LIQUIDATE)? > price.abs() as u64 {
            // Mengembalikan error jika confidence tidak cukup tinggi untuk liquidate
            return err!(ErrorCodes::PriceConfidenceNotSufficient);
        }
    } else {
        // Jika operasi normal, gunakan CONFIDENCE_SCALE_FACTOR_OPERATE (50)
        if conf.safe_mul(CONFIDENCE_SCALE_FACTOR_OPERATE)? > price.abs() as u64 {
            // Mengembalikan error jika confidence tidak cukup tinggi untuk operasi normal
            return err!(ErrorCodes::PriceConfidenceNotSufficient);
        }
    }

    // Mengembalikan Price struct dengan harga dan exponent yang sudah divalidasi
    Ok(Price {
        // Mengkonversi harga dari i64 ke u128
        price: price.cast()?,
        // Mengambil nilai absolut dari exponent dan mengkonversi ke u8
        exponent: Some(exponent.abs().cast()?),
    })
}

// Fungsi untuk memetakan error dari Pyth SDK ke error codes program
fn map_pyth_get_price_error(err: GetPriceError) -> Error {
    // Melakukan pattern matching berdasarkan tipe error dari Pyth
    match err {
        // Jika error adalah PriceTooOld, kembalikan ErrorCodes::PriceTooOld
        GetPriceError::PriceTooOld => Error::from(ErrorCodes::PriceTooOld),
        // Jika error adalah MismatchedFeedId, FeedIdMustBe32Bytes, atau FeedIdNonHexCharacter
        GetPriceError::MismatchedFeedId
        | GetPriceError::FeedIdMustBe32Bytes
        | GetPriceError::FeedIdNonHexCharacter => Error::from(ErrorCodes::InvalidSource),
        // Jika error adalah InsufficientVerificationLevel, kembalikan ErrorCodes::PriceNotValid
        GetPriceError::InsufficientVerificationLevel => Error::from(ErrorCodes::PriceNotValid),
        // Jika error adalah InvalidWindowSize, kembalikan ErrorCodes::PriceTooOld
        GetPriceError::InvalidWindowSize => Error::from(ErrorCodes::PriceTooOld),
    }
}
