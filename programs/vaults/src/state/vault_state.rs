use anchor_lang::prelude::*;

use crate::constants::{EXCHANGE_PRICE_SCALE_FACTOR, FOUR_DECIMALS, SECONDS_PER_YEAR};
use crate::state::CurrentLiquidity;
use crate::{errors::ErrorCodes, events::LogUpdateExchangePrices, state::*};

use library::math::{casting::*, safe_math::*};
use liquidity::state::TokenReserve;

#[account(zero_copy)]
#[derive(InitSpace)]
#[repr(C, packed)]
pub struct VaultState {
    pub vault_id: u16, // ID vault unik

    pub branch_liquidated: u8,  // Status likuidasi cabang aktif saat ini (0 = tidak, 1 = ya)
    pub topmost_tick: i32,      // Nilai tick tertinggi saat ini
    pub current_branch_id: u32, // ID cabang aktif saat ini
    pub total_branch_id: u32,   // Total jumlah cabang yang telah dibuat
    pub total_supply: u64,      // Total pasokan token jaminan
    pub total_borrow: u64,      // Total pinjaman token utang
    pub total_positions: u32,   // Total jumlah posisi pengguna

    pub absorbed_debt_amount: u128, // Jumlah utang mentah yang diserap
    pub absorbed_col_amount: u128,  // Jumlah jaminan mentah yang diserap

    pub absorbed_dust_debt: u64, // Utang debu yang diserap

    pub liquidity_supply_exchange_price: u64, // Harga tukar pasokan token jaminan likuiditas
    pub liquidity_borrow_exchange_price: u64, // Harga tukar pinjaman token utang likuiditas
    pub vault_supply_exchange_price: u64,     // Harga tukar pasokan token jaminan vault
    pub vault_borrow_exchange_price: u64,     // Harga tukar pinjaman token utang vault

    pub next_position_id: u32,      // ID posisi berikutnya yang akan dibuat
    pub last_update_timestamp: u64, // Waktu pembaruan terakhir (unix timestamp)
}

impl VaultState {
    // Mengatur ulang status likuidasi cabang ke tidak likuidasi
    pub fn reset_branch_liquidated(&mut self) {
        self.branch_liquidated = 0;
    }

    // Menandai cabang saat ini sebagai likuidasi
    pub fn set_branch_liquidated(&mut self) {
        self.branch_liquidated = 1;
    }

    // Mengatur ulang tick tertinggi ke nilai default (COLD_TICK)
    pub fn reset_top_tick(&mut self) {
        self.topmost_tick = COLD_TICK;
    }

    // Memperbarui status vault saat likuidasi berakhir
    pub fn update_state_at_liq_end(&mut self, tick: i32, branch_id: u32) -> Result<()> {
        self.set_branch_liquidated(); // Tandai cabang sebagai likuidasi
        self.topmost_tick = tick; // Perbarui tick tertinggi
        self.current_branch_id = branch_id; // Perbarui ID cabang aktif

        Ok(())
    }

    // Mengambil total pasokan dalam format u128
    pub fn get_total_supply(&self) -> Result<u128> {
        Ok(self.total_supply.cast()?)
    }

    // Menetapkan total pasokan baru
    pub fn set_total_supply(&mut self, new_total_supply: u128) -> Result<()> {
        self.total_supply = new_total_supply.cast()?;
        Ok(())
    }

    // Mengurangi total pasokan dengan jumlah tertentu
    pub fn reduce_total_supply(&mut self, amount: u128) -> Result<()> {
        self.total_supply = self.total_supply.safe_sub(amount.cast()?)?;
        Ok(())
    }

    // Mengambil total pinjaman dalam format u128
    pub fn get_total_borrow(&self) -> Result<u128> {
        Ok(self.total_borrow.cast()?)
    }

    // Menetapkan total pinjaman baru
    pub fn set_total_borrow(&mut self, new_total_borrow: u128) -> Result<()> {
        self.total_borrow = new_total_borrow.cast()?;
        Ok(())
    }

    // Mengurangi total pinjaman dengan jumlah tertentu
    pub fn reduce_total_borrow(&mut self, amount: u128) -> Result<()> {
        self.total_borrow = self.total_borrow.safe_sub(amount.cast()?)?;
        Ok(())
    }

    // Mengatur ulang jumlah utang dan jaminan yang diserap menjadi nol
    pub fn reset_absorbed_amounts(&mut self) {
        self.absorbed_debt_amount = 0;
        self.absorbed_col_amount = 0;
    }

    // Memperbarui jumlah utang debu yang diserap
    pub fn update_absorbed_dust_debt_amount(&mut self, dust_debt: u64, debt: u64) -> Result<()> {
        self.absorbed_dust_debt = self
            .absorbed_dust_debt
            .safe_add(dust_debt)? // Tambahkan utang debu baru
            .safe_sub(debt)?; // Kurangi utang yang sudah diproses

        Ok(())
    }

    // Menambahkan jumlah utang yang diserap
    pub fn add_absorbed_debt_amount(&mut self, debt: u128) -> Result<()> {
        self.absorbed_debt_amount = self.absorbed_debt_amount.safe_add(debt)?;

        Ok(())
    }

    // Menambahkan jumlah jaminan yang diserap
    pub fn add_absorbed_col_amount(&mut self, col: u128) -> Result<()> {
        self.absorbed_col_amount = self.absorbed_col_amount.safe_add(col)?;

        Ok(())
    }

    // Menambah total ID cabang sebesar 1 (internal)
    fn bump_total_branch_id(&mut self) {
        self.total_branch_id += 1;
    }

    // Memperbarui informasi cabang ketika cabang baru diinisialisasi
    pub fn update_branch_info_by_one(&mut self) {
        // Tambah total cabang sebesar 1
        self.bump_total_branch_id();

        // Atur ulang status likuidasi karena cabang baru diinisialisasi
        self.reset_branch_liquidated();

        // Tetapkan ID cabang aktif ke total cabang terbaru
        self.current_branch_id = self.total_branch_id;
    }

    // Memperbarui total pasokan dengan nilai baru dan lama
    pub fn update_total_supply(&mut self, new_supply: u128, old_supply: u128) -> Result<()> {
        let new_supply_raw = self
            .get_total_supply()? // Ambil pasokan saat ini
            .safe_add(new_supply)? // Tambahkan pasokan baru
            .safe_sub(old_supply)?; // Kurangi pasokan lama

        // Total pasokan dibulatkan ke bawah saat disimpan ke penyimpanan
        self.set_total_supply(new_supply_raw)?;

        Ok(())
    }

    // Memperbarui total pinjaman dengan nilai baru dan lama
    pub fn update_total_borrow(&mut self, new_borrow: u128, old_borrow: u128) -> Result<()> {
        let new_borrow_raw = self
            .get_total_borrow()? // Ambil pinjaman saat ini
            .safe_add(new_borrow)? // Tambahkan pinjaman baru
            .safe_sub(old_borrow)?; // Kurangi pinjaman lama

        // Total pinjaman dibulatkan ke atas saat disimpan ke penyimpanan
        self.set_total_borrow(new_borrow_raw)?;

        Ok(())
    }

    // Memperbarui tick tertinggi dan menangani transisi cabang jika diperlukan
    pub fn update_topmost_tick(
        &mut self,
        tick: i32,
        new_branch: &mut AccountLoader<Branch>,
    ) -> Result<()> {
        if self.is_branch_liquidated() {
            let mut new_branch = new_branch.load_mut()?; // Muat cabang baru dari akun

            // Verifikasi bahwa cabang baru yang dimuat adalah cabang yang benar
            if self.total_branch_id + 1 != new_branch.branch_id {
                return Err(error!(ErrorCodes::VaultNewBranchInvalid));
            }

            // Hubungkan cabang aktif baru dengan cabang aktif saat ini yang sekarang menjadi cabang dasar
            // Tick tertinggi saat ini sekarang menjadi tick minima cabang dasar
            new_branch.set_new_branch_state(self)?;

            // Perbarui status vault dengan cabang baru
            self.update_branch_info_by_one();
        }

        // Perbarui tick tertinggi di status vault dengan tick tertinggi baru yang tersedia
        self.topmost_tick = tick;

        Ok(())
    }

    // Menambah ID posisi berikutnya sebesar 1
    pub fn update_next_position_id(&mut self) {
        self.next_position_id += 1;
    }

    // Menambah total jumlah posisi sebesar 1
    pub fn increase_total_positions(&mut self) {
        self.total_positions += 1;
    }

    // Mengurangi total jumlah posisi sebesar 1 (aman dari underflow)
    pub fn decrease_total_positions(&mut self) {
        self.total_positions = self.total_positions.saturating_sub(1);
    }

    // Mengambil status tick saat ini (1 = normal, 2 = likuidasi)
    pub fn get_tick_status(&self) -> u8 {
        if self.is_branch_liquidated() {
            2 // Cabang likuidasi
        } else {
            1 // Cabang normal
        }
    }

    // Memeriksa apakah cabang aktif saat ini dalam status likuidasi
    pub fn is_branch_liquidated(&self) -> bool {
        self.branch_liquidated == 1
    }

    // Mengambil nilai tick tertinggi saat ini
    pub fn get_top_tick(&self) -> i32 {
        self.topmost_tick
    }

    // Merekam waktu pembaruan terakhir dari jam sistem (internal)
    fn record_last_update_timestamp(&mut self) -> Result<()> {
        self.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;
        Ok(())
    }

    // Menetapkan tick tertinggi baru berdasarkan status cabang dan tick yang memiliki utang
    pub fn set_top_tick<'info>(
        &mut self,
        branch_accounts: &mut BranchAccounts,
        tick_has_debt_accounts: &Box<TickHasDebtAccounts<'info>>,
    ) -> Result<i32> {
        let branch_id = self.current_branch_id; // Ambil ID cabang aktif
        let mut current_branch = branch_accounts.load_mut(branch_id)?; // Muat cabang aktif

        // Ambil tick minima cabang dasar (cabang yang terhubung)
        let base_branch_minima_tick = current_branch.connected_minima_tick;

        let top_tick = self.get_top_tick(); // Ambil tick tertinggi saat ini

        // Cari tick tertinggi berikutnya yang tidak likuidasi
        let next_top_tick_not_liquidated: i32 =
            tick_has_debt_accounts.fetch_next_top_tick(top_tick)?;

        // Pilih tick yang lebih tinggi sebagai tick tertinggi baru
        let new_top_tick = if base_branch_minima_tick > next_top_tick_not_liquidated {
            base_branch_minima_tick
        } else {
            next_top_tick_not_liquidated
        };

        if new_top_tick == COLD_TICK {
            // Pengguna terakhir meninggalkan vault
            self.reset_top_tick();
            self.reset_branch_liquidated();
        } else if new_top_tick == next_top_tick_not_liquidated {
            // Tick tertinggi baru ada di cabang aktif yang tidak likuidasi
            self.topmost_tick = new_top_tick;
            self.reset_branch_liquidated();
        } else {
            // Cabang dasar ada dan menjadi tick tertinggi berikutnya
            // Hapus cabang aktif saat ini dari status aktif
            // Tidak menghapus di sini karena akan diinisialisasi lagi saat tick tertinggi baru datang

            self.set_branch_liquidated(); // Tandai cabang saat ini sebagai likuidasi
            // Tetapkan cabang dasar sebagai cabang aktif
            self.topmost_tick = current_branch.connected_minima_tick; // Tick tertinggi baru = tick minima cabang dasar
            self.current_branch_id = current_branch.connected_branch_id; // Perbarui ID cabang aktif

            // Bersihkan data cabang aktif saat ini
            current_branch.reset_branch_data();

            // Kurangi total ID cabang sebesar 1
            self.total_branch_id = branch_id - 1;
        }

        Ok(new_top_tick)
    }

    // Mengambil semua harga tukar dari penyimpanan (internal)
    fn get_exchange_prices(&self) -> Result<(u128, u128, u128, u128)> {
        let vault_supply_ex_price: u128 = self.vault_supply_exchange_price.cast()?; // Harga tukar pasokan vault
        let vault_borrow_ex_price: u128 = self.vault_borrow_exchange_price.cast()?; // Harga tukar pinjaman vault
        let old_liq_supply_ex_price: u128 = self.liquidity_supply_exchange_price.cast()?; // Harga tukar pasokan likuiditas lama
        let old_liq_borrow_ex_price: u128 = self.liquidity_borrow_exchange_price.cast()?; // Harga tukar pinjaman likuiditas lama

        Ok((
            vault_supply_ex_price,
            vault_borrow_ex_price,
            old_liq_supply_ex_price,
            old_liq_borrow_ex_price,
        ))
    }

    // Memuat dan menghitung harga tukar terbaru dari cadangan token
    pub fn load_exchange_prices(
        &self,
        vault_config: &VaultConfig,
        supply_token_reserves_account: &AccountLoader<TokenReserve>,
        borrow_token_reserves_account: &AccountLoader<TokenReserve>,
    ) -> Result<(u128, u128, u128, u128)> {
        let supply_token_reserves = supply_token_reserves_account.load()?; // Muat cadangan token pasokan
        let borrow_token_reserves = borrow_token_reserves_account.load()?; // Muat cadangan token pinjaman

        // Ambil harga tukar vault terbaru dengan harga tukar likuiditas lama
        let (
            mut vault_supply_ex_price,
            mut vault_borrow_ex_price,
            old_liq_supply_ex_price,
            old_liq_borrow_ex_price,
        ) = self.get_exchange_prices()?;

        // Hitung harga tukar likuiditas terbaru dari cadangan
        let (liq_supply_ex_price, _) = supply_token_reserves.calculate_exchange_prices()?;
        let (_, liq_borrow_ex_price) = borrow_token_reserves.calculate_exchange_prices()?;

        // Validasi bahwa harga tukar likuiditas tidak menurun (harus selalu naik)
        if liq_supply_ex_price < old_liq_supply_ex_price
            || liq_borrow_ex_price < old_liq_borrow_ex_price
        {
            // Harga tukar likuiditas baru < lama. Harga tukar likuiditas hanya boleh naik.
            // Jika tidak, ada yang salah dan hindari melanjutkan dengan hasil yang tidak diketahui.
            return Err(error!(ErrorCodes::VaultLiquidityExchangePriceUnexpected));
        }

        let vault_supply_ex_price_old = vault_supply_ex_price; // Simpan harga tukar pasokan vault lama

        // Harga tukar likuiditas selalu naik di blok berikutnya. Jadi pengurangan dengan yang lama tidak akan negatif
        // uint64 * 1e18 adalah angka maksimal yang bisa ada
        // Hitung peningkatan harga tukar pasokan w.r.t harga tukar likuiditas terakhir yang disimpan
        let liq_supply_increase_in_percent: u128 = liq_supply_ex_price
            .safe_mul(EXCHANGE_PRICE_SCALE_FACTOR)? // Kalikan dengan faktor skala
            .safe_div(old_liq_supply_ex_price)?; // Bagi dengan harga tukar likuiditas lama

        // Sangat sulit harga tukar meluap bahkan dalam 100 tahun tetapi jika terjadi tidak masalah di sini
        // karena kami tidak memperbarui harga tukar pasokan vault yang disimpan di penyimpanan
        vault_supply_ex_price = vault_supply_ex_price
            .safe_mul(liq_supply_increase_in_percent)? // Kalikan dengan persentase peningkatan
            .safe_div(EXCHANGE_PRICE_SCALE_FACTOR)?; // Bagi dengan faktor skala

        // Hitung perbedaan waktu sejak pembaruan terakhir
        let time_diff = Clock::get()?
            .unix_timestamp
            .cast::<u128>()?
            .safe_sub(self.last_update_timestamp.cast()?)?;

        // Terapkan tingkat pasokan magnifier jika dikonfigurasi
        if vault_config.supply_rate_magnifier != 0 {
            let supply_rate_change: u128 = vault_supply_ex_price_old
                .safe_mul(time_diff)? // Kalikan dengan perbedaan waktu
                .safe_mul(vault_config.supply_rate_magnifier.abs().cast()?)? // Kalikan dengan magnifier
                .safe_div(FOUR_DECIMALS)? // Bagi dengan 4 desimal
                .safe_div(SECONDS_PER_YEAR)?; // Bagi dengan detik per tahun

            if vault_config.supply_rate_magnifier > 0 {
                vault_supply_ex_price = vault_supply_ex_price.safe_add(supply_rate_change)?; // Tambahkan perubahan
            } else {
                vault_supply_ex_price = vault_supply_ex_price.safe_sub(supply_rate_change)?; // Kurangi perubahan
            }
        }

        let vault_borrow_ex_price_old = vault_borrow_ex_price; // Simpan harga tukar pinjaman vault lama

        // Hitung peningkatan harga tukar pinjaman w.r.t harga tukar likuiditas terakhir yang disimpan
        let liq_borrow_increase_in_percent: u128 = liq_borrow_ex_price
            .safe_mul(EXCHANGE_PRICE_SCALE_FACTOR)? // Kalikan dengan faktor skala
            .safe_div(old_liq_borrow_ex_price)?; // Bagi dengan harga tukar likuiditas lama

        vault_borrow_ex_price = vault_borrow_ex_price
            .safe_mul(liq_borrow_increase_in_percent)? // Kalikan dengan persentase peningkatan
            .safe_div_ceil(EXCHANGE_PRICE_SCALE_FACTOR)?; // Bagi dengan faktor skala (bulatkan ke atas)

        // Terapkan tingkat pinjaman magnifier jika dikonfigurasi
        if vault_config.borrow_rate_magnifier != 0 {
            let borrow_rate_change: u128 = vault_borrow_ex_price_old
                .safe_mul(time_diff)? // Kalikan dengan perbedaan waktu
                .safe_mul(vault_config.borrow_rate_magnifier.abs().cast()?)? // Kalikan dengan magnifier
                .safe_div(FOUR_DECIMALS)? // Bagi dengan 4 desimal
                .safe_div(SECONDS_PER_YEAR)?; // Bagi dengan detik per tahun

            if vault_config.borrow_rate_magnifier > 0 {
                vault_borrow_ex_price = vault_borrow_ex_price.safe_add(borrow_rate_change)?; // Tambahkan perubahan
            } else {
                vault_borrow_ex_price = vault_borrow_ex_price.safe_sub(borrow_rate_change)?; // Kurangi perubahan
            }
        }

        // Kembalikan harga tukar likuiditas terbaru dan harga tukar vault yang diperbarui
        Ok((
            liq_supply_ex_price,
            liq_borrow_ex_price,
            vault_supply_ex_price,
            vault_borrow_ex_price,
        ))
    }

    // Memperbarui dan menyimpan semua harga tukar ke penyimpanan
    pub fn update_exchange_prices(
        &mut self,
        vault_config: &VaultConfig,
        supply_token_reserves: &AccountLoader<TokenReserve>,
        borrow_token_reserves: &AccountLoader<TokenReserve>,
    ) -> Result<()> {
        let (
            liq_supply_ex_price,
            liq_borrow_ex_price,
            vault_supply_ex_price,
            vault_borrow_ex_price,
        ) =
            self.load_exchange_prices(vault_config, supply_token_reserves, borrow_token_reserves)?; // Muat harga tukar terbaru

        // Perbarui harga tukar likuiditas di penyimpanan
        self.liquidity_supply_exchange_price = liq_supply_ex_price.cast()?;
        self.liquidity_borrow_exchange_price = liq_borrow_ex_price.cast()?;
        // Perbarui harga tukar vault di penyimpanan
        self.vault_supply_exchange_price = vault_supply_ex_price.cast()?;
        self.vault_borrow_exchange_price = vault_borrow_ex_price.cast()?;
        // Catat waktu pembaruan terakhir
        self.record_last_update_timestamp()?;

        // Emit event untuk mencatat pembaruan harga tukar
        emit!(LogUpdateExchangePrices {
            liquidity_supply_exchange_price: self.liquidity_supply_exchange_price,
            liquidity_borrow_exchange_price: self.liquidity_borrow_exchange_price,
            vault_supply_exchange_price: self.vault_supply_exchange_price,
            vault_borrow_exchange_price: self.vault_borrow_exchange_price,
        });

        Ok(())
    }

    // Menyerap jumlah debu untuk likuidasi
    pub fn absorb_dust_amount_for_liquidate(
        &mut self,
        current_data: &mut CurrentLiquidity,
    ) -> Result<()> {
        let absorbed_debt: u128 = self.absorbed_debt_amount; // Ambil utang yang diserap
        let absorbed_col: u128 = self.absorbed_col_amount; // Ambil jaminan yang diserap

        if absorbed_debt > current_data.debt_remaining {
            // Utang yang diserap lebih besar dari utang yang tersisa
            // Hapus jaminan dalam proporsi yang sama dengan utang
            current_data.total_col_liq = absorbed_col
                .safe_mul(current_data.debt_remaining)? // Kalikan jaminan dengan utang tersisa
                .safe_div(absorbed_debt)?; // Bagi dengan utang yang diserap

            // Perbarui jumlah jaminan yang diserap
            self.absorbed_col_amount = absorbed_col.safe_sub(current_data.total_col_liq)?;

            // Perbarui utang yang dilikuidasi
            current_data.total_debt_liq = current_data.debt_remaining;
            self.absorbed_debt_amount = absorbed_debt.safe_sub(current_data.debt_remaining)?;

            current_data.debt_remaining = 0; // Tidak ada utang yang tersisa
        } else {
            // Utang yang diserap lebih kecil atau sama dengan utang yang tersisa
            // Bersihkan semua utang dan jaminan yang diserap
            self.reset_absorbed_amounts();

            current_data.debt_remaining = current_data.debt_remaining.safe_sub(absorbed_debt)?; // Kurangi utang yang tersisa
            current_data.total_debt_liq = absorbed_debt; // Utang yang dilikuidasi = utang yang diserap
            current_data.total_col_liq = absorbed_col; // Jaminan yang dilikuidasi = jaminan yang diserap
        }

        Ok(())
    }
}
