use anchor_lang::prelude::*;

use crate::constants::{FLASHLOAN_FEE_MAX, FOUR_DECIMALS};
use crate::errors::ErrorCodes;
use library::math::{casting::*, safe_math::*};
use liquidity::ID as LIQUIDITY_PROGRAM_ID;

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Struct untuk menyimpan data admin flashloan protocol
pub struct FlashloanAdmin {
    // Alamat pubkey governance yang memiliki authority atas protocol
    pub authority: Pubkey,         // Governance account
    // Alamat pubkey program liquidity yang digunakan untuk operasi flashloan
    pub liquidity_program: Pubkey, // Address of liquidity program
    // Status protocol (true = aktif, false = pause)
    pub status: bool,              // is protocol active or not
    // Biaya flashloan dalam basis points (1e4 = 100%)
    pub flashloan_fee: u16,        // IN BASIS_POINTS , 1e4 = 100%

    // Timestamp Unix ketika flashloan terakhir diaktifkan
    pub flashloan_timestamp: u64,     // timestamp of flashloan
    // Flag untuk menandakan apakah ada flashloan yang sedang aktif
    pub is_flashloan_active: bool,    // is flashloan active or not
    // Jumlah token yang sedang dipinjam melalui flashloan
    pub active_flashloan_amount: u64, // active flashloan amount

    // Bump seed untuk PDA derivation dari flashloan_admin account
    pub bump: u8,
}

// Implementasi method untuk struct FlashloanAdmin
impl FlashloanAdmin {
    // Fungsi untuk menginisialisasi flashloan_admin dengan parameter konfigurasi
    pub fn init(
        // Referensi mutable ke self untuk memodifikasi field
        &mut self,
        // Alamat pubkey authority yang akan mengelola protocol
        authority: Pubkey,
        // Biaya flashloan dalam basis points
        flashloan_fee: u16,
        // Alamat pubkey program liquidity yang akan digunakan
        liquidity_program: Pubkey,
        // Bump seed untuk PDA derivation
        bump: u8,
    ) -> Result<()> {
        // Memeriksa apakah flashloan_fee tidak melebihi batas maksimal
        if flashloan_fee > FLASHLOAN_FEE_MAX {
            // Mengembalikan error jika biaya terlalu tinggi
            return Err(ErrorCodes::FlashloanFeeTooHigh.into());
        }

        // Membuat pubkey default untuk perbandingan
        let default_pubkey: Pubkey = Pubkey::default();

        // Memeriksa apakah liquidity_program atau authority adalah pubkey default (tidak valid)
        if liquidity_program == default_pubkey || authority == default_pubkey {
            // Mengembalikan error jika parameter tidak valid
            return Err(ErrorCodes::FlashloanInvalidParams.into());
        }

        // Memeriksa apakah liquidity_program sesuai dengan LIQUIDITY_PROGRAM_ID yang diizinkan
        if liquidity_program != LIQUIDITY_PROGRAM_ID {
            // Mengembalikan error jika program liquidity tidak sesuai
            return Err(error!(ErrorCodes::FlashloanInvalidParams));
        }

        // Mengatur status protocol menjadi aktif (true)
        self.status = true;
        // Mengatur authority dengan nilai yang diberikan
        self.authority = authority;
        // Mengatur flashloan_fee dengan nilai yang diberikan
        self.flashloan_fee = flashloan_fee;
        // Mengatur liquidity_program dengan nilai yang diberikan
        self.liquidity_program = liquidity_program;
        // Mengatur bump seed dengan nilai yang diberikan
        self.bump = bump;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk menjeda (pause) protocol flashloan
    pub fn pause_protocol(&mut self) -> Result<()> {
        // Memeriksa apakah protocol sudah dalam status pause (status = false)
        if !self.status {
            // Mengembalikan error jika protocol sudah pause
            return Err(ErrorCodes::FlashloanInvalidParams.into());
        }

        // Mengubah status protocol menjadi false (pause)
        self.status = false;
        // Mengembalikan Ok jika pause berhasil
        Ok(())
    }

    // Fungsi untuk mengaktifkan kembali protocol flashloan
    pub fn activate_protocol(&mut self) -> Result<()> {
        // Memeriksa apakah protocol sudah dalam status aktif (status = true)
        if self.status {
            // Mengembalikan error jika protocol sudah aktif
            return Err(ErrorCodes::FlashloanInvalidParams.into());
        }

        // Mengubah status protocol menjadi true (aktif)
        self.status = true;
        // Mengembalikan Ok jika aktivasi berhasil
        Ok(())
    }

    // Fungsi untuk memeriksa apakah protocol dalam status pause
    pub fn is_paused(&self) -> bool {
        // Mengembalikan true jika status adalah false (pause), false jika status adalah true (aktif)
        !self.status
    }

    // Fungsi untuk mengatur biaya flashloan
    pub fn set_flashloan_fee(&mut self, flashloan_fee: u16) -> Result<()> {
        // Memeriksa apakah flashloan_fee tidak melebihi batas maksimal
        if flashloan_fee > FLASHLOAN_FEE_MAX {
            // Mengembalikan error jika biaya terlalu tinggi
            return Err(ErrorCodes::FlashloanFeeTooHigh.into());
        }

        // Mengatur flashloan_fee dengan nilai yang diberikan
        self.flashloan_fee = flashloan_fee;
        // Mengembalikan Ok jika pengaturan biaya berhasil
        Ok(())
    }

    // Fungsi untuk mengatur flashloan sebagai aktif dengan amount tertentu
    pub fn set_flashloan_as_active(&mut self, amount: u64) -> Result<()> {
        // Memeriksa apakah sudah ada flashloan yang aktif
        if self.is_flashloan_active {
            // Mengembalikan error jika flashloan sudah aktif
            return Err(ErrorCodes::FlashloanAlreadyActive.into());
        }

        // Mengambil timestamp Unix saat ini dari Clock sysvar
        self.flashloan_timestamp = Clock::get()?.unix_timestamp as u64;
        // Mengatur flag is_flashloan_active menjadi true
        self.is_flashloan_active = true;
        // Mengatur active_flashloan_amount dengan amount yang diberikan
        self.active_flashloan_amount = amount;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mengatur flashloan sebagai tidak aktif
    pub fn set_flashloan_as_inactive(&mut self) -> Result<()> {
        // Memeriksa apakah flashloan sedang tidak aktif
        if !self.is_flashloan_active {
            // Mengembalikan error jika flashloan sudah tidak aktif
            return Err(ErrorCodes::FlashloanAlreadyInactive.into());
        }

        // Mengatur flag is_flashloan_active menjadi false
        self.is_flashloan_active = false;
        // Mengatur active_flashloan_amount menjadi 0
        self.active_flashloan_amount = 0;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi private untuk menghitung biaya flashloan dari amount yang diberikan
    fn calculate_flashloan_fee(&self, amount: u64) -> Result<u64> {
        // Mengkonversi flashloan_fee dari u16 ke u128 untuk perhitungan
        let flashloan_fee: u128 = self.flashloan_fee.cast()?;
        // Menghitung biaya flashloan dengan formula: (amount * flashloan_fee) / FOUR_DECIMALS
        let flashloan_fee_amount: u128 = amount
            // Mengkonversi amount dari u64 ke u128
            .cast::<u128>()?
            // Mengalikan dengan flashloan_fee dengan pengecekan overflow
            .safe_mul(flashloan_fee)?
            // Membagi dengan FOUR_DECIMALS dan membulatkan ke atas (ceil)
            .safe_div_ceil(FOUR_DECIMALS)?; // round up for flashloan fee

        // Mengkonversi hasil dari u128 ke u64 dan mengembalikan dalam Ok
        Ok(flashloan_fee_amount.cast()?)
    }

    // Fungsi publik untuk mendapatkan jumlah total yang harus dibayar termasuk biaya
    pub fn get_expected_payback_amount(&self, amount: u64) -> Result<u64> {
        // Menghitung biaya flashloan dari amount yang diberikan
        let flashloan_fee_amount = self.calculate_flashloan_fee(amount)?;
        // Menambahkan amount dengan biaya untuk mendapatkan total pembayaran
        let expected_payback_amount = amount.safe_add(flashloan_fee_amount)?;

        // Mengembalikan total pembayaran yang diharapkan dalam Ok
        Ok(expected_payback_amount)
    }
}
