use anchor_lang::prelude::*;

// Mengimpor prelude dari anchor_lang untuk macro dan trait yang diperlukan
use anchor_lang::prelude::*;

/// @dev min flashloan amount
// Konstanta jumlah minimum flashloan yang diizinkan (1000 unit)
pub const MIN_FLASHLOAN_AMOUNT: u64 = 1_000; // 1e3

// 0.5% max fee allowed
// Konstanta biaya maksimal flashloan dalam basis points (50 = 0.5%)
pub const FLASHLOAN_FEE_MAX: u16 = 50; // 1e4 = 100%, 1e2 = 1%

// Konstanta tinggi stack untuk flashloan (hanya 1 level nested flashloan diizinkan)
pub const FLASHLOAN_STACK_HEIGHT: usize = 1;

// Konstanta untuk 4 desimal (10000 = 10^4)
pub const FOUR_DECIMALS: u128 = 10000;

// &anchor_lang::solana_program::hash::hash(b"global:flashloan_payback").to_bytes()[..8];
// Konstanta discriminator untuk instruksi flashloan payback (8 byte pertama dari hash)
pub const FLASHLOAN_PAYBACK_DISCRIMINATOR: &[u8] = &[213, 47, 153, 137, 84, 243, 94, 232];

// Konstanta pubkey untuk governance multisig yang mengelola flashloan
pub const GOVERNANCE_MS: Pubkey = pubkey!("HqPrpa4ESBDnRHRWaiYtjv4xe93wvCS9NNZtDwR89cVa");
