use anchor_lang::prelude::*;

use crate::constants::MAX_AUTH_COUNT;

// Macro untuk mendeklarasikan struct sebagai Anchor account yang dapat diserialisasi
#[account]
// Macro untuk menghitung ukuran space yang diperlukan untuk struct ini
#[derive(InitSpace)]
// Struct untuk menyimpan data admin vault
pub struct VaultAdmin {
    // Alamat pubkey dari authority yang mengelola vault admin
    pub authority: Pubkey,
    // Alamat pubkey dari liquidity program yang digunakan vault
    pub liquidity_program: Pubkey,
    // ID vault berikutnya yang akan dibuat (dimulai dari 1)
    pub next_vault_id: u16, // Next vault ID

    // Vector yang berisi daftar alamat pubkey yang memiliki akses admin (maksimal MAX_AUTH_COUNT)
    #[max_len(MAX_AUTH_COUNT)]
    pub auths: Vec<Pubkey>,

    // Bump seed untuk derivasi PDA vault admin account
    pub bump: u8,
}

// @dev This account is used to store the metadata for the vault
// Struct untuk menyimpan metadata vault
// Currently, it is used to store the lookup table for the vault
// Macro untuk mendeklarasikan struct sebagai Anchor account yang dapat diserialisasi
#[account]
// Macro untuk menghitung ukuran space yang diperlukan untuk struct ini
#[derive(InitSpace)]
// More fields can be added here in the future
pub struct VaultMetadata {
    // ID vault yang terkait dengan metadata ini
    pub vault_id: u16,
    // Alamat pubkey dari lookup table yang digunakan untuk optimasi transaksi vault
    pub lookup_table: Pubkey, // Address of lookup table for this vault
    // Jumlah desimal dari supply token mint
    pub supply_mint_decimals: u8,
    // Jumlah desimal dari borrow token mint
    pub borrow_mint_decimals: u8,
}
