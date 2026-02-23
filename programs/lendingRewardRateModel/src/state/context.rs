use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

use crate::constants::*;
use crate::errors::ErrorCodes;
use crate::events::*;
use crate::invokes::lending::*;
use crate::state::seeds::*;
use crate::state::state::*;

use library::math::{casting::*, safe_math::*};

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context inisialisasi admin lending rewards
pub struct InitLendingRewardsAdmin<'info> {
    // Akun signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun PDA untuk menyimpan data admin lending rewards yang diinisialisasi
    #[account(
        init,
        payer = signer,
        space = 8 + LendingRewardsAdmin::INIT_SPACE,
        seeds = [LENDING_REWARDS_ADMIN_SEED],
        bump,
    )]
    pub lending_rewards_admin: Account<'info, LendingRewardsAdmin>,

    // Program system untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context update authority lending rewards
pub struct UpdateAuthority<'info> {
    // Akun signer yang harus merupakan authority saat ini dari lending_rewards_admin
    #[account(address = lending_rewards_admin.authority @ ErrorCodes::OnlyAuthority)]
    pub authority: Signer<'info>,

    // Akun PDA admin lending rewards yang akan diperbarui authority-nya
    #[account(mut)]
    pub lending_rewards_admin: Account<'info, LendingRewardsAdmin>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context update auths lending rewards
pub struct UpdateAuths<'info> {
    // Akun signer yang harus merupakan authority saat ini dari lending_rewards_admin
    #[account(address = lending_rewards_admin.authority @ ErrorCodes::OnlyAuthority)]
    pub authority: Signer<'info>,

    // Akun PDA admin lending rewards yang akan diperbarui auths-nya
    #[account(mut)]
    pub lending_rewards_admin: Account<'info, LendingRewardsAdmin>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context inisialisasi lending rewards rate model
pub struct InitLendingRewardsRateModel<'info> {
    // Akun signer yang harus merupakan salah satu auth atau PROTOCOL_INIT_AUTH
    #[account(mut, constraint = lending_rewards_admin.auths.contains(&authority.key()) || authority.key() == PROTOCOL_INIT_AUTH @ ErrorCodes::OnlyAuths)]
    pub authority: Signer<'info>,

    // Akun PDA admin lending rewards
    #[account()]
    pub lending_rewards_admin: Account<'info, LendingRewardsAdmin>,

    // Akun mint token yang akan dikaitkan dengan rewards rate model
    /// CHECK: safe
    pub mint: InterfaceAccount<'info, Mint>,

    // Akun PDA untuk menyimpan data lending rewards rate model yang diinisialisasi
    #[account(
        init,
        payer = authority,
        space = 8 + LendingRewardsRateModel::INIT_SPACE,
        seeds = [LENDING_REWARDS_RATE_MODEL_SEED, mint.key().as_ref()],
        bump,
    )]
    pub lending_rewards_rate_model: Account<'info, LendingRewardsRateModel>,

    // Program system untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context operasi lending rewards (start, stop, queue, cancel)
pub struct LendingRewards<'info> {
    // Akun signer yang harus merupakan salah satu auth dari lending_rewards_admin
    #[account(constraint = lending_rewards_admin.auths.contains(&authority.key()) @ ErrorCodes::OnlyAuths)]
    pub authority: Signer<'info>,

    // Akun PDA admin lending rewards
    #[account()]
    pub lending_rewards_admin: Account<'info, LendingRewardsAdmin>,

    // Akun lending yang akan diperbarui harga exchange-nya (mutable)
    #[account(mut)]
    /// CHECK: This will be checked during lending program invoke
    pub lending_account: UncheckedAccount<'info>,

    // Akun mint token yang akan diperbarui (readonly)
    /// CHECK: This will be checked during lending program invoke
    pub mint: UncheckedAccount<'info>,

    // Akun mint fToken yang akan diperbarui (readonly)
    /// CHECK: This will be checked during lending program invoke
    pub f_token_mint: UncheckedAccount<'info>,

    // Akun token reserve dari liquidity program untuk supply token (readonly)
    /// CHECK: This will be checked during lending program invoke
    pub supply_token_reserves_liquidity: UncheckedAccount<'info>,

    // Akun lending rewards rate model dengan constraint has_one untuk mint
    #[account(mut, has_one = mint @ ErrorCodes::InvalidMint)]
    pub lending_rewards_rate_model: Account<'info, LendingRewardsRateModel>,

    // Akun program lending yang akan di-invoke melalui CPI
    /// CHECK: This will be checked during lending program invoke
    #[account(address = lending_rewards_admin.lending_program @ ErrorCodes::InvalidLendingProgram)]
    pub lending_program: UncheckedAccount<'info>,
}

// Implementasi method untuk struct LendingRewards dengan lifetime 'info
impl<'info> LendingRewards<'info> {
    // Fungsi untuk memulai rewards dengan parameter konfigurasi
    pub fn start(
        // Referensi mutable ke self untuk memodifikasi lending_rewards_rate_model
        &mut self,
        // Jumlah total reward yang akan didistribusikan selama periode rewards
        reward_amount: u64,
        // Durasi periode rewards dalam detik
        duration: u64,
        // Timestamp Unix ketika rewards dimulai
        start_time: u64,
        // TVL awal untuk menentukan kapan rewards mulai dihitung
        start_tvl: u64,
    ) -> Result<()> {
        // Mendapatkan referensi mutable ke lending_rewards_rate_model
        let lending_rewards_rate_model = &mut self.lending_rewards_rate_model;

        // Memeriksa apakah duration adalah 0 (tidak valid)
        if duration == 0 {
            // Mengembalikan error jika duration adalah 0
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memeriksa apakah reward_amount adalah 0 (tidak valid)
        if reward_amount == 0 {
            // Mengembalikan error jika reward_amount adalah 0
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Mengambil timestamp Unix saat ini dari Clock sysvar
        let current_time = Clock::get()?.unix_timestamp.cast()?;
        // Menghitung waktu akhir dari periode rewards saat ini
        let end_time = lending_rewards_rate_model
            // Mengambil start_time dari lending_rewards_rate_model
            .start_time
            // Menambahkan duration untuk mendapatkan end_time
            .safe_add(lending_rewards_rate_model.duration)?;

        // Memeriksa apakah current_time masih dalam periode rewards saat ini atau sebelumnya berakhir
        if current_time <= end_time {
            // Mengembalikan error jika rewards belum berakhir
            return Err(ErrorCodes::NotEnded.into());
        } else {
            // Memeriksa apakah ada rewards berikutnya yang sudah dalam antrian
            if lending_rewards_rate_model.next_reward_amount > 0 {
                // Mengembalikan error jika rewards berikutnya sudah dalam antrian
                return Err(ErrorCodes::MustTransitionToNext.into());
            }

            // Memeriksa apakah ada rewards yang sudah ada sebelumnya
            if lending_rewards_rate_model.yearly_reward > 0 {
                // Jika ada rewards yang sudah ada sebelumnya, pastikan rewards sebelumnya sudah fully synced
                // if any rewards have existed already,
                // make sure previous rewards are fully synced up until end_time before overwriting the configs
                // Membuat struktur akun untuk CPI call ke lending program
                let accounts = UpdateRateAccounts {
                    // Meneruskan lending_account untuk CPI
                    lending_account: self.lending_account.to_account_info(),
                    // Meneruskan mint untuk CPI
                    mint: self.mint.to_account_info(),
                    // Meneruskan f_token_mint untuk CPI
                    f_token_mint: self.f_token_mint.to_account_info(),
                    // Meneruskan supply_token_reserves_liquidity untuk CPI
                    supply_token_reserves_liquidity: self
                        .supply_token_reserves_liquidity
                        .to_account_info(),
                    // Meneruskan lending_rewards_rate_model untuk CPI
                    rewards_rate_model: lending_rewards_rate_model.to_account_info(),
                    // Meneruskan lending_program untuk CPI
                    lending_program: self.lending_program.clone(),
                };

                // Memanggil update_rate untuk memperbarui harga exchange di lending program
                accounts.update_rate()?;
            }
        }

        // Menentukan actual_start_time berdasarkan start_time yang diberikan
        let actual_start_time = if start_time == 0 {
            // Jika start_time adalah 0, gunakan current_time
            current_time
        } else {
            // Jika start_time tidak 0, pastikan start_time >= current_time
            require!(start_time >= current_time, ErrorCodes::InvalidParams);
            // Gunakan start_time yang diberikan
            start_time
        };

        // Mengatur start_time dengan actual_start_time
        lending_rewards_rate_model.start_time = actual_start_time;
        // Mengatur duration dengan duration yang diberikan
        lending_rewards_rate_model.duration = duration;
        // Menghitung yearly_reward dari reward_amount dan duration
        lending_rewards_rate_model.yearly_reward = reward_amount
            // Mengkonversi reward_amount dari u64 ke u128 untuk menghindari overflow
            .cast::<u128>()?
            // Mengalikan dengan SECONDS_PER_YEAR untuk mendapatkan yearly reward
            .safe_mul(SECONDS_PER_YEAR)?
            // Membagi dengan duration untuk mendapatkan reward per detik per tahun
            .safe_div(duration.cast()?)?
            // Mengkonversi hasil kembali ke u64
            .cast()?;
        // Mengatur start_tvl dengan start_tvl yang diberikan
        lending_rewards_rate_model.start_tvl = start_tvl;

        // Emit event LogStartRewards untuk mencatat transaksi start rewards
        emit!(LogStartRewards {
            // Meneruskan reward_amount ke event
            reward_amount,
            // Meneruskan duration ke event
            duration,
            // Meneruskan actual_start_time ke event
            start_time: actual_start_time,
            // Meneruskan mint dari lending_rewards_rate_model ke event
            mint: lending_rewards_rate_model.mint,
        });

        // Mengembalikan Ok jika start rewards berhasil
        Ok(())
    }

    // Fungsi untuk menghentikan rewards
    pub fn stop(&mut self) -> Result<()> {
        // Mendapatkan referensi ke lending_rewards_rate_model
        let lending_rewards_rate_model = &self.lending_rewards_rate_model;
        // Mengambil timestamp Unix saat ini dari Clock sysvar
        let current_time: u64 = Clock::get()?.unix_timestamp.cast()?;
        // Menghitung waktu akhir dari periode rewards saat ini
        let end_time = lending_rewards_rate_model
            // Mengambil start_time dari lending_rewards_rate_model
            .start_time
            // Menambahkan duration untuk mendapatkan end_time
            .safe_add(lending_rewards_rate_model.duration)?;

        // Memeriksa apakah rewards belum dimulai atau sudah berakhir
        if lending_rewards_rate_model.start_time == 0 || current_time > end_time {
            // Mengembalikan error jika rewards sudah berhenti
            return Err(ErrorCodes::AlreadyStopped.into());
        }

        // Memeriksa apakah ada rewards berikutnya yang sudah dalam antrian
        if lending_rewards_rate_model.next_reward_amount > 0 {
            // Mengembalikan error jika rewards berikutnya sudah dalam antrian
            return Err(ErrorCodes::NextRewardsQueued.into());
        }

        // Membuat struktur akun untuk CPI call ke lending program
        let accounts = UpdateRateAccounts {
            // Meneruskan lending_account untuk CPI
            lending_account: self.lending_account.to_account_info(),
            // Meneruskan mint untuk CPI
            mint: self.mint.to_account_info(),
            // Meneruskan f_token_mint untuk CPI
            f_token_mint: self.f_token_mint.to_account_info(),
            // Meneruskan supply_token_reserves_liquidity untuk CPI
            supply_token_reserves_liquidity: self.supply_token_reserves_liquidity.to_account_info(),
            // Meneruskan lending_rewards_rate_model untuk CPI
            rewards_rate_model: self.lending_rewards_rate_model.to_account_info(),
            // Meneruskan lending_program untuk CPI
            lending_program: self.lending_program.clone(),
        };

        // Memanggil update_rate untuk memperbarui harga exchange di lending program
        accounts.update_rate()?;

        // Mendapatkan referensi mutable ke lending_rewards_rate_model
        let lending_rewards_rate_model = &mut self.lending_rewards_rate_model;

        // Menghitung duration baru sebagai selisih antara current_time dan start_time
        lending_rewards_rate_model.duration = current_time
            // Mengurangi current_time dengan start_time
            .saturating_sub(lending_rewards_rate_model.start_time)
            // Mengurangi 1 untuk memastikan rewards berakhir sebelum current_time
            .saturating_sub(1);

        // Emit event LogStopRewards untuk mencatat transaksi stop rewards
        emit!(LogStopRewards {
            // Meneruskan mint dari lending_rewards_rate_model ke event
            mint: lending_rewards_rate_model.mint,
        });

        // Mengembalikan Ok jika stop rewards berhasil
        Ok(())
    }

    // Fungsi untuk membatalkan rewards yang sudah dalam antrian
    pub fn cancel(&mut self) -> Result<()> {
        // Mendapatkan referensi mutable ke lending_rewards_rate_model
        let lending_rewards_rate_model = &mut self.lending_rewards_rate_model;

        // Mengambil timestamp Unix saat ini dari Clock sysvar
        let current_time: u64 = Clock::get()?.unix_timestamp.cast()?;
        // Menghitung waktu akhir dari periode rewards saat ini
        let end_time = lending_rewards_rate_model
            // Mengambil start_time dari lending_rewards_rate_model
            .start_time
            // Menambahkan duration untuk mendapatkan end_time
            .safe_add(lending_rewards_rate_model.duration)?;

        // Memeriksa apakah tidak ada rewards berikutnya yang dalam antrian
        if lending_rewards_rate_model.next_reward_amount == 0 {
            // Mengembalikan error jika tidak ada rewards dalam antrian
            return Err(ErrorCodes::NoQueuedRewards.into());
        }

        // Memeriksa apakah periode rewards saat ini sudah berakhir
        if current_time > end_time {
            // Mengembalikan error jika harus melakukan transisi ke rewards berikutnya
            return Err(ErrorCodes::MustTransitionToNext.into());
        }

        // Mengatur next_duration menjadi 0 untuk membatalkan rewards berikutnya
        lending_rewards_rate_model.next_duration = 0;
        // Mengatur next_reward_amount menjadi 0 untuk membatalkan rewards berikutnya
        lending_rewards_rate_model.next_reward_amount = 0;

        // Emit event LogCancelQueuedRewards untuk mencatat transaksi cancel queued rewards
        emit!(LogCancelQueuedRewards {
            // Meneruskan mint dari lending_rewards_rate_model ke event
            mint: lending_rewards_rate_model.mint,
        });

        // Mengembalikan Ok jika cancel rewards berhasil
        Ok(())
    }

    // Fungsi untuk memasukkan rewards berikutnya ke dalam antrian
    pub fn queue(&mut self, reward_amount: u64, duration: u64) -> Result<()> {
        // Mendapatkan referensi mutable ke lending_rewards_rate_model
        let lending_rewards_rate_model = &mut self.lending_rewards_rate_model;
        // Mengambil timestamp Unix saat ini dari Clock sysvar
        let current_time = Clock::get()?.unix_timestamp.cast()?;
        // Menghitung waktu akhir dari periode rewards saat ini
        let end_time = lending_rewards_rate_model
            // Mengambil start_time dari lending_rewards_rate_model
            .start_time
            // Menambahkan duration untuk mendapatkan end_time
            .safe_add(lending_rewards_rate_model.duration)?;

        // Memeriksa apakah duration adalah 0 (tidak valid)
        if duration == 0 {
            // Mengembalikan error jika duration adalah 0
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memeriksa apakah reward_amount adalah 0 (tidak valid)
        if reward_amount == 0 {
            // Mengembalikan error jika reward_amount adalah 0
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memeriksa apakah rewards belum dimulai
        if lending_rewards_rate_model.start_time == 0 {
            // Mengembalikan error jika rewards belum dimulai
            return Err(ErrorCodes::NoRewardsStarted.into());
        }

        // Memeriksa apakah ada rewards berikutnya yang sudah dalam antrian
        if lending_rewards_rate_model.next_reward_amount > 0 {
            // Mengembalikan error jika rewards berikutnya sudah dalam antrian
            return Err(ErrorCodes::NextRewardsQueued.into());
        }

        // Mengambil start_tvl dari lending_rewards_rate_model untuk digunakan jika rewards sudah berakhir
        let start_tvl = lending_rewards_rate_model.start_tvl;

        // Memeriksa apakah periode rewards saat ini sudah berakhir
        if current_time > end_time {
            // Jika periode rewards sudah berakhir, langsung mulai rewards berikutnya
            return self.start(reward_amount, duration, current_time, start_tvl);
        }

        // Mengatur next_reward_amount dengan reward_amount yang diberikan
        lending_rewards_rate_model.next_reward_amount = reward_amount;
        // Mengatur next_duration dengan duration yang diberikan
        lending_rewards_rate_model.next_duration = duration;

        // Emit event LogQueueNextRewards untuk mencatat transaksi queue next rewards
        emit!(LogQueueNextRewards {
            // Meneruskan reward_amount ke event
            reward_amount,
            // Meneruskan duration ke event
            duration,
            // Meneruskan mint dari lending_rewards_rate_model ke event
            mint: lending_rewards_rate_model.mint,
        });

        // Mengembalikan Ok jika queue rewards berhasil
        Ok(())
    }
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context transisi ke rewards berikutnya
pub struct TransitionToNextRewards<'info> {
    // Akun PDA admin lending rewards
    #[account()]
    pub lending_rewards_admin: Account<'info, LendingRewardsAdmin>,

    // Akun lending yang akan diperbarui harga exchange-nya (mutable)
    /// CHECK: This will be checked during lending program invoke
    #[account(mut)]
    pub lending_account: UncheckedAccount<'info>,

    // Akun mint token yang akan diperbarui (readonly)
    /// CHECK: This will be checked during lending program invoke
    pub mint: UncheckedAccount<'info>,

    // Akun mint fToken yang akan diperbarui (readonly)
    /// CHECK: This will be checked during lending program invoke
    pub f_token_mint: UncheckedAccount<'info>,

    // Akun token reserve dari liquidity program untuk supply token (readonly)
    /// CHECK: This will be checked during lending program invoke
    pub supply_token_reserves_liquidity: UncheckedAccount<'info>,

    // Akun lending rewards rate model dengan constraint has_one untuk mint
    #[account(mut, has_one = mint @ ErrorCodes::InvalidMint)]
    pub lending_rewards_rate_model: Account<'info, LendingRewardsRateModel>,

    // Akun program lending yang akan di-invoke melalui CPI
    /// CHECK: This will be checked during lending program invoke
    #[account(address = lending_rewards_admin.lending_program @ ErrorCodes::InvalidLendingProgram)]
    pub lending_program: UncheckedAccount<'info>,
}

// Implementasi method untuk struct TransitionToNextRewards dengan lifetime 'info
impl<'info> TransitionToNextRewards<'info> {
    // Fungsi untuk melakukan transisi ke rewards berikutnya
    pub fn next(&mut self) -> Result<()> {
        // Mendapatkan referensi ke lending_rewards_rate_model
        let lending_rewards_rate_model = &self.lending_rewards_rate_model;
        // Mengambil timestamp Unix saat ini dari Clock sysvar
        let current_time: u64 = Clock::get()?.unix_timestamp.cast()?;
        // Mengambil start_time dari lending_rewards_rate_model
        let start_time = lending_rewards_rate_model.start_time;
        // Menghitung waktu akhir dari periode rewards saat ini
        let end_time = start_time.safe_add(lending_rewards_rate_model.duration)?;

        // Memastikan bahwa current_time lebih besar dari end_time (periode rewards sudah berakhir)
        require!(current_time > end_time, ErrorCodes::NotEnded);

        // Mengambil next_reward_amount dari lending_rewards_rate_model
        let next_reward_amount = lending_rewards_rate_model.next_reward_amount;
        // Memastikan bahwa next_reward_amount lebih besar dari 0 (ada rewards berikutnya)
        require!(next_reward_amount > 0, ErrorCodes::NoQueuedRewards);

        // Mengambil next_duration dari lending_rewards_rate_model
        let next_duration = lending_rewards_rate_model.next_duration;

        // Membuat struktur akun untuk CPI call ke lending program
        let accounts = UpdateRateAccounts {
            // Meneruskan lending_account untuk CPI
            lending_account: self.lending_account.to_account_info(),
            // Meneruskan mint untuk CPI
            mint: self.mint.to_account_info(),
            // Meneruskan f_token_mint untuk CPI
            f_token_mint: self.f_token_mint.to_account_info(),
            // Meneruskan supply_token_reserves_liquidity untuk CPI
            supply_token_reserves_liquidity: self.supply_token_reserves_liquidity.to_account_info(),
            // Meneruskan lending_rewards_rate_model untuk CPI
            rewards_rate_model: self.lending_rewards_rate_model.to_account_info(),
            // Meneruskan lending_program untuk CPI
            lending_program: self.lending_program.clone(),
        };

        // Memanggil update_rate untuk memperbarui harga exchange di lending program
        accounts.update_rate()?;

        // Mendapatkan referensi mutable ke lending_rewards_rate_model
        let lending_rewards_rate_model = &mut self.lending_rewards_rate_model;

        // Mengatur start_time dengan end_time dari periode rewards sebelumnya
        lending_rewards_rate_model.start_time = end_time;
        // Mengatur duration dengan next_duration
        lending_rewards_rate_model.duration = next_duration;
        // Menghitung yearly_reward dari next_reward_amount dan next_duration
        lending_rewards_rate_model.yearly_reward = next_reward_amount
            // Mengkonversi next_reward_amount dari u64 ke u128 untuk menghindari overflow
            .cast::<u128>()?
            // Mengalikan dengan SECONDS_PER_YEAR untuk mendapatkan yearly reward
            .safe_mul(SECONDS_PER_YEAR)?
            // Membagi dengan next_duration untuk mendapatkan reward per detik per tahun
            .safe_div(next_duration.cast()?)?
            // Mengkonversi hasil kembali ke u64
            .cast()?;

        // Menghitung waktu akhir dari periode rewards berikutnya
        let new_end_time = end_time.safe_add(next_duration)?;

        // Mengatur next_duration menjadi 0 untuk menghapus rewards berikutnya
        lending_rewards_rate_model.next_duration = 0;
        // Mengatur next_reward_amount menjadi 0 untuk menghapus rewards berikutnya
        lending_rewards_rate_model.next_reward_amount = 0;

        // Emit event LogTransitionedToNextRewards untuk mencatat transaksi transisi ke rewards berikutnya
        emit!(LogTransitionedToNextRewards {
            // Meneruskan end_time sebagai start_time dari rewards berikutnya ke event
            start_time: end_time,
            // Meneruskan new_end_time sebagai end_time dari rewards berikutnya ke event
            end_time: new_end_time,
            // Meneruskan mint dari lending_rewards_rate_model ke event
            mint: lending_rewards_rate_model.mint,
        });

        // Mengembalikan Ok jika transisi ke rewards berikutnya berhasil
        Ok(())
    }
}
