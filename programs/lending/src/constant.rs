use anchor_lang::prelude::*;

// Mengimpor prelude dari anchor_lang untuk macro dan trait yang diperlukan
use anchor_lang::prelude::*;

/// @dev precision used for exchange prices
// Konstanta presisi untuk harga exchange yang diambil dari liquidity module (1e12)
pub const EXCHANGE_PRICES_PRECISION: u128 = liquidity::constants::EXCHANGE_PRICES_PRECISION; // 1e12

// Konstanta presisi untuk return percent yang merupakan EXCHANGE_PRICES_PRECISION dikalikan 100
pub const RETURN_PERCENT_PRECISION: u128 = EXCHANGE_PRICES_PRECISION * 100;

/// @dev Ignoring leap years
// Konstanta jumlah detik dalam satu tahun (365 hari * 24 jam * 60 menit * 60 detik)
pub const SECONDS_PER_YEAR: u128 = 365 * 24 * 60 * 60;

/// @dev max allowed reward rate is 50%
// Konstanta tingkat reward maksimal yang diizinkan adalah 50% dari EXCHANGE_PRICES_PRECISION
pub const MAX_REWARDS_RATE: u64 = 50 * (EXCHANGE_PRICES_PRECISION as u64); // 50%;

/// @dev max allowed auth count
// Konstanta jumlah maksimal authority yang diizinkan dalam sistem
pub const MAX_AUTH_COUNT: usize = 10;

/// temporary hardcoded solution to give dev team MS non-problematic rights to speed up setting up new protocols. to be improved later
// Konstanta pubkey untuk authority awal protocol yang digunakan oleh dev team (solusi sementara)
pub const PROTOCOL_INIT_AUTH: Pubkey = pubkey!("3H8C6yYTXUcN9RRRDmcLDt3e4aZLYRRX4x2HbEjTqQAA");

// Konstanta pubkey untuk governance multisig yang mengelola protocol
pub const GOVERNANCE_MS: Pubkey = pubkey!("HqPrpa4ESBDnRHRWaiYtjv4xe93wvCS9NNZtDwR89cVa");