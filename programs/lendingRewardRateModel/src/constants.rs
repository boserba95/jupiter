use anchor_lang::prelude::*;

/// @dev precision decimals for rewards rate
// Konstanta presisi untuk rewards rate (1 triliun = 10^12)
const RATE_PRECISION: u128 = 1_000_000_000_000;

// Konstanta jumlah detik dalam satu tahun (365 hari * 24 jam * 60 menit * 60 detik)
pub const SECONDS_PER_YEAR: u128 = 365 * 24 * 60 * 60;

/// @dev maximum rewards rate is 50%. no config higher than this should be possible.
// Konstanta tingkat reward maksimal yang diizinkan adalah 50% (50 * RATE_PRECISION)
pub const MAX_RATE: u128 = 50 * RATE_PRECISION; // 1e12 = 1%, this is 50%.

// Konstanta presisi untuk return percent (RATE_PRECISION * 100 = 1e14)
pub const RETURN_PERCENT_PRECISION: u128 = RATE_PRECISION * 100;

/// @dev max allowed auth count
// Konstanta jumlah maksimal authority yang diizinkan dalam sistem
pub const MAX_AUTH_COUNT: usize = 10;

/// temporary hardcoded solution to give dev team MS non-problematic rights to speed up setting up new protocols. to be improved later
// Konstanta pubkey untuk authority awal protocol yang digunakan oleh dev team (solusi sementara)
pub const PROTOCOL_INIT_AUTH: Pubkey = pubkey!("3H8C6yYTXUcN9RRRDmcLDt3e4aZLYRRX4x2HbEjTqQAA");

// Konstanta pubkey untuk governance multisig yang mengelola protocol
pub const GOVERNANCE_MS: Pubkey = pubkey!("HqPrpa4ESBDnRHRWaiYtjv4xe93wvCS9NNZtDwR89cVa");