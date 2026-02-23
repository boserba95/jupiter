use anchor_lang::prelude::*;

use library::structs::AddressBool;

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika user position dibuat atau diupdate
pub struct LogUserPosition {
    // Alamat pubkey dari user yang memiliki position
    pub user: Pubkey,
    // ID dari NFT yang merepresentasikan position
    pub nft_id: u32,
    // ID dari vault tempat position berada
    pub vault_id: u16,
    // Alamat pubkey dari mint token position NFT
    pub position_mint: Pubkey,
    // Tick saat ini dari position
    pub tick: i32,
    // Jumlah collateral yang disimpan user
    pub col: u64,
    // Jumlah debt yang dimiliki user
    pub borrow: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika operasi supply/borrow dilakukan
pub struct LogOperate {
    // Alamat pubkey dari signer yang melakukan operasi
    pub signer: Pubkey,
    // ID dari NFT yang merepresentasikan position
    pub nft_id: u32,
    // Jumlah collateral yang baru setelah operasi
    pub new_col: i128,
    // Jumlah debt yang baru setelah operasi
    pub new_debt: i128,
    // Alamat pubkey penerima token (untuk withdraw atau repay)
    pub to: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika position ditutup
pub struct LogClosePosition {
    // Alamat pubkey dari signer yang menutup position
    pub signer: Pubkey,
    // ID dari position yang ditutup
    pub position_id: u32,
    // ID dari vault tempat position berada
    pub vault_id: u16,
    // Alamat pubkey dari mint token position NFT
    pub position_mint: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event informasi range tick yang di-liquidate
pub struct LogLiquidateInfo {
    // ID dari vault yang di-liquidate
    pub vault_id: u16,
    // Tick awal dari range yang di-liquidate
    pub start_tick: i32,
    // Tick akhir dari range yang di-liquidate
    pub end_tick: i32,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika liquidation dilakukan
pub struct LogLiquidate {
    // Alamat pubkey dari signer yang melakukan liquidation
    pub signer: Pubkey,
    // Jumlah collateral yang di-liquidate
    pub col_amount: u64,
    // Jumlah debt yang di-liquidate
    pub debt_amount: u64,
    // Alamat pubkey penerima token dari liquidation
    pub to: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika bad debt di-absorb oleh protocol
pub struct LogAbsorb {
    // Jumlah collateral yang di-absorb
    pub col_amount: u64,
    // Jumlah debt yang di-absorb
    pub debt_amount: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
// Menambahkan event untuk mencatat operasi rebalance
#[event]
// Struct untuk menyimpan data event ketika rebalance dilakukan
pub struct LogRebalance {
    // Jumlah supply yang di-rebalance (positif atau negatif)
    pub supply_amt: i128,
    // Jumlah borrow yang di-rebalance (positif atau negatif)
    pub borrow_amt: i128,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
// Definisi event untuk mencatat update daftar auth
#[event]
// Struct untuk menyimpan data event ketika daftar auth diupdate
pub struct LogUpdateAuths {
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap auth yang diupdate
    pub auth_status: Vec<AddressBool>,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika supply rate magnifier diupdate
pub struct LogUpdateSupplyRateMagnifier {
    // Nilai baru dari supply rate magnifier
    pub supply_rate_magnifier: i16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika borrow rate magnifier diupdate
pub struct LogUpdateBorrowRateMagnifier {
    // Nilai baru dari borrow rate magnifier
    pub borrow_rate_magnifier: i16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika collateral factor diupdate
pub struct LogUpdateCollateralFactor {
    // Nilai baru dari collateral factor
    pub collateral_factor: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika liquidation threshold diupdate
pub struct LogUpdateLiquidationThreshold {
    // Nilai baru dari liquidation threshold
    pub liquidation_threshold: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika liquidation max limit diupdate
pub struct LogUpdateLiquidationMaxLimit {
    // Nilai baru dari liquidation max limit
    pub liquidation_max_limit: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika withdraw gap diupdate
pub struct LogUpdateWithdrawGap {
    // Nilai baru dari withdraw gap
    pub withdraw_gap: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika liquidation penalty diupdate
pub struct LogUpdateLiquidationPenalty {
    // Nilai baru dari liquidation penalty
    pub liquidation_penalty: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika borrow fee diupdate
pub struct LogUpdateBorrowFee {
    // Nilai baru dari borrow fee
    pub borrow_fee: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika harga exchange diupdate
pub struct LogUpdateExchangePrices {
    // Harga exchange supply dari vault yang baru
    pub vault_supply_exchange_price: u64,
    // Harga exchange borrow dari vault yang baru
    pub vault_borrow_exchange_price: u64,
    // Harga exchange supply dari liquidity yang baru
    pub liquidity_supply_exchange_price: u64,
    // Harga exchange borrow dari liquidity yang baru
    pub liquidity_borrow_exchange_price: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika core settings diupdate sekaligus
pub struct LogUpdateCoreSettings {
    // Nilai baru dari supply rate magnifier
    pub supply_rate_magnifier: i16,
    // Nilai baru dari borrow rate magnifier
    pub borrow_rate_magnifier: i16,
    // Nilai baru dari collateral factor
    pub collateral_factor: u16,
    // Nilai baru dari liquidation threshold
    pub liquidation_threshold: u16,
    // Nilai baru dari liquidation max limit
    pub liquidation_max_limit: u16,
    // Nilai baru dari withdraw gap
    pub withdraw_gap: u16,
    // Nilai baru dari liquidation penalty
    pub liquidation_penalty: u16,
    // Nilai baru dari borrow fee
    pub borrow_fee: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika oracle diupdate
pub struct LogUpdateOracle {
    // Alamat pubkey dari oracle yang baru
    pub new_oracle: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika rebalancer diupdate
pub struct LogUpdateRebalancer {
    // Alamat pubkey dari rebalancer yang baru
    pub new_rebalancer: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika vault config diinisialisasi
pub struct LogInitVaultConfig {
    // Alamat pubkey dari vault config yang baru diinisialisasi
    pub vault_config: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika vault state diinisialisasi
pub struct LogInitVaultState {
    // Alamat pubkey dari vault state yang baru diinisialisasi
    pub vault_state: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika branch diinisialisasi
pub struct LogInitBranch {
    // Alamat pubkey dari branch yang baru diinisialisasi
    pub branch: Pubkey,
    // ID dari branch yang baru diinisialisasi
    pub branch_id: u32,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika tick has debt array diinisialisasi
pub struct LogInitTickHasDebtArray {
    // Alamat pubkey dari tick has debt array yang baru diinisialisasi
    pub tick_has_debt_array: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika tick diinisialisasi
pub struct LogInitTick {
    // Alamat pubkey dari tick yang baru diinisialisasi
    pub tick: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika tick ID liquidation diinisialisasi
pub struct LogInitTickIdLiquidation {
    // Alamat pubkey dari tick ID liquidation yang baru diinisialisasi
    pub tick_id_liquidation: Pubkey,
    // Nilai tick yang terkait dengan tick ID liquidation
    pub tick: i32,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika authority diupdate
pub struct LogUpdateAuthority {
    // Alamat pubkey dari authority yang baru
    pub new_authority: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika lookup table diupdate
pub struct LogUpdateLookupTable {
    // Alamat pubkey dari lookup table yang baru
    pub lookup_table: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika ada perbedaan rounding dalam liquidation
pub struct LogLiquidationRoundingDiff {
    // ID dari vault yang mengalami perbedaan rounding
    pub vault_id: u16,
    // Jumlah debt aktual yang di-liquidate
    pub actual_debt_amt: u64,
    // Jumlah debt yang diharapkan untuk di-liquidate
    pub debt_amount: u64,
    // Perbedaan antara actual_debt_amt dan debt_amount
    pub diff: u64,
}
