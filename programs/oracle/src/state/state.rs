use anchor_lang::prelude::*;

use crate::constants::{MAX_AUTH_COUNT, MAX_SOURCES};
use crate::state::structs::Sources;

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Struct untuk menyimpan konfigurasi oracle dengan daftar sumber harga
pub struct Oracle {
    // Nonce untuk derivasi PDA oracle account (identifikasi unik per oracle)
    pub nonce: u16,
    // Vector yang berisi daftar sumber harga dengan batas maksimal MAX_SOURCES (4 sumber)
    #[max_len(MAX_SOURCES)]
    // Daftar sumber harga yang digunakan untuk menghitung exchange rate
    pub sources: Vec<Sources>,
    // Bump seed untuk PDA derivation dari oracle account
    pub bump: u8,
}

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Struct untuk menyimpan data admin oracle dengan authority dan daftar auths
pub struct OracleAdmin {
    // Alamat pubkey dari authority utama yang mengelola oracle admin
    pub authority: Pubkey,

    // Vector yang berisi daftar alamat pubkey yang memiliki hak akses sebagai auth dengan batas maksimal MAX_AUTH_COUNT (10 auth)
    #[max_len(MAX_AUTH_COUNT)]
    // Daftar alamat yang dapat mengkonfigurasi oracle
    pub auths: Vec<Pubkey>,
}
