use anchor_lang::prelude::*;

use crate::{
    constants::{
        BILLION, EXCHANGE_PRICES_PRECISION, FOUR_DECIMALS, INITIAL_BRANCH_DEBT_FACTOR,
        MAX_LIQUIDATION_ROUNDING_DIFF, X30,
    },
    errors::ErrorCodes,
    events::LogLiquidationRoundingDiff,
    invokes::*,
    state::*,
};

use library::math::{bn::*, casting::*, safe_math::*, tick::TickMath, u256::safe_multiply_divide};

// Struct untuk menyimpan state posisi pengguna sebelum operasi
#[derive(Default)]
pub struct OldState {
    // ## Posisi pengguna sebelum update ##
    // Jumlah collateral raw sebelum operasi
    pub old_col_raw: u128,
    // Jumlah net debt raw sebelum operasi (total debt - dust debt)
    pub old_net_debt_raw: u128, // total debt - dust debt
    // Tick posisi sebelum operasi
    pub old_tick: i32,
}

// Implementasi method untuk struct OldState
impl OldState {
    // Fungsi untuk menghitung rasio collateral terhadap debt sebelum operasi
    pub fn get_old_ratio(&self) -> Result<u128> {
        // Menghitung rasio dengan mengalikan net debt dengan ZERO_TICK_SCALED_RATIO dan membagi dengan collateral
        Ok(self
            // Mengambil net debt raw
            .old_net_debt_raw
            // Mengalikan dengan ZERO_TICK_SCALED_RATIO untuk scaling
            .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)?
            // Membagi dengan collateral raw untuk mendapat rasio
            .safe_div(self.old_col_raw)?)
    }
}

// Struct untuk menyimpan variabel memory selama operasi posisi
#[derive(Default)]
#[repr(C, packed)]
#[zero_copy]
pub struct OperateMemoryVars {
    // ## Posisi pengguna setelah update ##
    // Jumlah collateral raw setelah operasi
    pub col_raw: u128,
    // Jumlah debt raw setelah operasi
    pub debt_raw: u128,
    // Jumlah dust debt raw setelah operasi
    pub dust_debt_raw: u128,
    // Tick posisi setelah operasi
    pub tick: i32,
    // ID tick posisi setelah operasi
    pub tick_id: u32,
}

// Implementasi method untuk struct OperateMemoryVars
impl OperateMemoryVars {
    // Fungsi untuk mengambil posisi terbaru pengguna setelah liquidation
    pub fn fetch_latest_position(
        &mut self,
        // Referensi ke data tick saat ini
        tick_data: &Tick,
        // Referensi ke tick ID liquidation account
        tick_id_liquidation: &AccountLoader<TickIdLiquidation>,
        // Referensi ke branch accounts untuk loading branch data
        branch_accounts: &BranchAccounts,
    ) -> Result<u32> {
        // Memeriksa apakah total ID tick sama dengan tick ID pengguna
        // Jika sama, ambil status dari tick data, jika tidak ambil dari tick ID liquidation
        let (is_fully_liquidated, mut branch_id, connection_factor) =
            // Cek apakah total_ids tick sama dengan tick_id pengguna
            if tick_data.total_ids == self.tick_id {
                // Jika sama, ambil status tick dari tick data
                tick_data.get_tick_status()?
            } else {
                // Jika tidak sama, load tick ID liquidation dan ambil status dari sana
                let tick_id_liquidation_load = tick_id_liquidation.load()?;
                // Validasi bahwa tick dan tick_id sesuai
                tick_id_liquidation_load.validate(self.tick, self.tick_id)?;

                // Ambil status tick dari tick ID liquidation
                tick_id_liquidation_load.get_tick_status(self.tick_id)?
            };

        // Simpan debt raw awal sebelum diproses
        let initial_position_raw_debt: u128 = self.debt_raw;
        // Inisialisasi debt raw dengan nilai awal
        let mut position_raw_debt: u128 = initial_position_raw_debt;
        // Inisialisasi collateral raw dengan 0
        let mut position_raw_col: u128 = 0;

        // Cek apakah pengguna sudah 100% dilunasi
        if is_fully_liquidated {
            // Jika 100% dilunasi, set tick ke COLD_TICK
            self.tick = COLD_TICK;
            // Set debt ke 0
            position_raw_debt = 0;
        } else {
            // Jika belum 100% dilunasi, hitung posisi terbaru
            // Inisialisasi connection factor dengan nilai dari status
            let mut current_connection_factor: u128 = connection_factor.cast()?;

            // Penjelasan tentang connection debt factor
            // Jika branch digabung, connection debt factor digunakan untuk menghitung liquidation sempurna
            // Contoh: Pengguna di top branch
            // Di branch pertama, pengguna dilunasi ke debt factor 0.5 kemudian branch digabung (branching mulai dari 1)
            // Di branch kedua, dilunasi ke 0.4 tapi saat branch pertama digabung debt factor di branch ini adalah 0.6
            // Artinya di branch 1, pengguna dilunasi 50% & di branch 2 sebesar 33.33%. Total 66.6%.
            // Connection factor akan menjadi 0.6/0.5 = 1.2
            // Untuk mendapat posisi pengguna: finalDebt = (0.4 / (1 * 1.2)) * debtBeforeLiquidation
            // 0.4 adalah minima debt factor dari branch aktif saat ini
            // 1 adalah debt factor dari mana pengguna memulai
            // 1.2 adalah connection factor yang dihitung dari 0.6 / 0.5
            
            // Load branch saat ini untuk diproses
            let mut current_branch = branch_accounts.load(branch_id)?;
            // Loop melalui semua branch yang digabung
            while current_branch.is_merged() {
                // Branch sudah digabung
                // Kalikan connection factor dengan debt factor dari branch yang digabung
                current_connection_factor = mul_big_number(
                    // Konversi current_connection_factor ke u256
                    current_connection_factor.cast()?,
                    // Konversi debt_factor dari branch ke u256
                    current_branch.debt_factor.cast()?,
                )?
                // Konversi hasil kembali ke u128
                .cast()?;

                // Cek apakah pengguna sudah ~100% dilunasi
                if current_connection_factor == MAX_MASK_DEBT_FACTOR.cast()? {
                    // Jika sudah, keluar dari loop
                    break;
                }

                // Pindah ke branch yang terhubung
                branch_id = current_branch.connected_branch_id;
                // Load branch berikutnya
                current_branch = branch_accounts.load(branch_id)?;
            }

            // Cek apakah branch ditutup atau pengguna ~100% dilunasi
            if current_branch.is_closed()
                || current_connection_factor == MAX_MASK_DEBT_FACTOR.cast()?
            {
                // Branch ditutup (atau pengguna dilunasi ~100%). Set posisi pengguna ke 0
                // Kasus langka untuk situasi ini
                // Branch sering ditutup tapi sekali ditutup sulit jika ada pengguna yang iterasi di sana
                // Jika ada pengguna maka pengguna itu akan sangat kecil seperti beberapa sen
                // Set tick ke COLD_TICK
                self.tick = COLD_TICK;
                // Set debt ke 0
                position_raw_debt = 0;
            } else {
                // Branch tidak ditutup dan pengguna tidak 100% dilunasi
                // Load branch untuk mendapat minima debt factor
                let branch = branch_accounts.load(branch_id)?;
                // Jika branch tidak digabung, branch utama yang terhubung akan memiliki minima debt factor
                // position debt = debt * base branch minimaDebtFactor / connectionFactor
                // Ambil minima debt factor dari branch
                let branch_min_debt_factor: u128 = branch.get_branch_debt_factor()?;

                // Hitung debt posisi dengan formula: debt * minima_debt_factor / connection_factor
                position_raw_debt = mul_div_normal(
                    // Konversi debt ke u256
                    position_raw_debt.cast()?,
                    // Konversi minima debt factor ke u256
                    branch_min_debt_factor.cast()?,
                    // Konversi connection factor ke u256
                    current_connection_factor.cast()?,
                )?
                // Konversi hasil kembali ke u128
                .cast()?;

                // Kurangi debt sebesar 0.01% jika sudah dilunasi
                if position_raw_debt > initial_position_raw_debt.safe_div(100)? {
                    // Kurangi liquidity pengguna sebesar 0.01% jika pengguna sudah dilunasi
                    // Ini memastikan branch selalu memiliki debt meski semua pengguna yang dilunasi pergi
                    // Ini menghemat banyak logika & pertimbangan di fungsi Operate
                    // Jika tidak dilakukan maka harus menambah logika untuk menutup branch dan menyesuaikan koneksi factor
                    position_raw_debt = position_raw_debt
                        // Kalikan dengan (FOUR_DECIMALS - 1) untuk pengurangan 0.01%
                        .safe_mul(FOUR_DECIMALS - 1)?
                        // Bagi dengan FOUR_DECIMALS
                        .safe_div(FOUR_DECIMALS)?;
                } else {
                    // Jika debt berkurang lebih dari 99% dalam liquidation maka pengguna 100% dilunasi
                    position_raw_debt = 0;
                }

                // Cek apakah debt posisi masih > 0
                if position_raw_debt > 0 {
                    // Set tick posisi ke minima tick dari branch
                    self.tick = branch.minima_tick;

                    // Hitung collateral pengguna
                    // Ambil ratio pada tick saat ini
                    let ratio_at_tick: u128 = TickMath::get_ratio_at_tick(self.tick)?;
                    // Hitung ratio satu tick lebih rendah
                    let ratio_one_less: u128 = ratio_at_tick
                        // Kalikan dengan FOUR_DECIMALS
                        .safe_mul(FOUR_DECIMALS)?
                        // Bagi dengan TICK_SPACING
                        .safe_div(TickMath::TICK_SPACING)?;

                    // Hitung final ratio dengan partials
                    // Hitung panjang dari ratio saat ini ke ratio satu tick lebih rendah
                    let ratio_length: u128 = ratio_at_tick.safe_sub(ratio_one_less)?;
                    // Hitung final ratio dengan menambahkan partials
                    let final_ratio: u128 = ratio_one_less.safe_add(
                        // Kalikan panjang dengan minima tick partials
                        ratio_length
                            .safe_mul(branch.minima_tick_partials.cast()?)?
                            // Bagi dengan X30
                            .safe_div(X30)?,
                    )?;

                    // Hitung collateral dari debt dan ratio
                    position_raw_col = position_raw_debt
                        // Kalikan debt dengan ZERO_TICK_SCALED_RATIO
                        .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)?
                        // Bagi dengan final ratio
                        .safe_div(final_ratio)?;
                } else {
                    // Jika debt 0, set tick ke COLD_TICK
                    self.tick = COLD_TICK;
                }
            }
        }

        // Update debt raw dengan nilai yang dihitung
        self.debt_raw = position_raw_debt;
        // Update collateral raw dengan nilai yang dihitung
        self.col_raw = position_raw_col;

        // Kembalikan branch ID yang diproses
        Ok(branch_id)
    }

    // Fungsi untuk menghitung net debt raw (total debt - dust debt)
    pub fn get_net_debt_raw(&self) -> Result<u128> {
        // Kurangi debt raw dengan dust debt raw
        Ok(self.debt_raw.safe_sub(self.dust_debt_raw)?)
    }

    // Fungsi untuk menghitung rasio baru berdasarkan net debt raw baru
    pub fn get_new_ratio(&self, new_net_debt_raw: u128) -> Result<u128> {
        // Hitung rasio dengan mengalikan net debt dengan ZERO_TICK_SCALED_RATIO dan membagi dengan collateral
        Ok(new_net_debt_raw
            // Kalikan dengan ZERO_TICK_SCALED_RATIO untuk scaling
            .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)?
            // Bagi dengan collateral raw untuk mendapat rasio
            .safe_div(self.col_raw)?)
    }

    // Fungsi untuk menghitung scaled debt (debt yang diskalakan)
    // @dev kami menskalakan debt sebesar 1/billionth setiap kali pengguna berinteraksi dengan vault
    pub fn get_scaled_debt(&self, debt_raw: Option<u128>) -> Result<u128> {
        // Ambil debt_raw dari parameter atau gunakan self.debt_raw jika None
        let debt_raw = debt_raw.unwrap_or(self.debt_raw);

        // Hitung scaled debt dengan formula: (debt * (BILLION + 1)) / BILLION + 1
        Ok(debt_raw
            // Kalikan dengan (BILLION + 1)
            .safe_mul(BILLION + 1)?
            // Bagi dengan BILLION
            .safe_div(BILLION)?
            // Tambahkan 1
            .safe_add(1)?)
    }
}

// Struct untuk menyimpan state branch
#[derive(Default)]
#[repr(C, packed)]
#[zero_copy]
pub struct BranchState {
    // Minima tick dari branch ini
    pub minima_tick: i32,          // Minima tick of this branch Y
    // Partials dari minima tick branch yang terhubung
    pub minima_tick_partials: u32, // Partials of minima tick of branch this is connected to Y
    // Jumlah debt liquidity di branch ini
    pub debt_liquidity: u64,       // Debt liquidity at this branch Y

    // Untuk branch yang tidak digabung
    // Koefisien debt factor (35 bit koefisien | 15 bit exponent)
    pub debt_factor: u64, // Debt factor coefficient, 35 coefficient | 15 exponent, Y

    // Untuk semua branch
    // ID branch yang terhubung dengan branch ini
    pub connected_branch_id: u32, // Branch's ID with which this branch is connected Y
    // Minima tick dari branch yang terhubung
    pub connected_minima_tick: i32, // Minima tick of branch this is connected to
}

// Struct untuk menyimpan variabel memory branch selama liquidation
#[derive(Default)]
#[repr(C, packed)]
#[zero_copy]
pub struct BranchMemoryVars {
    // ID branch saat ini
    pub id: u32,
    // Data branch saat ini
    pub data: BranchState,
    // Debt factor branch saat ini
    pub debt_factor: u64,
    // Tick sampai mana liquidation terjadi
    pub minima_tick: i32, // tick until which liquidation happened
    // Data base branch (branch yang terhubung)
    pub base_branch_data: BranchState,
}

// Implementasi method untuk struct BranchMemoryVars
impl BranchMemoryVars {
    // Fungsi untuk mengupdate branch memory ke base branch
    pub fn update_branch_to_base_branch(&mut self) {
        // Update ID branch ke connected branch ID
        self.id = self.data.connected_branch_id;
        // Update data branch ke base branch data
        self.data = self.base_branch_data;
        // Update minima tick ke connected minima tick dari base branch
        self.minima_tick = self.base_branch_data.connected_minima_tick;
    }

    // Fungsi untuk menghitung current ratio dari minima tick
    pub fn get_current_ratio_from_minima_tick(&self) -> Result<u128> {
        // Hitung ratio pada minima tick
        // Ambil ratio pada minima tick
        let ratio = TickMath::get_ratio_at_tick(self.minima_tick)?;
        // Hitung ratio satu tick lebih rendah
        let ratio_one_less = ratio
            // Kalikan dengan FOUR_DECIMALS
            .safe_mul(FOUR_DECIMALS)?
            // Bagi dengan TICK_SPACING
            .safe_div(TickMath::TICK_SPACING)?;

        // Hitung panjang dari ratio saat ini ke ratio satu tick lebih rendah
        let length = ratio.safe_sub(ratio_one_less)?;

        // Hitung current ratio dengan partials
        // Tambahkan ratio_one_less dengan (length * minima_tick_partials) / X30
        let current_ratio = ratio_one_less.safe_add(
            // Kalikan panjang dengan minima tick partials
            length
                .safe_mul(self.data.minima_tick_partials.cast()?)?
                // Bagi dengan X30
                .safe_div(X30)?,
        )?;

        // Kembalikan current ratio
        Ok(current_ratio)
    }

    // Fungsi untuk mengupdate debt factor branch
    pub fn update_branch_debt_factor(&mut self, debt_factor: u128) -> Result<()> {
        // Kalikan debt factor saat ini dengan debt factor baru menggunakan mul_div_big_number
        self.debt_factor = mul_div_big_number(self.debt_factor, debt_factor)?;
        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengatur base branch data dari branch account
    pub fn set_base_branch_data(&mut self, branch: &Branch) -> Result<()> {
        // Buat BranchState dari data branch
        self.base_branch_data = BranchState {
            // Salin minima tick dari branch
            minima_tick: branch.minima_tick,
            // Salin minima tick partials dari branch
            minima_tick_partials: branch.minima_tick_partials,
            // Salin debt liquidity dari branch
            debt_liquidity: branch.debt_liquidity,
            // Salin debt factor dari branch
            debt_factor: branch.debt_factor,
            // Salin connected branch ID dari branch
            connected_branch_id: branch.connected_branch_id,
            // Salin connected minima tick dari branch
            connected_minima_tick: branch.connected_minima_tick,
        };

        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengatur branch data dari AccountLoader<Branch>
    pub fn set_branch_data_load(&mut self, branch: &AccountLoader<Branch>) -> Result<()> {
        // Load branch data dari AccountLoader
        let branch_data = branch.load()?;
        // Panggil set_branch_data dengan branch data yang di-load
        self.set_branch_data(&branch_data)?;

        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi private untuk mengatur branch data
    fn set_branch_data(&mut self, branch: &Branch) -> Result<()> {
        // Buat BranchState dari data branch
        self.data = BranchState {
            // Salin minima tick dari branch
            minima_tick: branch.minima_tick,
            // Salin minima tick partials dari branch
            minima_tick_partials: branch.minima_tick_partials,
            // Salin debt liquidity dari branch
            debt_liquidity: branch.debt_liquidity,
            // Salin debt factor dari branch
            debt_factor: branch.debt_factor,
            // Salin connected branch ID dari branch
            connected_branch_id: branch.connected_branch_id,
            // Salin connected minima tick dari branch
            connected_minima_tick: branch.connected_minima_tick,
        };

        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mereset branch data ke default
    pub fn reset_branch_data(&mut self) {
        // Reset data branch ke default
        self.data = BranchState::default();
        // Set minima tick ke COLD_TICK
        self.data.minima_tick = COLD_TICK;
        // Set connected minima tick ke COLD_TICK
        self.data.connected_minima_tick = COLD_TICK;
    }

    // Fungsi untuk mengatur branch data dalam memory dari branch account
    pub fn set_branch_data_in_memory(&mut self, branch: &Branch) -> Result<()> {
        // Set ID branch dari branch ID
        self.id = branch.branch_id;

        // Panggil set_branch_data untuk mengatur data branch
        self.set_branch_data(branch)?;

        // Set debt factor dari data branch
        self.debt_factor = self.data.debt_factor;

        // Jika debt factor adalah 0, set ke INITIAL_BRANCH_DEBT_FACTOR
        if self.debt_factor == 0 {
            self.debt_factor = INITIAL_BRANCH_DEBT_FACTOR.cast()?;
        }

        // Set minima tick dari connected minima tick
        self.minima_tick = self.data.connected_minima_tick;

        // Kembalikan Ok jika berhasil
        Ok(())
    }
}

// Struct untuk menyimpan data liquidity saat ini selama liquidation
#[derive(Default)]
#[repr(C, packed)]
#[zero_copy]
pub struct CurrentLiquidity {
    // Sisa debt yang perlu dilunasi
    pub debt_remaining: u128, // Debt remaining to liquidate
    // Debt saat ini yang dapat dilunasi sebelum mencapai checkpoint berikutnya
    pub debt: u128,           // Current liquidatable debt before reaching next check point
    // Collateral yang dihitung dari debt & ratio saat ini
    pub col: u128,            // Calculate using debt & ratioCurrent
    // Total debt yang sudah dilunasi sampai sekarang
    pub total_debt_liq: u128, // Total debt liquidated till now
    // Total collateral yang sudah dilunasi sampai sekarang
    pub total_col_liq: u128,  // Total collateral liquidated till now
    // Tick saat ini yang akan dilunasi
    pub tick: i32,            // Current tick to liquidate
    // Ratio saat ini untuk liquidation
    pub ratio: u128,          // Current ratio to liquidate
    // Status tick saat ini (1 = perfect tick, 2 = liquidated tick)
    pub tick_status: u8, // if 1 then it's a perfect tick, if 2 that means it's a liquidated tick
    // Reference tick untuk liquidation
    pub ref_tick: i32,   // ref tick to liquidate
    // Ratio pada reference tick
    pub ref_ratio: u128, // ratio at ref tick
    // Status reference tick (1 = perfect tick, 2 = liquidated tick, 3 = liquidation threshold)
    pub ref_tick_status: u8, // if 1 then it's a perfect tick, if 2 that means it's a liquidated tick, if 3 that means it's a liquidation threshold
}

// Implementasi method untuk struct CurrentLiquidity
impl CurrentLiquidity {
    // Fungsi untuk memeriksa apakah tick saat ini adalah perfect tick
    pub fn is_perfect_tick(&self) -> bool {
        // Mengembalikan true jika tick_status sama dengan 1
        self.tick_status == 1
    }

    // Fungsi untuk memeriksa apakah tick saat ini adalah liquidated tick
    pub fn is_liquidated_tick(&self) -> bool {
        // Mengembalikan true jika tick_status sama dengan 2
        self.tick_status == 2
    }

    // Fungsi untuk memeriksa apakah reference tick adalah perfect tick
    pub fn is_ref_tick_perfect(&self) -> bool {
        // Mengembalikan true jika ref_tick_status sama dengan 1
        self.ref_tick_status == 1
    }

    // Fungsi untuk memeriksa apakah reference tick adalah liquidation threshold
    pub fn is_ref_tick_liquidation_threshold(&self) -> bool {
        // Mengembalikan true jika ref_tick_status sama dengan 3
        self.ref_tick_status == 3
    }

    // Fungsi untuk memeriksa apakah reference tick adalah liquidated tick
    pub fn is_ref_tick_liquidated(&self) -> bool {
        // Mengembalikan true jika ref_tick_status sama dengan 2
        self.ref_tick_status == 2
    }

    // Fungsi private untuk menghitung normal debt liquidated
    fn get_normal_debt_liq(&self, borrow_ex_price: u128) -> Result<u128> {
        // Hitung debt dengan mengalikan total_debt_liq dengan borrow_ex_price dan membagi dengan EXCHANGE_PRICES_PRECISION
        Ok(self
            // Ambil total debt yang dilunasi
            .total_debt_liq
            // Kalikan dengan borrow exchange price
            .safe_mul(borrow_ex_price)?
            // Bagi dengan EXCHANGE_PRICES_PRECISION dengan pembulatan ke atas
            .safe_div_ceil(EXCHANGE_PRICES_PRECISION)?)
    }

    // Fungsi private untuk menghitung normal collateral liquidated
    fn get_normal_col_liq(&self, supply_ex_price: u128) -> Result<u128> {
        // Hitung collateral dengan mengalikan total_col_liq dengan supply_ex_price dan membagi dengan EXCHANGE_PRICES_PRECISION
        Ok(self
            // Ambil total collateral yang dilunasi
            .total_col_liq
            // Kalikan dengan supply exchange price
            .safe_mul(supply_ex_price)?
            // Bagi dengan EXCHANGE_PRICES_PRECISION
            .safe_div(EXCHANGE_PRICES_PRECISION)?)
    }

    // Fungsi untuk mendapatkan jumlah aktual yang dilunasi
    pub fn get_actual_amounts(
        &self,
        // Harga exchange untuk borrow token
        borrow_ex_price: u128,
        // Harga exchange untuk supply token
        supply_ex_price: u128,
        // Jumlah debt yang diminta untuk dilunasi
        debt_amount: u128,
        // ID vault untuk logging
        vault_id: u16,
    ) -> Result<(u128, u128)> {
        // Hitung actual debt amount dari total debt yang dilunasi
        let mut actual_debt_amt = self.get_normal_debt_liq(borrow_ex_price)?;
        // Hitung actual collateral amount dari total collateral yang dilunasi
        let mut actual_col_amt = self.get_normal_col_liq(supply_ex_price)?;

        // Cek apakah actual debt amount lebih besar dari debt amount yang diminta
        if actual_debt_amt > debt_amount {
            // Hanya revert jika perbedaannya sangat besar (> MAX_LIQUIDATION_ROUNDING_DIFF)
            // Untuk perbedaan kecil, sesuaikan secara proporsional untuk mempertahankan aliran liquidation
            // Hitung perbedaan antara actual dan requested
            let diff = actual_debt_amt.safe_sub(debt_amount)?;

            // Cek apakah perbedaan melebihi batas maksimal
            if diff > MAX_LIQUIDATION_ROUNDING_DIFF {
                // Emit event untuk mencatat perbedaan rounding yang besar
                emit!(LogLiquidationRoundingDiff {
                    // ID vault
                    vault_id,
                    // Actual debt amount
                    actual_debt_amt: actual_debt_amt.cast()?,
                    // Requested debt amount
                    debt_amount: debt_amount.cast()?,
                    // Perbedaan
                    diff: diff.cast()?,
                });

                // Kembalikan error jika perbedaan terlalu besar
                return Err(error!(ErrorCodes::VaultInvalidLiquidation));
            }

            // Sesuaikan collateral amount secara proporsional
            actual_col_amt = actual_col_amt
                // Kalikan dengan debt amount yang diminta
                .safe_mul(debt_amount)?
                // Bagi dengan actual debt amount
                .safe_div(actual_debt_amt)?;

            // Set actual debt amount ke debt amount yang diminta
            actual_debt_amt = debt_amount;
        }

        // Cek apakah actual debt amount adalah 0
        if actual_debt_amt == 0 {
            // Kembalikan error jika actual debt amount adalah 0
            return Err(error!(ErrorCodes::VaultInvalidLiquidation));
        }

        // Kembalikan tuple (actual_debt_amt, actual_col_amt)
        Ok((actual_debt_amt, actual_col_amt))
    }

    // Fungsi private untuk mengurangi debt saat ini
    fn reduce_debt(&mut self, debt_liquidated: u128) -> Result<()> {
        // Kurangi debt dengan debt yang dilunasi
        self.debt = self.debt.safe_sub(debt_liquidated)?;
        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengurangi sisa debt yang perlu dilunasi
    pub fn reduce_debt_remaining(&mut self, debt_liquidated: u128) -> Result<()> {
        // Kurangi debt_remaining dengan debt yang dilunasi
        self.debt_remaining = self.debt_remaining.safe_sub(debt_liquidated)?;
        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi private untuk mengurangi collateral saat ini
    fn reduce_col(&mut self, col_liquidated: u128) -> Result<()> {
        // Kurangi collateral dengan collateral yang dilunasi
        self.col = self.col.safe_sub(col_liquidated)?;
        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi private untuk menambah total debt yang dilunasi
    fn increase_total_debt_liq(&mut self, debt_liquidated: u128) -> Result<()> {
        // Tambah total_debt_liq dengan debt yang dilunasi
        self.total_debt_liq = self.total_debt_liq.safe_add(debt_liquidated)?;
        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi private untuk menambah total collateral yang dilunasi
    fn increase_total_col_liq(&mut self, col_liquidated: u128) -> Result<()> {
        // Tambah total_col_liq dengan collateral yang dilunasi
        self.total_col_liq = self.total_col_liq.safe_add(col_liquidated)?;
        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengupdate total debt dan collateral yang dilunasi
    pub fn update_totals(&mut self, debt_liquidated: u128, col_liquidated: u128) -> Result<()> {
        // Kurangi collateral saat ini
        self.reduce_col(col_liquidated)?;
        // Tambah total collateral yang dilunasi
        self.increase_total_col_liq(col_liquidated)?;
        // Tambah total debt yang dilunasi
        self.increase_total_debt_liq(debt_liquidated)?;
        // Kurangi debt saat ini
        self.reduce_debt(debt_liquidated)?;

        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk menghitung debt factor baru
    pub fn get_debt_factor(&self, debt_liquidated: u128) -> Result<u128> {
        // Formula: debtFactor = debtFactor * (liquidatableDebt - debtLiquidated) / liquidatableDebt
        // -> debtFactor * leftOverDebt / liquidatableDebt

        // Hitung debt factor baru
        let debt_factor = TWO_POWER_64
            // Kalikan TWO_POWER_64 dengan sisa debt
            .safe_mul(self.debt.safe_sub(debt_liquidated)?.cast()?)?
            // Bagi dengan total debt
            .safe_div(self.debt.cast()?)?;

        // Kembalikan debt factor
        Ok(debt_factor)
    }

    // Fungsi untuk memeriksa apakah reference tick partials aman untuk tick saat ini
    pub fn check_is_ref_partials_safe_for_tick(
        &self,
        // Partials yang sudah ada di reference tick
        existing_partials: u128,
        // Partials baru untuk tick saat ini
        partials: u128,
    ) -> Result<()> {
        // Cek apakah existing partials > 0 dan >= partials
        if existing_partials > 0 && existing_partials >= partials {
            // Jika refTick adalah liquidated tick dan memiliki partials maka periksa
            // bahwa current liquidation tick's partial tidak boleh kurang dari last liquidation refTick

            // Tidak yakin apakah ini mungkin terjadi tapi menambah checks untuk menghindarinya sepenuhnya
            // Jika revert di sini maka liquidation berikutnya di block berikutnya seharusnya berjalan baik
            // Kembalikan error jika partials tidak aman
            return Err(error!(ErrorCodes::VaultLiquidationReverts));
        }

        // Kembalikan Ok jika aman
        Ok(())
    }

    // Fungsi untuk menghitung final ratio setelah liquidation
    pub fn get_final_ratio(&self, col_liquidated: u128, debt_liquidated: u128) -> Result<u128> {
        // Hitung final ratio dengan formula: (debt - debt_liquidated) * ZERO_TICK_SCALED_RATIO / (col - col_liquidated)
        let final_ratio: u128 = self
            // Kurangi debt dengan debt yang dilunasi
            .debt
            .safe_sub(debt_liquidated)?
            // Kalikan dengan ZERO_TICK_SCALED_RATIO
            .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)?
            // Bagi dengan collateral yang dikurangi collateral yang dilunasi
            .safe_div(self.col.safe_sub(col_liquidated)?)?;

        // Kembalikan final ratio
        Ok(final_ratio)
    }

    // Fungsi untuk mengupdate iterasi berikutnya dengan reference tick
    pub fn update_next_iterations_with_ref(&mut self) {
        // Set tick ke reference tick
        self.tick = self.ref_tick;
        // Set tick_status ke reference tick status
        self.tick_status = self.ref_tick_status;
        // Set ratio ke reference ratio
        self.ratio = self.ref_ratio;
    }

    // Fungsi untuk menghitung debt dari ratios
    pub fn get_debt_from_ratios(&self) -> Result<u128> {
        // Hitung debt dengan formula: ref_ratio * debt / ratio
        Ok(self.ref_ratio.safe_mul(self.debt)?.safe_div(self.ratio)?)
    }

    // Fungsi untuk menghitung collateral dari ratios
    pub fn get_col_from_ratios(&self, col_per_debt: u128) -> Result<u128> {
        // Dalam u128, ini akan berisiko overflow, gunakan u256 untuk aman meski col_per_debt dan ref_ratio
        // berbanding terbalik satu sama lain dan ini seharusnya tidak perlu
        // col_per_debt dapat mencapai 4.62e25 pada oracle precision 1e15
        // ratio dapat mencapai 13002088133096036565414295

        // Hitung collateral dengan safe_multiply_divide
        Ok(safe_multiply_divide(
            // Kalikan col_per_debt
            col_per_debt,
            // Dengan ref_ratio
            self.ref_ratio,
            // Bagi dengan ZERO_TICK_SCALED_RATIO
            TickMath::ZERO_TICK_SCALED_RATIO,
        )?)
    }

    // Fungsi untuk menghitung debt yang dilunasi
    pub fn get_debt_liquidated(&self, col_per_debt: u128) -> Result<u128> {
        // Hitung numerator
        // Hitung debt dari ratios
        let numerator = self
            // Kurangi debt dengan debt dari ratios
            .debt
            .safe_sub(self.get_debt_from_ratios()?)?
            // Kalikan dengan 10^RATE_OUTPUT_DECIMALS
            .safe_mul(10u128.pow(RATE_OUTPUT_DECIMALS))?;

        // Hitung denominator
        // Hitung 10^RATE_OUTPUT_DECIMALS
        let denominator = 10u128
            .pow(RATE_OUTPUT_DECIMALS)
            // Kurangi dengan collateral dari ratios
            .safe_sub(self.get_col_from_ratios(col_per_debt)?)?;

        // Hitung debt yang dilunasi dengan membagi numerator dengan denominator
        let debt_liquidated = numerator.safe_div(denominator)?;

        // Kembalikan debt yang dilunasi
        Ok(debt_liquidated)
    }
}

// Struct untuk menyimpan variabel memory tick selama liquidation
#[derive(Default)]
#[repr(C, packed)]
#[zero_copy]
pub struct TickMemoryVars {
    // Tick saat ini
    pub tick: i32,
    // Partials dari tick saat ini
    pub partials: u128,
}

// Implementasi method untuk struct TickMemoryVars
impl TickMemoryVars {
    // Fungsi untuk mengatur partials dengan validasi
    pub fn set_partials(&mut self, partials: u128) -> Result<()> {
        // Cek apakah partials adalah 0
        if partials == 0 {
            // Jika 0, set ke 1
            self.partials = 1;
        } else if partials >= X30 {
            // Jika >= X30, set ke X30 - 1
            self.partials = X30 - 1;
        } else {
            // Jika di antara, set ke partials
            self.partials = partials;
        }

        // Kembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengatur tick
    pub fn set_tick(&mut self, tick: i32) {
        // Set tick dengan nilai yang diberikan
        self.tick = tick;
    }
}

// Struct untuk parameter inisialisasi vault config
#[derive(Default, AnchorSerialize, AnchorDeserialize, Clone)]
pub struct InitVaultConfigParams {
    // Magnifier untuk supply rate (10000 = 100%, -10000 = -100%)
    pub supply_rate_magnifier: i16, // 10000 = 100%, -10000 = -100%
    // Magnifier untuk borrow rate (10000 = 100%, -10000 = -100%)
    pub borrow_rate_magnifier: i16, // 10000 = 100%, -10000 = -100%
    // Faktor collateral untuk menentukan maksimal borrow
    pub collateral_factor: u16,
    // Threshold untuk liquidation
    pub liquidation_threshold: u16,
    // Batas maksimal untuk liquidation
    pub liquidation_max_limit: u16,
    // Gap untuk withdrawal
    pub withdraw_gap: u16,
    // Penalty untuk liquidation
    pub liquidation_penalty: u16,
    // Fee untuk borrow
    pub borrow_fee: u16,
    // Alamat rebalancer
    pub rebalancer: Pubkey,
    // Alamat liquidity program
    pub liquidity_program: Pubkey,
    // Alamat oracle program
    pub oracle_program: Pubkey,
}

// Struct untuk parameter update core settings vault config
#[derive(Default, AnchorSerialize, AnchorDeserialize, Clone)]
pub struct UpdateCoreSettingsParams {
    // Magnifier untuk supply rate (10000 = 100%, -10000 = -100%)
    pub supply_rate_magnifier: i16, // 10000 = 100%, -10000 = -100%
    // Magnifier untuk borrow rate (10000 = 100%, -10000 = -100%)
    pub borrow_rate_magnifier: i16, // 10000 = 100%, -10000 = -100%
    // Faktor collateral untuk menentukan maksimal borrow
    pub collateral_factor: u16,
    // Threshold untuk liquidation
    pub liquidation_threshold: u16,
    // Batas maksimal untuk liquidation
    pub liquidation_max_limit: u16,
    // Gap untuk withdrawal
    pub withdraw_gap: u16,
    // Penalty untuk liquidation
    pub liquidation_penalty: u16,
    // Fee untuk borrow
    pub borrow_fee: u16,
}
