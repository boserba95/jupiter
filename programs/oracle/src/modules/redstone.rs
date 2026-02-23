use anchor_lang::prelude::*;
#[allow(deprecated)]
use solana_program::borsh0_10::try_from_slice_unchecked;

use crate::constants::MILLISECONDS_PER_SECOND;
use crate::errors::ErrorCodes;
use crate::helper::verify_publish_time;
use crate::state::schema::{RedstoneFeed, U256_BYTE_SIZE, U64_START_INDEX};
use crate::state::Price;
use library::math::casting::Cast;

// Fungsi untuk mengekstrak harga dari array byte big-endian 256-bit
fn get_price(raw_be_value: &[u8; U256_BYTE_SIZE]) -> Result<u128> {
    // Memeriksa apakah semua byte sebelum U64_START_INDEX adalah 0 (untuk mendeteksi overflow)
    if !raw_be_value.iter().take(U64_START_INDEX).all(|&v| v == 0) {
        // Mengembalikan error jika ada byte non-zero yang menunjukkan overflow
        return Err(error!(ErrorCodes::RedstonePriceOverflow));
    }

    // Mengekstrak 8 byte terakhir dari array dan mengkonversi dari big-endian ke u64
    let value = u64::from_be_bytes(raw_be_value[U64_START_INDEX..].try_into().unwrap());

    // Mengkonversi u64 ke u128 dan mengembalikannya
    Ok(value.cast()?)
}

// Fungsi untuk membaca harga dari sumber Redstone oracle
pub fn read_redstone_source(
    // Account info dari Redstone feed yang berisi data harga
    redstone_feed: &AccountInfo,
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<Price> {
    // Macro untuk mengizinkan penggunaan fungsi deprecated try_from_slice_unchecked
    #[allow(deprecated)]
    // @dev using try_from_slice_unchecked as we changed the discriminator which was PriceData to RedstoneFeed
    // Melakukan deserialisasi data dari account menjadi struct RedstoneFeed dengan skip 8 bytes padding
    let redstone_feed =
        try_from_slice_unchecked::<RedstoneFeed>(&redstone_feed.data.borrow()[8..])?;

    // Mengekstrak harga dari field value dalam RedstoneFeed
    let price = get_price(&redstone_feed.value)?;

    // Menentukan publish time dengan mengambil minimum dari timestamp dan write_timestamp
    let publish_time: u64 = if redstone_feed.write_timestamp.is_some() {
        // return minimum of timestamp and write_timestamp
        // Mengambil nilai minimum antara timestamp dan write_timestamp
        redstone_feed
            .timestamp
            .min(redstone_feed.write_timestamp.unwrap())
            // Mengkonversi dari u64 ke u64 (operasi cast)
            .cast()?
    } else {
        // Mengembalikan error jika write_timestamp tidak ada
        return err!(ErrorCodes::TimestampExpected);
    };

    // Memverifikasi bahwa publish time tidak terlalu lama/kadaluarsa dengan membagi dengan MILLISECONDS_PER_SECOND
    verify_publish_time(publish_time / MILLISECONDS_PER_SECOND, is_liquidate)?;

    // Mengembalikan Price struct dengan harga dan desimal yang sudah dibaca
    Ok(Price {
        // Meneruskan harga yang sudah diekstrak
        price,
        // Mengkonversi decimals dari u8 ke u8 dan membungkusnya dalam Some
        exponent: Some(redstone_feed.decimals.cast()?),
    })
}
