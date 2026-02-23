use anchor_lang::prelude::*;

use chainlink_solana::v2::read_feed_v2;

use crate::errors::ErrorCodes;
use crate::helper::verify_publish_time_with_slot;
use crate::state::Price;
use library::math::casting::Cast;

// Fungsi untuk membaca harga dari sumber Chainlink
pub fn read_chainlink_source(
    // Account info dari Chainlink feed yang berisi data harga
    chainlink_feed: &AccountInfo,
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<Price> {
    // Membaca data feed dari Chainlink menggunakan read_feed_v2
    let feed = read_feed_v2(
        // Mengambil data dari account Chainlink feed
        chainlink_feed.try_borrow_data()?,
        // Mengambil owner dari account sebagai bytes untuk validasi
        chainlink_feed.owner.to_bytes(),
    )
    // Menangani error dengan map_err dan mengembalikan error code Chainlink
    .map_err(|_| error!(ErrorCodes::ChainlinkPriceReadError))?;

    // Mengambil data round terbaru dari feed Chainlink
    let data = feed
        // Mengambil latest round data dari feed
        .latest_round_data()
        // Mengembalikan error jika data tidak tersedia
        .ok_or(error!(ErrorCodes::ChainlinkPriceReadError))?;

    // Memverifikasi bahwa publish time (slot) tidak terlalu lama/kadaluarsa
    verify_publish_time_with_slot(data.slot, is_liquidate)?;

    // Mengembalikan Price struct dengan data yang sudah dibaca
    Ok(Price {
        // Mengkonversi answer dari Chainlink ke u128 sebagai harga
        price: data.answer.cast()?,
        // Mengambil jumlah desimal dari feed Chainlink sebagai exponent
        exponent: Some(feed.decimals()),
    })
}
