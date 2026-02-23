use anchor_lang::prelude::*;

use crate::constant::MAX_AUTH_COUNT;

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Factory account untuk mengelola semua lending protocol
pub struct LendingAdmin {
    // Alamat pubkey governance yang memiliki authority atas protocol
    pub authority: Pubkey,         // Governance account
    // Alamat pubkey program liquidity yang digunakan untuk operasi lending
    pub liquidity_program: Pubkey, // Address of liquidity program
    // Alamat pubkey rebalancer yang dapat memanggil rebalance() dan mengatur sumber funding rewards
    pub rebalancer: Pubkey, // Address of rebalancer to call `rebalance()` and source for funding rewards (ReserveContract).

    // ID lending berikutnya yang akan digunakan untuk lending baru
    pub next_lending_id: u16,

    // Vector yang berisi daftar alamat pubkey yang memiliki hak akses sebagai authority
    #[max_len(MAX_AUTH_COUNT)]
    // Alamat-alamat yang dapat memanggil rebalance() dan mengatur sumber funding rewards
    pub auths: Vec<Pubkey>, // Addresses that can call `rebalance()` and set source for funding rewards (ReserveContract).

    // Bump seed untuk PDA derivation dari lending_admin account
    pub bump: u8,
}

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Struct untuk menyimpan data lending untuk setiap token
pub struct Lending {
    // Alamat pubkey dari mint token yang di-lending
    pub mint: Pubkey, // address of the token
    // Alamat pubkey dari mint fToken yang merepresentasikan shares dari lending
    pub f_token_mint: Pubkey,

    // ID unik untuk lending ini (digunakan untuk identifikasi)
    pub lending_id: u16,

    /// @dev jumlah desimal untuk fToken, sama dengan ASSET
    // Jumlah desimal dari token yang di-lending (sama dengan desimal fToken)
    pub decimals: u8,

    /// @dev Untuk membaca PDA dari rewards rate model untuk instruksi get_rate
    // Alamat pubkey dari rewards rate model yang digunakan untuk perhitungan rewards
    pub rewards_rate_model: Pubkey,

    /// @dev harga exchange untuk underlying asset di liquidity protocol (tanpa rewards)
    // Harga exchange dari liquidity program (1 unit underlying = berapa unit di liquidity)
    pub liquidity_exchange_price: u64,

    /// @dev harga exchange antara fToken dan underlying asset (dengan rewards)
    // Harga exchange antara fToken dan underlying token (1 fToken = berapa underlying token)
    pub token_exchange_price: u64,

    /// @dev timestamp ketika harga exchange terakhir diperbarui
    // Timestamp Unix ketika exchange prices terakhir diperbarui
    pub last_update_timestamp: u64,

    // Liquidity PDA accounts yang digunakan untuk operasi di liquidity program
    // Alamat pubkey dari token reserve di liquidity program untuk token yang di-lending
    pub token_reserves_liquidity: Pubkey,

    // Alamat pubkey dari supply position di liquidity program untuk melacak deposit lending
    pub supply_position_on_liquidity: Pubkey,

    // Bump seed untuk PDA derivation dari lending account
    pub bump: u8,
}
