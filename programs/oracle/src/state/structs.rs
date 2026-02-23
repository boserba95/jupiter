use anchor_lang::prelude::*;

use crate::constants::{MAX_DIVISOR, MAX_MULTIPLIER};
use crate::errors::ErrorCodes;
use crate::helper::get_multiplier_and_divisor;

// Macro untuk derive trait serialisasi, deserialisasi, clone, copy, dan partial equality
#[derive(Default, Clone, AnchorSerialize, AnchorDeserialize, InitSpace, Copy, PartialEq)]
// Enum untuk menentukan tipe sumber harga yang tersedia
pub enum SourceType {
    // Tipe sumber default adalah Pyth oracle
    #[default]
    Pyth,

    // Tipe sumber adalah Solana stake pool
    StakePool,

    // Tipe sumber adalah mSOL pool (Marinade)
    MsolPool,

    // Tipe sumber adalah Redstone oracle
    Redstone,

    // Tipe sumber adalah Chainlink oracle
    Chainlink,

    // Tipe sumber adalah single pool
    SinglePool,

    // Tipe sumber adalah Jupiter Lend protocol
    JupLend,
}

// Macro untuk derive trait serialisasi, deserialisasi, clone, copy, dan init space
#[derive(Default, Clone, AnchorSerialize, AnchorDeserialize, InitSpace, Copy)]
// Struct untuk menyimpan informasi tentang sumber harga
pub struct Sources {
    // Alamat pubkey dari sumber harga (account yang berisi data harga)
    pub source: Pubkey,
    // Flag untuk menginversi harga (true = 1/price, false = price)
    pub invert: bool,
    // Multiplier untuk perhitungan harga (tidak digunakan dalam implementasi saat ini)
    pub multiplier: u128, // unused in current implementation
    // Divisor untuk perhitungan harga (tidak digunakan dalam implementasi saat ini)
    pub divisor: u128,    // unused in current implementation
    // Tipe sumber harga (Pyth, StakePool, MsolPool, Redstone, Chainlink, SinglePool, JupLend)
    pub source_type: SourceType,
}

// Implementasi method untuk struct Sources
impl Sources {
    // Fungsi untuk memvalidasi bahwa sumber harga valid
    pub fn is_valid(&self) -> bool {
        // Memeriksa apakah source pubkey bukan default pubkey
        self.source != Pubkey::default()
            // Memeriksa apakah divisor tidak 0
            && self.divisor != 0
            // Memeriksa apakah multiplier tidak 0
            && self.multiplier != 0
            // Memeriksa apakah divisor tidak melebihi MAX_DIVISOR (10^10)
            && self.divisor <= MAX_DIVISOR
            // Memeriksa apakah multiplier tidak melebihi MAX_MULTIPLIER (10^10)
            && self.multiplier <= MAX_MULTIPLIER
    }

    // Fungsi untuk memeriksa apakah tipe sumber adalah single pool
    pub fn is_single_pool_source(&self) -> bool {
        // Mengembalikan true jika source_type adalah SinglePool
        self.source_type == SourceType::SinglePool
    }

    // Fungsi untuk memeriksa apakah tipe sumber adalah Jupiter Lend
    pub fn is_jup_lend_source(&self) -> bool {
        // Mengembalikan true jika source_type adalah JupLend
        self.source_type == SourceType::JupLend
    }

    // Fungsi untuk memverifikasi bahwa account sesuai dengan source pubkey
    pub fn verify_source(&self, account: &AccountInfo) -> Result<()> {
        // Memeriksa apakah account pubkey sesuai dengan source pubkey
        if account.key() != self.source {
            // Mengembalikan error jika account tidak sesuai
            return err!(ErrorCodes::InvalidSource);
        }

        // Mengembalikan Ok jika verifikasi berhasil
        Ok(())
    }
}

// Struct untuk menyimpan harga dan exponent dari sumber harga
pub struct Price {
    // Harga dalam format u128 (nilai numerik dari harga)
    pub price: u128,
    // Exponent yang menunjukkan jumlah desimal harga (optional)
    pub exponent: Option<u8>,
}

// Implementasi method untuk struct Price
impl Price {
    // Fungsi untuk mendapatkan harga dengan multiplier dan divisor berdasarkan exponent
    pub fn get(&self) -> Result<(u128, u128, u128)> {
        // Memeriksa apakah exponent adalah None
        if self.exponent.is_none() {
            // Mengembalikan (price, 1, 1) jika exponent tidak ada (tidak ada konversi)
            Ok((self.price, 1, 1))
        } else {
            // Menghitung multiplier dan divisor berdasarkan exponent
            let (multiplier, divisor) = get_multiplier_and_divisor(self.exponent.unwrap() as u32);
            // Mengembalikan (price, multiplier, divisor) untuk konversi harga
            Ok((self.price, multiplier, divisor))
        }
    }
}
