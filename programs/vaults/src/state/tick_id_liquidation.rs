use anchor_lang::prelude::*;

use crate::errors::ErrorCodes;
use library::math::safe_math::*;

// Struct untuk menyimpan data liquidation per tick ID
/// Tick ID liquidation data
// Macro untuk mendeklarasikan sebagai Anchor account dengan zero_copy
#[account(zero_copy)]
// Macro untuk layout memory yang packed
#[repr(C, packed)]
// Macro untuk menghitung ukuran space
#[derive(InitSpace)]
// Struct TickIdLiquidation untuk menyimpan status liquidation per tick ID
pub struct TickIdLiquidation {
    // ID vault tempat tick ID liquidation berada
    pub vault_id: u16, // Vault ID

    // Tick yang terkait dengan tick ID liquidation ini
    pub tick: i32,     // Tick
    // Map ID untuk tick (dihitung dari tick_id)
    pub tick_map: u32, // Tick map

    // Kami menyimpan 3 set data liquidation per ID
    // Set pertama untuk tick_id dengan (tick_id + 2) % 3 == 0
    // Flag untuk menandai apakah posisi 100% dilunasi
    pub is_fully_liquidated_1: u8,    // Is 100% liquidated?
    // ID branch tempat tick dilunasi
    pub liquidation_branch_id_1: u32, // Branch ID where this tick got liquidated
    // Koefisien debt factor untuk perhitungan posisi terbaru
    pub debt_factor_1: u64,           // Debt factor coefficient

    // Set kedua untuk tick_id dengan (tick_id + 2) % 3 == 1
    // Flag untuk menandai apakah posisi 100% dilunasi
    pub is_fully_liquidated_2: u8,    // Is 100% liquidated?
    // ID branch tempat tick dilunasi
    pub liquidation_branch_id_2: u32, // Branch ID where this tick got liquidated
    // Koefisien debt factor untuk perhitungan posisi terbaru
    pub debt_factor_2: u64,           // Debt factor coefficient

    // Set ketiga untuk tick_id dengan (tick_id + 2) % 3 == 2
    // Flag untuk menandai apakah posisi 100% dilunasi
    pub is_fully_liquidated_3: u8,    // Is 100% liquidated?
    // ID branch tempat tick dilunasi
    pub liquidation_branch_id_3: u32, // Branch ID where this tick got liquidated
    // Koefisien debt factor untuk perhitungan posisi terbaru
    pub debt_factor_3: u64,           // Debt factor coefficient
}

// Implementasi method untuk struct TickIdLiquidation
impl TickIdLiquidation {
    // Fungsi untuk memvalidasi bahwa tick dan tick_id sesuai dengan data yang tersimpan
    pub fn validate(&self, tick: i32, tick_id: u32) -> Result<()> {
        // Memeriksa apakah tick yang diberikan sesuai dengan tick yang tersimpan
        // dan tick_map sesuai dengan tick_id yang diberikan
        if self.tick != tick || self.tick_map != tick_id.safe_add(2)?.safe_div(3)? {
            // Mengembalikan error jika validasi gagal
            return Err(error!(ErrorCodes::VaultTickIdLiquidationMismatch));
        }

        // Mengembalikan Ok jika validasi berhasil
        Ok(())
    }

    // Fungsi untuk mengatur status liquidation untuk tick_id tertentu
    pub fn set_tick_status(
        &mut self,
        // ID tick yang akan diupdate statusnya
        tick_id: u32,
        // Flag untuk menandai apakah posisi 100% dilunasi
        is_fully_liquidated: bool,
        // ID branch tempat tick dilunasi
        liquidation_branch_id: u32,
        // Koefisien debt factor untuk perhitungan posisi terbaru
        debt_factor: u64,
    ) {
        // Menghitung index set (0, 1, atau 2) berdasarkan tick_id
        // Formula: (tick_id + 2) % 3 memastikan distribusi merata
        let index: u32 = (tick_id + 2) % 3;

        // Melakukan pattern matching untuk memilih set yang tepat
        match index {
            // Jika index adalah 0, update set pertama
            0 => {
                // Mengatur flag is_fully_liquidated_1 dengan nilai boolean yang dikonversi ke u8
                self.is_fully_liquidated_1 = is_fully_liquidated as u8;
                // Mengatur ID branch untuk set pertama
                self.liquidation_branch_id_1 = liquidation_branch_id;
                // Mengatur debt factor untuk set pertama
                self.debt_factor_1 = debt_factor;
            }
            // Jika index adalah 1, update set kedua
            1 => {
                // Mengatur flag is_fully_liquidated_2 dengan nilai boolean yang dikonversi ke u8
                self.is_fully_liquidated_2 = is_fully_liquidated as u8;
                // Mengatur ID branch untuk set kedua
                self.liquidation_branch_id_2 = liquidation_branch_id;
                // Mengatur debt factor untuk set kedua
                self.debt_factor_2 = debt_factor;
            }
            // Untuk semua kasus lainnya (index 2), update set ketiga
            _ => {
                // Mengatur flag is_fully_liquidated_3 dengan nilai boolean yang dikonversi ke u8
                self.is_fully_liquidated_3 = is_fully_liquidated as u8;
                // Mengatur ID branch untuk set ketiga
                self.liquidation_branch_id_3 = liquidation_branch_id;
                // Mengatur debt factor untuk set ketiga
                self.debt_factor_3 = debt_factor;
            }
        }
    }

    // Fungsi untuk mengambil status liquidation untuk tick_id tertentu
    pub fn get_tick_status(&self, tick_id: u32) -> Result<(bool, u32, u64)> {
        // Mengambil data liquidation dari tick ID
        // Mencari set data liquidation yang tepat berdasarkan position_tick_id
        // Menghitung index set (0, 1, atau 2) berdasarkan tick_id
        // Formula: (tick_id + 2) % 3 memastikan distribusi merata
        let index: u32 = (tick_id + 2) % 3;

        // Mendeklarasikan variabel untuk menyimpan hasil
        // Flag untuk menandai apakah posisi 100% dilunasi
        let is_fully_liquidated: bool;
        // ID branch tempat tick dilunasi
        let branch_id: u32;
        // Koefisien debt factor untuk perhitungan posisi terbaru
        let connection_factor: u64;

        // Melakukan pattern matching untuk memilih set yang tepat
        match index {
            // Jika index adalah 0, ambil dari set pertama
            0 => {
                // Mengambil flag is_fully_liquidated_1 dan membandingkan dengan 1
                is_fully_liquidated = self.is_fully_liquidated_1 == 1;
                // Mengambil ID branch dari set pertama
                branch_id = self.liquidation_branch_id_1;
                // Mengambil debt factor dari set pertama
                connection_factor = self.debt_factor_1;
            }
            // Jika index adalah 1, ambil dari set kedua
            1 => {
                // Mengambil flag is_fully_liquidated_2 dan membandingkan dengan 1
                is_fully_liquidated = self.is_fully_liquidated_2 == 1;
                // Mengambil ID branch dari set kedua
                branch_id = self.liquidation_branch_id_2;
                // Mengambil debt factor dari set kedua
                connection_factor = self.debt_factor_2;
            }
            // Untuk semua kasus lainnya (index 2), ambil dari set ketiga
            _ => {
                // Mengambil flag is_fully_liquidated_3 dan membandingkan dengan 1
                is_fully_liquidated = self.is_fully_liquidated_3 == 1;
                // Mengambil ID branch dari set ketiga
                branch_id = self.liquidation_branch_id_3;
                // Mengambil debt factor dari set ketiga
                connection_factor = self.debt_factor_3;
            }
        }

        // Mengembalikan tuple berisi (is_fully_liquidated, branch_id, connection_factor)
        Ok((is_fully_liquidated, branch_id, connection_factor))
    }
}
