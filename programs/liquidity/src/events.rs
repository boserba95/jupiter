use anchor_lang::prelude::*;

use crate::state::*;
use library::structs::AddressBool;

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika user melakukan operasi supply atau borrow
pub struct LogOperate {
    // Alamat pubkey user yang melakukan operasi
    pub user: Pubkey,
    // Alamat pubkey token yang dioperasikan
    pub token: Pubkey,
    // Jumlah token yang di-supply (positif untuk supply, 0 untuk tidak ada)
    pub supply_amount: i128,
    // Jumlah token yang di-borrow (positif untuk borrow, negatif untuk payback)
    pub borrow_amount: i128,
    // Alamat pubkey akun tujuan untuk token yang di-withdraw
    pub withdraw_to: Pubkey,
    // Alamat pubkey akun tujuan untuk token yang di-borrow
    pub borrow_to: Pubkey,
    // Harga exchange supply pada saat operasi dilakukan
    pub supply_exchange_price: u64,
    // Harga exchange borrow pada saat operasi dilakukan
    pub borrow_exchange_price: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika status authority diperbarui
pub struct LogUpdateAuths {
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap authority
    pub auth_status: Vec<AddressBool>,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika status guardians diperbarui
pub struct LogUpdateGuardians {
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap guardians
    pub guardian_status: Vec<AddressBool>,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika revenue collector diperbarui
pub struct LogUpdateRevenueCollector {
    // Alamat pubkey dari revenue collector yang baru
    pub revenue_collector: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika revenue dikumpulkan
pub struct LogCollectRevenue {
    // Alamat pubkey token yang revenue-nya dikumpulkan
    pub token: Pubkey,
    // Jumlah revenue yang dikumpulkan
    pub revenue_amount: u128,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika status protocol diubah (pause/activate)
pub struct LogChangeStatus {
    // Status protocol yang baru (true = aktif, false = pause)
    pub new_status: bool,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika harga exchange token diperbarui
pub struct LogUpdateExchangePrices {
    // Alamat pubkey token yang harga exchange-nya diperbarui
    pub token: Pubkey,
    // Harga exchange supply yang baru (dalam format fixed-point)
    pub supply_exchange_price: u128,
    // Harga exchange borrow yang baru (dalam format fixed-point)
    pub borrow_exchange_price: u128,
    // Borrow rate yang baru (dalam basis points)
    pub borrow_rate: u16,
    // Utilization rate yang baru (dalam basis points)
    pub utilization: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rate data V1 diperbarui
pub struct LogUpdateRateDataV1 {
    // Alamat pubkey token yang rate data-nya diperbarui
    pub token: Pubkey,
    // Parameter rate data V1 yang baru
    pub rate_data: RateDataV1Params,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rate data V2 diperbarui
pub struct LogUpdateRateDataV2 {
    // Alamat pubkey token yang rate data-nya diperbarui
    pub token: Pubkey,
    // Parameter rate data V2 yang baru
    pub rate_data: RateDataV2Params,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika konfigurasi token diperbarui
pub struct LogUpdateTokenConfigs {
    // Konfigurasi token yang baru
    pub token_config: TokenConfig,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika user class diperbarui
pub struct LogUpdateUserClass {
    // Vector yang berisi pasangan alamat dan user class untuk setiap user
    pub user_class: Vec<AddressU8>,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika withdrawal limit user diperbarui
pub struct LogUpdateUserWithdrawalLimit {
    // Alamat pubkey user yang withdrawal limit-nya diperbarui
    pub user: Pubkey,
    // Alamat pubkey token yang withdrawal limit-nya diperbarui
    pub token: Pubkey,
    // Withdrawal limit yang baru
    pub new_limit: u128,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika konfigurasi supply user diperbarui
pub struct LogUpdateUserSupplyConfigs {
    // Alamat pubkey user yang konfigurasi supply-nya diperbarui
    pub user: Pubkey,
    // Alamat pubkey token yang konfigurasi supply-nya diperbarui
    pub token: Pubkey,
    // Konfigurasi supply user yang baru
    pub user_supply_config: UserSupplyConfig,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika konfigurasi borrow user diperbarui
pub struct LogUpdateUserBorrowConfigs {
    // Alamat pubkey user yang konfigurasi borrow-nya diperbarui
    pub user: Pubkey,
    // Alamat pubkey token yang konfigurasi borrow-nya diperbarui
    pub token: Pubkey,
    // Konfigurasi borrow user yang baru
    pub user_borrow_config: UserBorrowConfig,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika user di-pause
pub struct LogPauseUser {
    // Alamat pubkey user yang di-pause
    pub user: Pubkey,
    // Alamat pubkey mint token yang user-nya di-pause
    pub mint: Pubkey,
    // Status pause user (1 = paused, 0 = unpaused)
    pub status: u8,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika user di-unpause
pub struct LogUnpauseUser {
    // Alamat pubkey user yang di-unpause
    pub user: Pubkey,
    // Alamat pubkey mint token yang user-nya di-unpause
    pub mint: Pubkey,
    // Status unpause user (1 = paused, 0 = unpaused)
    pub status: u8,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika borrow rate cap diatur
pub struct LogBorrowRateCap {
    // Alamat pubkey token yang borrow rate cap-nya diatur
    pub token: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika user melakukan claim
pub struct LogClaim {
    // Alamat pubkey user yang melakukan claim
    pub user: Pubkey,
    // Alamat pubkey token yang di-claim
    pub token: Pubkey,
    // Alamat pubkey penerima token yang di-claim
    pub recipient: Pubkey,
    // Jumlah token yang di-claim
    pub amount: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika authority utama (pemilik) protocol diperbarui
pub struct LogUpdateAuthority {
    // Alamat pubkey dari authority yang baru
    pub new_authority: Pubkey,
}
