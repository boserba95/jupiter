use anchor_lang::prelude::borsh::BorshSchema;
use anchor_lang::prelude::*;
use solana_program::stake::state::Lockup;

/***********************************|
|          Spl Stake Pool           |
|__________________________________*/

// Mendeklarasikan modul stake_pool yang berisi struct dan enum untuk stake pool Solana
pub mod stake_pool {
    // Mengimpor semua item dari parent scope
    use super::*;

    // Macro untuk mengatur memory layout struct (C-compatible)
    #[repr(C)]
    // Macro untuk derive trait serialisasi, deserialisasi, dan schema
    #[derive(Clone, Copy, Debug, PartialEq, AnchorSerialize, AnchorDeserialize, BorshSchema)]
    // Enum untuk menyimpan nilai yang akan diterapkan di epoch berikutnya (None, One, atau Two)
    pub(crate) enum FutureEpoch<T> {
        // Tidak ada nilai yang dijadwalkan untuk epoch berikutnya
        None,
        // Satu nilai yang dijadwalkan untuk epoch berikutnya
        One(T),
        // Dua nilai yang dijadwalkan untuk epoch berikutnya (untuk transisi bertahap)
        Two(T),
    }

    // Implementasi trait Default untuk enum FutureEpoch
    impl<T> Default for FutureEpoch<T> {
        // Fungsi untuk membuat nilai default dari FutureEpoch
        fn default() -> Self {
            // Mengembalikan FutureEpoch::None sebagai nilai default
            Self::None
        }
    }

    // Macro untuk derive trait dan set default value
    #[derive(Clone, Debug, Default, PartialEq, AnchorDeserialize, AnchorSerialize, BorshSchema)]
    // Enum untuk menentukan tipe account dalam stake pool
    pub(crate) enum AccountType {
        // Nilai default untuk account yang belum diinisialisasi
        #[default]
        Uninitialized,
        // Account adalah stake pool
        StakePool,
        // Account adalah validator list
        ValidatorList,
    }

    // Macro untuk mengatur memory layout struct (C-compatible)
    #[repr(C)]
    // Macro untuk derive trait serialisasi, deserialisasi, dan schema
    #[derive(Clone, Copy, Debug, Default, AnchorSerialize, AnchorDeserialize, BorshSchema)]
    // Struct untuk menyimpan informasi fee dengan numerator dan denominator
    pub(crate) struct Fee {
        // Denominator dari fee (pembagi)
        pub denominator: u64,
        // Numerator dari fee (pembilang)
        pub numerator: u64,
    }

    // Implementasi trait PartialEq untuk struct Fee dengan perbandingan cross-multiplication
    impl PartialEq for Fee {
        // Fungsi untuk membandingkan dua Fee dengan cross-multiplication
        fn eq(&self, other: &Self) -> bool {
            // Menghitung self.numerator * other.denominator
            let self_scaled = u128::from(self.numerator) * u128::from(other.denominator);
            // Menghitung other.numerator * self.denominator
            let other_scaled = u128::from(other.numerator) * u128::from(self.denominator);
            // Membandingkan kedua hasil cross-multiplication
            self_scaled == other_scaled
        }
    }

    // Implementasi trait Eq untuk struct Fee (reflexive, symmetric, transitive)
    impl Eq for Fee {}

    // Implementasi trait PartialOrd untuk struct Fee
    impl PartialOrd for Fee {
        // Fungsi untuk membandingkan dua Fee secara partial
        fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
            // Mengembalikan hasil dari cmp method yang dibungkus dalam Some
            Some(self.cmp(other))
        }
    }

    // Implementasi trait Ord untuk struct Fee dengan perbandingan cross-multiplication
    impl Ord for Fee {
        // Fungsi untuk membandingkan dua Fee secara total
        fn cmp(&self, other: &Self) -> std::cmp::Ordering {
            // Menghitung self.numerator * other.denominator
            let self_scaled = u128::from(self.numerator) * u128::from(other.denominator);
            // Menghitung other.numerator * self.denominator
            let other_scaled = u128::from(other.numerator) * u128::from(self.denominator);
            // Membandingkan kedua hasil cross-multiplication dan mengembalikan ordering
            self_scaled.cmp(&other_scaled)
        }
    }

    // Macro untuk mengatur memory layout struct (C-compatible)
    #[repr(C)]
    // Macro untuk derive trait serialisasi, deserialisasi, dan schema
    #[derive(Clone, Debug, Default, PartialEq, AnchorDeserialize, BorshSchema)]
    // Struct untuk menyimpan data stake pool dari Solana stake program
    pub(crate) struct StakePool {
        // Tipe account (Uninitialized, StakePool, atau ValidatorList)
        pub account_type: AccountType,
        // Alamat pubkey dari manager yang mengelola stake pool
        pub manager: Pubkey,
        // Alamat pubkey dari staker yang dapat melakukan operasi staking
        pub staker: Pubkey,
        // Alamat pubkey dari authority yang dapat melakukan deposit stake
        pub stake_deposit_authority: Pubkey,
        // Bump seed untuk derivasi PDA stake withdraw authority
        pub stake_withdraw_bump_seed: u8,
        // Alamat pubkey dari validator list account
        pub validator_list: Pubkey,
        // Alamat pubkey dari reserve stake account
        pub reserve_stake: Pubkey,
        // Alamat pubkey dari pool mint token
        pub pool_mint: Pubkey,
        // Alamat pubkey dari manager fee account
        pub manager_fee_account: Pubkey,
        // Alamat pubkey dari token program (SPL Token)
        pub token_program_id: Pubkey,
        // Total lamports yang dikontrol oleh stake pool
        pub total_lamports: u64,
        // Total supply dari pool token yang sudah diterbitkan
        pub pool_token_supply: u64,
        // Nomor epoch terakhir kali stake pool di-update
        pub last_update_epoch: u64,
        // Informasi lockup untuk stake account
        pub lockup: Lockup,
        // Fee yang dikenakan per epoch
        pub epoch_fee: Fee,
        // Fee yang akan diterapkan di epoch berikutnya
        pub next_epoch_fee: FutureEpoch<Fee>,
        // Alamat pubkey dari validator yang dipilih untuk deposit stake
        pub preferred_deposit_validator_vote_address: Option<Pubkey>,
        // Alamat pubkey dari validator yang dipilih untuk withdraw stake
        pub preferred_withdraw_validator_vote_address: Option<Pubkey>,
        // Fee untuk deposit stake
        pub stake_deposit_fee: Fee,
        // Fee untuk withdraw stake
        pub stake_withdrawal_fee: Fee,
        // Fee untuk withdraw stake yang akan diterapkan di epoch berikutnya
        pub next_stake_withdrawal_fee: FutureEpoch<Fee>,
        // Persentase referral fee untuk stake deposit
        pub stake_referral_fee: u8,
        // Alamat pubkey dari authority yang dapat melakukan deposit SOL
        pub sol_deposit_authority: Option<Pubkey>,
        // Fee untuk deposit SOL
        pub sol_deposit_fee: Fee,
        // Persentase referral fee untuk SOL deposit
        pub sol_referral_fee: u8,
        // Alamat pubkey dari authority yang dapat melakukan withdraw SOL
        pub sol_withdraw_authority: Option<Pubkey>,
        // Fee untuk withdraw SOL
        pub sol_withdrawal_fee: Fee,
        // Fee untuk withdraw SOL yang akan diterapkan di epoch berikutnya
        pub next_sol_withdrawal_fee: FutureEpoch<Fee>,
        // Total supply dari pool token di epoch terakhir
        pub last_epoch_pool_token_supply: u64,
        // Total lamports di epoch terakhir
        pub last_epoch_total_lamports: u64,
    }
}

// Komentar untuk memisahkan section Msol Stake Pool
/***********************************|
|          Msol Stake Pool          |
|__________________________________*/

// Mendeklarasikan modul msol_pool yang berisi struct untuk mSOL stake pool
pub mod msol_pool {
    // Mengimpor BorshSchema dari anchor_lang prelude
    use anchor_lang::prelude::borsh::BorshSchema;

    // Mengimpor semua item dari parent scope
    use super::*;
    
    // Macro untuk derive trait serialisasi, deserialisasi, dan comparison
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        AnchorSerialize,
        AnchorDeserialize,
        PartialEq,
        Eq,
        PartialOrd,
        Ord,
    )]
    // Struct untuk menyimpan fee dalam basis points
    pub struct Fee {
        // Fee dalam basis points (1 basis point = 0.01%)
        pub basis_points: u32,
    }

    // Macro untuk derive trait serialisasi dan deserialisasi
    #[derive(Default, Clone, AnchorSerialize, AnchorDeserialize, Debug)]
    // Struct untuk menyimpan informasi liquidity pool dari mSOL
    pub struct LiqPool {
        // Alamat pubkey dari LP mint token
        pub lp_mint: Pubkey,
        // Bump seed untuk derivasi PDA LP mint authority
        pub lp_mint_authority_bump_seed: u8,
        // Bump seed untuk derivasi PDA SOL leg account
        pub sol_leg_bump_seed: u8,
        // Bump seed untuk derivasi PDA mSOL leg authority
        pub msol_leg_authority_bump_seed: u8,
        // Alamat pubkey dari mSOL leg account
        pub msol_leg: Pubkey,
        // Target liquidity untuk LP pool
        pub lp_liquidity_target: u64,
        // Fee maksimal untuk LP operations
        pub lp_max_fee: Fee,
        // Fee minimal untuk LP operations
        pub lp_min_fee: Fee,
        // Persentase fee yang masuk ke treasury
        pub treasury_cut: Fee,
        // Total supply dari LP token
        pub lp_supply: u64,
        // Jumlah lamports yang dipinjam dari SOL leg
        pub lent_from_sol_leg: u64,
        // Batas maksimal liquidity SOL yang dapat disimpan
        pub liquidity_sol_cap: u64,
    }

    // Macro untuk derive trait serialisasi, deserialisasi, dan schema
    #[derive(Default, Clone, AnchorSerialize, AnchorDeserialize, BorshSchema, Debug)]
    // Struct untuk menyimpan informasi list account (untuk stake atau validator list)
    pub struct List {
        // Alamat pubkey dari account yang menyimpan list data
        pub account: Pubkey,
        // Ukuran setiap item dalam list (dalam bytes)
        pub item_size: u32,
        // Jumlah item dalam list
        pub count: u32,
        // Alamat pubkey dari account baru untuk migrasi list
        pub new_account: Pubkey,
        // Jumlah item yang sudah dikopi ke account baru
        pub copied_count: u32,
    }

    // Macro untuk derive trait serialisasi dan deserialisasi
    #[derive(Default, Clone, AnchorSerialize, AnchorDeserialize, Debug)]
    // Struct untuk menyimpan informasi stake system dari mSOL pool
    pub struct StakeSystem {
        // List account yang menyimpan data stake
        pub stake_list: List,
        // Jumlah lamports yang sedang dalam proses unstake (cooling down)
        pub delayed_unstake_cooling_down: u64,
        // Bump seed untuk derivasi PDA stake deposit authority
        pub stake_deposit_bump_seed: u8,
        // Bump seed untuk derivasi PDA stake withdraw authority
        pub stake_withdraw_bump_seed: u8,
        // Jumlah slot untuk stake delta calculation
        pub slots_for_stake_delta: u64,
        // Nomor epoch terakhir kali stake delta diupdate
        pub last_stake_delta_epoch: u64,
        // Minimum stake amount yang dapat di-stake
        pub min_stake: u64,
        // Jumlah extra runs untuk stake delta calculation
        pub extra_stake_delta_runs: u32,
    }

    // Macro untuk derive trait serialisasi dan deserialisasi
    #[derive(Default, Clone, AnchorSerialize, AnchorDeserialize, Debug)]
    // Struct untuk menyimpan informasi validator system dari mSOL pool
    pub struct ValidatorSystem {
        // List account yang menyimpan data validator
        pub validator_list: List,
        // Alamat pubkey dari manager authority
        pub manager_authority: Pubkey,
        // Total score dari semua validator
        pub total_validator_score: u32,
        // Total active balance yang di-stake ke validator
        pub total_active_balance: u64,
        // Flag untuk mengaktifkan auto add validator
        pub auto_add_validator_enabled: u8,
    }

    // Macro untuk derive trait serialisasi dan deserialisasi
    #[derive(Default, Clone, Debug, AnchorDeserialize, AnchorSerialize)]
    // Struct untuk menyimpan state dari mSOL stake pool
    pub struct State {
        // Alamat pubkey dari mSOL mint token
        pub msol_mint: Pubkey,
        // Alamat pubkey dari admin authority
        pub admin_authority: Pubkey,
        // Alamat pubkey dari operational SOL account
        pub operational_sol_account: Pubkey,
        // Alamat pubkey dari treasury mSOL account
        pub treasury_msol_account: Pubkey,
        // Bump seed untuk derivasi PDA reserve account
        pub reserve_bump_seed: u8,
        // Bump seed untuk derivasi PDA mSOL mint authority
        pub msol_mint_authority_bump_seed: u8,
        // Jumlah lamports yang diperlukan untuk rent exempt token account
        pub rent_exempt_for_token_acc: u64,
        // Fee yang dikenakan pada reward
        pub reward_fee: Fee,
        // Informasi stake system
        pub stake_system: StakeSystem,
        // Informasi validator system
        pub validator_system: ValidatorSystem,
        // Informasi liquidity pool
        pub liq_pool: LiqPool,
        // Jumlah lamports yang tersedia di reserve
        pub available_reserve_balance: u64,
        // Total supply dari mSOL token
        pub msol_supply: u64,
        // Harga mSOL dalam lamports
        pub msol_price: u64,
        // Jumlah circulating ticket yang belum di-claim
        pub circulating_ticket_count: u64,
        // Total balance dari circulating ticket
        pub circulating_ticket_balance: u64,
        // Jumlah lamports yang dipinjam dari reserve
        pub lent_from_reserve: u64,
        // Minimum deposit amount
        pub min_deposit: u64,
        // Minimum withdraw amount
        pub min_withdraw: u64,
        // Batas maksimal staking SOL yang dapat diterima
        pub staking_sol_cap: u64,
        // Jumlah lamports yang sedang dalam proses emergency unstake
        pub emergency_cooling_down: u64,
    }
}

// Komentar untuk memisahkan section Redstone Feed
/***********************************|
|          Redstone Feed            |
|__________________________________*/

// Konstanta untuk ukuran reserved bytes dalam Redstone feed (64 bytes)
pub const RESERVED_BYTE_SIZE: usize = 64;
// Konstanta untuk ukuran U256 dalam bytes (256 bits / 8 = 32 bytes)
pub const U256_BYTE_SIZE: usize = 256 / 8;
// Konstanta untuk index awal dari 8 byte terakhir dalam U256 (32 - 8 = 24)
pub const U64_START_INDEX: usize = U256_BYTE_SIZE - 8;

// Macro untuk mendefinisikan struct sebagai Anchor account
#[account]
// Struct untuk menyimpan data feed dari Redstone oracle
pub struct RedstoneFeed {
    // Feed ID dalam format 256-bit (32 bytes)
    pub feed_id: [u8; U256_BYTE_SIZE],
    // Nilai harga dalam format 256-bit (32 bytes)
    pub value: [u8; U256_BYTE_SIZE],
    // Timestamp (dalam milidetik) ketika harga dihitung
    pub timestamp: u64,
    // Timestamp (dalam milidetik) ketika harga di-push ke account (optional)
    // ... dan `write_timestamp` (in milliseconds) is when the price was pushed to the account
    pub write_timestamp: Option<u64>,
    // Nomor slot ketika harga di-write ke account
    pub write_slot_number: u64,
    // Jumlah desimal dari harga
    pub decimals: u8,
    // Reserved bytes untuk future use (64 bytes)
    pub reserved: [u8; RESERVED_BYTE_SIZE],
}
