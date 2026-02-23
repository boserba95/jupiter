use anchor_lang::prelude::*;

// Macro untuk serialize dan deserialize struct, serta clone
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
// Struct untuk menyimpan pasangan alamat pubkey dan nilai u8
pub struct AddressU8 {
    // Alamat pubkey yang akan disimpan
    pub addr: Pubkey,
    // Nilai u8 yang dikaitkan dengan alamat
    pub value: u8,
}

/// @notice struct to set borrow rate data for version 1
// Macro untuk serialize dan deserialize struct, serta clone
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
// Struct untuk menyimpan parameter rate data versi 1 (single kink)
pub struct RateDataV1Params {
    ///
    /// @param kink in borrow rate. in 1e2: 100% = 10_000; 1% = 100
    // Utilization pada kink dalam format 1e2 (100% = 10_000; 1% = 100)
    pub kink: u128,
    ///
    /// @param rateAtUtilizationZero desired borrow rate when utilization is zero. in 1e2: 100% = 10_000; 1% = 100
    /// i.e. constant minimum borrow rate
    /// e.g. at utilization = 0.01% rate could still be at least 4% (rateAtUtilizationZero would be 400 then)
    // Suku bunga pada utilization 0% dalam format 1e2 (suku bunga minimum konstan)
    pub rate_at_utilization_zero: u128,
    ///
    /// @param rateAtUtilizationKink borrow rate when utilization is at kink. in 1e2: 100% = 10_000; 1% = 100
    /// e.g. when rate should be 7% at kink then rateAtUtilizationKink would be 700
    // Suku bunga pada utilization kink dalam format 1e2
    pub rate_at_utilization_kink: u128,
    ///
    /// @param rateAtUtilizationMax borrow rate when utilization is maximum at 100%. in 1e2: 100% = 10_000; 1% = 100
    /// e.g. when rate should be 125% at 100% then rateAtUtilizationMax would be 12_500
    // Suku bunga pada utilization 100% dalam format 1e2
    pub rate_at_utilization_max: u128,
}

/// @notice struct to set borrow rate data for version 2
// Macro untuk serialize dan deserialize struct, serta clone
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
// Struct untuk menyimpan parameter rate data versi 2 (dual kink)
pub struct RateDataV2Params {
    ///
    /// @param kink1 first kink in borrow rate. in 1e2: 100% = 10_000; 1% = 100
    /// utilization below kink 1 usually means slow increase in rate, once utilization is above kink 1 borrow rate increases faster
    // Utilization pada kink1 pertama dalam format 1e2 (peningkatan rate lambat sebelum kink1)
    pub kink1: u128,
    ///
    /// @param kink2 second kink in borrow rate. in 1e2: 100% = 10_000; 1% = 100
    /// utilization below kink 2 usually means slow / medium increase in rate, once utilization is above kink 2 borrow rate increases fast
    // Utilization pada kink2 kedua dalam format 1e2 (peningkatan rate cepat setelah kink2)
    pub kink2: u128,
    ///
    /// @param rateAtUtilizationZero desired borrow rate when utilization is zero. in 1e2: 100% = 10_000; 1% = 100
    /// i.e. constant minimum borrow rate
    /// e.g. at utilization = 0.01% rate could still be at least 4% (rateAtUtilizationZero would be 400 then)
    // Suku bunga pada utilization 0% dalam format 1e2 (suku bunga minimum konstan)
    pub rate_at_utilization_zero: u128,
    ///
    /// @param rateAtUtilizationKink1 desired borrow rate when utilization is at first kink. in 1e2: 100% = 10_000; 1% = 100
    /// e.g. when rate should be 7% at first kink then rateAtUtilizationKink would be 700
    // Suku bunga pada utilization kink1 dalam format 1e2
    pub rate_at_utilization_kink1: u128,
    ///
    /// @param rateAtUtilizationKink2 desired borrow rate when utilization is at second kink. in 1e2: 100% = 10_000; 1% = 100
    /// e.g. when rate should be 7% at second kink then rateAtUtilizationKink would be 1_200
    // Suku bunga pada utilization kink2 dalam format 1e2
    pub rate_at_utilization_kink2: u128,
    ///
    /// @param rateAtUtilizationMax desired borrow rate when utilization is maximum at 100%. in 1e2: 100% = 10_000; 1% = 100
    /// e.g. when rate should be 125% at 100% then rateAtUtilizationMax would be 12_500
    // Suku bunga pada utilization 100% dalam format 1e2
    pub rate_at_utilization_max: u128,
}

/// @notice struct to set token config
// Macro untuk serialize dan deserialize struct, serta clone
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
// Struct untuk menyimpan konfigurasi token (fee dan max utilization)
pub struct TokenConfig {
    ///
    /// @param token address
    // Alamat pubkey dari mint token yang dikonfigurasi
    pub token: Pubkey,
    ///
    /// @param fee charges on borrower's interest. in 1e2: 100% = 10_000; 1% = 100
    // Biaya yang dikenakan pada bunga peminjam dalam format 1e2
    pub fee: u128,
    ///
    /// @param maxUtilization maximum allowed utilization. in 1e2: 100% = 10_000; 1% = 100
    ///                       set to 100% to disable and have default limit of 100% (avoiding SLOAD).
    // Utilization maksimal yang diizinkan dalam format 1e2
    pub max_utilization: u128,
}

/// @notice struct to set user supply & withdrawal config
// Macro untuk serialize dan deserialize struct, serta clone
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
// Struct untuk menyimpan konfigurasi supply dan withdrawal user
pub struct UserSupplyConfig {
    ///
    /// @param mode: 0 = without interest. 1 = with interest
    // Mode supply: 0 = tanpa bunga, 1 = dengan bunga
    pub mode: u8,
    ///
    /// @param expandPercent withdrawal limit expand percent. in 1e2: 100% = 10_000; 1% = 100
    /// Also used to calculate rate at which withdrawal limit should decrease (instant).
    // Persentase ekspansi withdrawal limit dalam format 1e2 (juga untuk penurunan limit)
    pub expand_percent: u128,
    ///
    /// @param expandDuration withdrawal limit expand duration in seconds.
    /// used to calculate rate together with expandPercent
    // Durasi ekspansi withdrawal limit dalam detik
    pub expand_duration: u128,
    ///
    /// @param baseWithdrawalLimit base limit, below this, user can withdraw the entire amount.
    /// amount in raw (to be multiplied with exchange price) or normal depends on configured mode in user config for the token:
    /// with interest -> raw, without interest -> normal
    // Limit withdrawal dasar (di bawah ini user dapat withdraw seluruh amount)
    pub base_withdrawal_limit: u128,
}

/// @notice struct to set user borrow & payback config
// Macro untuk serialize dan deserialize struct, serta clone
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
// Struct untuk menyimpan konfigurasi borrow dan payback user
pub struct UserBorrowConfig {
    ///
    /// @param mode: 0 = without interest. 1 = with interest
    // Mode borrow: 0 = tanpa bunga, 1 = dengan bunga
    pub mode: u8,
    ///
    /// @param expandPercent debt limit expand percent. in 1e2: 100% = 10_000; 1% = 100
    /// Also used to calculate rate at which debt limit should decrease (instant).
    // Persentase ekspansi debt limit dalam format 1e2 (juga untuk penurunan limit)
    pub expand_percent: u128,
    ///
    /// @param expandDuration debt limit expand duration in seconds.
    /// used to calculate rate together with expandPercent
    // Durasi ekspansi debt limit dalam detik
    pub expand_duration: u128,
    ///
    /// @param baseDebtCeiling base borrow limit. until here, borrow limit remains as baseDebtCeiling
    /// (user can borrow until this point at once without stepped expansion). Above this, automated limit comes in place.
    /// amount in raw (to be multiplied with exchange price) or normal depends on configured mode in user config for the token:
    /// with interest -> raw, without interest -> normal
    // Limit borrow dasar (sampai di sini limit tetap, di atas ini limit otomatis)
    pub base_debt_ceiling: u128,
    ///
    /// @param maxDebtCeiling max borrow ceiling, maximum amount the user can borrow.
    /// amount in raw (to be multiplied with exchange price) or normal depends on configured mode in user config for the token:
    /// with interest -> raw, without interest -> normal
    // Limit borrow maksimal (jumlah maksimal yang dapat di-borrow user)
    pub max_debt_ceiling: u128,
}

// Macro untuk serialize, deserialize, clone, partial equality, dan debug
#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Debug)]
// Enum untuk menentukan tipe transfer token ke user
pub enum TransferType {
    // Lewati transfer (tidak ada transfer)
    SKIP,   // skip transfer
    // Transfer langsung ke user (tanpa claim)
    DIRECT, // transfer directly to the user (no claim)
    // Transfer ke claim account (user dapat claim kemudian)
    CLAIM,  // transfer to claim account and then can be claimed by user later
}
