use anchor_lang::prelude::*;

use crate::constants::*;
use library::math::{casting::*, safe_math::*};

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Struct untuk menyimpan data admin lending rewards
pub struct LendingRewardsAdmin {
    // Alamat pubkey governance yang memiliki authority atas protocol
    pub authority: Pubkey,

    // Alamat pubkey program lending yang digunakan untuk operasi lending rewards
    pub lending_program: Pubkey,

    // Vector yang berisi daftar alamat pubkey yang memiliki hak akses sebagai authority
    #[max_len(MAX_AUTH_COUNT)]
    // Alamat-alamat yang dapat mengkonfigurasi rewards rate model
    pub auths: Vec<Pubkey>, // Configurators
    // Bump seed untuk PDA derivation dari lending_rewards_admin account
    pub bump: u8,
}

// Macro untuk mendefinisikan struct sebagai Anchor account yang dapat disimpan on-chain
#[account]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace, Default)]
// Struct untuk menyimpan data lending rewards rate model untuk setiap token
pub struct LendingRewardsRateModel {
    /// @dev alamat pubkey dari mint token
    // Alamat pubkey dari mint token yang dikaitkan dengan rewards rate model
    pub mint: Pubkey,

    /// @dev tvl di bawah mana rewards rate adalah 0. Jika TVL saat ini di bawah nilai ini, memicu `update_rate()` pada fToken
    /// mungkin membawa total TVL di atas cut-off ini.
    // Jumlah TVL minimum di bawah mana rewards rate adalah 0
    pub start_tvl: u64,

    /// @dev untuk berapa lama rewards saat ini harus berjalan
    // Durasi periode rewards saat ini dalam detik
    pub duration: u64,

    /// @dev kapan rewards saat ini dimulai
    // Timestamp Unix ketika rewards saat ini dimulai
    pub start_time: u64,

    /// @dev reward tahunan saat ini berdasarkan parameter input (duration, rewardAmount)
    // Jumlah reward tahunan yang akan didistribusikan selama periode rewards saat ini
    pub yearly_reward: u64,

    /// @dev Durasi untuk fase rewards berikutnya
    // Durasi periode rewards berikutnya dalam detik
    pub next_duration: u64,

    /// @dev Jumlah rewards untuk fase berikutnya
    // Jumlah reward yang akan didistribusikan selama periode rewards berikutnya
    pub next_reward_amount: u64,

    // Bump seed untuk PDA derivation dari lending_rewards_rate_model account
    pub bump: u8,
}

// Implementasi method untuk struct LendingRewardsRateModel
impl LendingRewardsRateModel {
    /// Menghitung rewards rate saat ini (APR) dan memberikan informasi waktu
    /// @param total_assets jumlah aset dalam lending
    /// @return current_rate rewards rate saat ini dalam persentase per tahun dengan 1e12 RATE_PRECISION
    /// @return current_start_time waktu mulai rewards saat ini
    /// @return current_end_time waktu akhir rewards saat ini
    /// @return next_start_time waktu mulai rewards berikutnya (0 jika tidak ada)
    /// @return next_end_time waktu akhir rewards berikutnya (0 jika tidak ada)
    /// @return next_rate rewards rate berikutnya dalam persentase per tahun dengan 1e12 RATE_PRECISION (0 jika tidak ada)
    // Fungsi untuk menghitung rewards rate saat ini dan informasi waktu
    pub fn get_rate(&self, total_assets: u64) -> Result<(u64, u64, u64, u64, u64, u64)> {
        // Mengambil timestamp Unix saat ini dari Clock sysvar
        let current_time: u64 = Clock::get()?.unix_timestamp.cast()?;
        // Mengambil waktu mulai rewards dari struct
        let start_time = self.start_time;
        // Menghitung waktu akhir rewards dengan menambahkan duration ke start_time
        let end_time = start_time.safe_add(self.duration)?;

        // Memeriksa apakah rewards belum dimulai atau start_time adalah 0
        // If not started yet or start_time is 0
        if start_time == 0 || current_time < start_time {
            // Mengembalikan rewards rate 0 jika rewards belum dimulai
            return Ok((0, start_time, end_time, 0, 0, 0));
        }

        // Periode rewards saat ini
        // @dev tidak perlu memeriksa apakah current_time > end_time karena sudah diperiksa di caller
        // Menghitung rewards rate saat ini berdasarkan total aset
        let current_rate = if total_assets < self.start_tvl {
            // Jika total aset di bawah start_tvl, rewards rate adalah 0
            0
        } else {
            // Menghitung rewards rate dengan formula: (yearly_reward * RETURN_PERCENT_PRECISION) / total_assets
            let rate = self
                // Mengkonversi yearly_reward dari u64 ke u128 untuk menghindari overflow
                .yearly_reward
                .cast::<u128>()?
                // Mengalikan dengan RETURN_PERCENT_PRECISION untuk mendapatkan persentase
                .safe_mul(RETURN_PERCENT_PRECISION)?
                // Membagi dengan total_assets untuk mendapatkan rewards rate
                .safe_div(total_assets.cast()?)?;

            // Memeriksa apakah rewards rate melebihi batas maksimal
            if rate > MAX_RATE {
                // Jika melebihi, gunakan MAX_RATE dan konversi ke u64
                MAX_RATE.cast()?
            } else {
                // Jika tidak, gunakan rate yang dihitung dan konversi ke u64
                rate.cast()?
            }
        };

        // Periode rewards berikutnya
        // Mengambil jumlah reward berikutnya dari struct
        let next_reward_amount = self.next_reward_amount;
        // Menghitung informasi rewards berikutnya berdasarkan apakah ada reward berikutnya
        let (next_start_time, next_end_time, next_rate) = if next_reward_amount > 0 {
            // Jika ada reward berikutnya, hitung informasi rewards berikutnya
            // Mengambil durasi rewards berikutnya dari struct
            let next_duration = self.next_duration;
            // Rewards berikutnya dimulai ketika rewards saat ini berakhir
            let next_start = end_time; // Next rewards start when current ones end
            // Menghitung waktu akhir rewards berikutnya dengan menambahkan next_duration ke next_start
            let next_end = next_start.safe_add(next_duration)?;

            // Menghitung rewards rate berikutnya
            // Menghitung rewards rate berikutnya berdasarkan total aset
            let next_rate = if total_assets < self.start_tvl {
                // Jika total aset di bawah start_tvl, rewards rate berikutnya adalah 0
                0
            } else {
                // Menghitung yearly reward berikutnya dengan formula: (next_reward_amount * SECONDS_PER_YEAR) / next_duration
                let next_yearly_reward = next_reward_amount
                    // Mengkonversi next_reward_amount dari u64 ke u128 untuk menghindari overflow
                    .cast::<u128>()?
                    // Mengalikan dengan SECONDS_PER_YEAR untuk mendapatkan reward tahunan
                    .safe_mul(SECONDS_PER_YEAR)?
                    // Membagi dengan next_duration untuk mendapatkan yearly reward
                    .safe_div(next_duration.cast()?)?;

                // Menghitung rewards rate berikutnya dengan formula: (next_yearly_reward * RETURN_PERCENT_PRECISION) / total_assets
                let rate = next_yearly_reward
                    // Mengalikan dengan RETURN_PERCENT_PRECISION untuk mendapatkan persentase
                    .safe_mul(RETURN_PERCENT_PRECISION)? // 1e14
                    // Membagi dengan total_assets untuk mendapatkan rewards rate
                    .safe_div(total_assets.cast()?)?;

                // Memeriksa apakah rewards rate berikutnya melebihi batas maksimal
                if rate > MAX_RATE {
                    // Jika melebihi, gunakan MAX_RATE dan konversi ke u64
                    MAX_RATE.cast()?
                } else {
                    // Jika tidak, gunakan rate yang dihitung dan konversi ke u64
                    rate.cast()?
                }
            };

            // Mengembalikan tuple dengan informasi rewards berikutnya
            (next_start, next_end, next_rate)
        } else {
            // Jika tidak ada reward berikutnya, kembalikan 0 untuk semua nilai
            (0, 0, 0)
        };

        // Mengembalikan tuple dengan semua informasi rewards saat ini dan berikutnya
        Ok((
            // Rewards rate saat ini
            current_rate,
            // Waktu mulai rewards saat ini
            start_time,
            // Waktu akhir rewards saat ini
            end_time,
            // Waktu mulai rewards berikutnya
            next_start_time,
            // Waktu akhir rewards berikutnya
            next_end_time,
            // Rewards rate berikutnya
            next_rate,
        ))
    }
}
