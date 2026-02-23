use anchor_lang::prelude::*;

use crate::constants::{MAX_AUTH_COUNT, MAX_USER_CLASSES};

use library::math::safe_math::*;

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Struct untuk menyimpan data liquidity pool utama
pub struct Liquidity {
    // Alamat pubkey authority utama yang mengelola liquidity pool (dapat berupa Governance atau multisig)
    pub authority: Pubkey, // Main liquidity authority, can be Governance account or multisig
    // Alamat pubkey yang mengumpulkan biaya/revenue dari pool
    pub revenue_collector: Pubkey, // Address that collects fees
    // Status pool (true = terkunci/pause, false = aktif/unlocked)
    pub status: bool,      // true = locked, false = unlocked
    // Bump seed untuk PDA derivation dari liquidity account
    pub bump: u8,
}

// Implementasi method untuk struct Liquidity
impl Liquidity {
    // Fungsi untuk memeriksa apakah liquidity pool dalam status terkunci
    pub fn is_locked(&self) -> bool {
        // Mengembalikan status pool (true jika terkunci, false jika aktif)
        self.status
    }

    // Fungsi untuk menginisialisasi liquidity pool dengan authority, revenue_collector, dan bump
    pub fn init(&mut self, authority: Pubkey, revenue_collector: Pubkey, bump: u8) -> Result<()> {
        // Mengatur authority dengan nilai yang diberikan
        self.authority = authority;
        // Mengatur revenue_collector dengan nilai yang diberikan
        self.revenue_collector = revenue_collector;
        // Mengatur status menjadi false (aktif/unlocked)
        self.status = false;
        // Mengatur bump seed dengan nilai yang diberikan
        self.bump = bump;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }
}

// Macro untuk serialize dan deserialize struct, serta clone dan InitSpace
#[derive(AnchorSerialize, AnchorDeserialize, Clone, InitSpace)]
// Struct untuk menyimpan pasangan alamat user dan class-nya
pub struct UserClass {
    // Alamat pubkey dari user
    pub addr: Pubkey,
    // Class dari user (0 = new protocol, 1 = established protocol)
    pub class: u8,
}

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Struct untuk menyimpan daftar authorization, guardians, dan user classes
pub struct AuthorizationList {
    // Vector yang berisi daftar alamat pubkey yang memiliki hak akses sebagai authority
    #[max_len(MAX_AUTH_COUNT)]
    // Daftar alamat yang dapat mengkonfigurasi protocol
    pub auth_users: Vec<Pubkey>, // Authorization list
    // Vector yang berisi daftar alamat pubkey yang memiliki hak akses sebagai guardian
    #[max_len(MAX_AUTH_COUNT)]
    // Daftar alamat yang dapat mem-pause/unpause user
    pub guardians: Vec<Pubkey>, // Guardian list
    // Vector yang berisi daftar user dan class-nya
    #[max_len(MAX_USER_CLASSES)]
    // Daftar user dengan class mereka (0 atau 1)
    pub user_classes: Vec<UserClass>, // User class list
}

// Implementasi method untuk struct AuthorizationList
impl AuthorizationList {
    // Fungsi untuk menginisialisasi authorization list dengan authority awal
    pub fn init(&mut self, authority: Pubkey) -> Result<()> {
        // Menambahkan authority ke dalam daftar auth_users
        self.auth_users.push(authority);
        // Menambahkan authority ke dalam daftar guardians
        self.guardians.push(authority);

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }
}

// Macro untuk mendefinisikan struct sebagai Anchor account dengan zero-copy deserialization
#[account(zero_copy)]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Macro untuk mengatur memory layout struct (C-compatible dan packed)
#[repr(C, packed)]
// Struct untuk menyimpan data claim token dari user
pub struct UserClaim {
    // Alamat pubkey dari user yang memiliki claim
    pub user: Pubkey,
    // Jumlah token yang dapat di-claim oleh user
    pub amount: u64,
    // Alamat pubkey dari mint token yang dapat di-claim
    pub mint: Pubkey,
}

// Implementasi method untuk struct UserClaim
impl UserClaim {
    // Fungsi untuk menginisialisasi user claim dengan user dan mint
    pub fn init(&mut self, user: Pubkey, mint: Pubkey) -> Result<()> {
        // Mengatur user dengan nilai yang diberikan
        self.user = user;
        // Mengatur mint dengan nilai yang diberikan
        self.mint = mint;
        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk mengambil jumlah token yang dapat di-claim
    pub fn balance(&self) -> u64 {
        // Mengembalikan jumlah amount yang tersimpan
        self.amount
    }

    // Fungsi untuk mereset balance menjadi 0 setelah di-claim
    pub fn reset_balance(&mut self) -> Result<()> {
        // Mengatur amount menjadi 0
        self.amount = 0;
        // Mengembalikan Ok jika reset berhasil
        Ok(())
    }

    // Fungsi untuk menambahkan jumlah token yang dapat di-claim
    pub fn approve(&mut self, amount: u64) -> Result<()> {
        // Menambahkan amount ke dalam self.amount dengan safe addition
        self.amount = self.amount.safe_add(amount)?;
        // Mengembalikan Ok jika approve berhasil
        Ok(())
    }
}
