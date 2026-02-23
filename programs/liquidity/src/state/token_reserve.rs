use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::ErrorCodes;
use crate::events::LogUpdateExchangePrices;
use crate::state::RateModel;

use library::math::{casting::*, safe_math::*, u256::safe_multiply_divide};

/// Token configuration and exchange prices
// Macro untuk mendefinisikan struct sebagai Anchor account dengan zero-copy deserialization
#[account(zero_copy)]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Macro untuk mengatur memory layout struct (C-compatible dan packed)
#[repr(C, packed)]
// Struct untuk menyimpan konfigurasi token dan harga exchange
pub struct TokenReserve {
    // Token mint address: it holds token related information like token name, symbol, decimals, etc.
    // Alamat pubkey dari mint token yang reserve ini kelola
    pub mint: Pubkey,
    // Token vault account:  it holds user related information of token
    // Alamat pubkey dari vault token yang menyimpan token-token user
    pub vault: Pubkey,

    // borrow rate (in 1e2: 100% = 10_000; 1% = 100 -> max value 65_535)
    // Suku bunga borrow saat ini dalam format 1e2
    pub borrow_rate: u16,
    // fee on interest (in 1e2: 100% = 10_000; 1% = 100 -> max value 65_535). configurable.
    // Biaya yang dikenakan pada bunga peminjam dalam format 1e2 (dapat dikonfigurasi)
    pub fee_on_interest: u16,
    // last stored utilization (in 1e2: 100% = 10_000; 1% = 100 -> max value 65_535)
    // Utilization terakhir yang disimpan dalam format 1e2
    pub last_utilization: u16,
    // last update timestamp, updated to u64
    // Timestamp Unix terakhir kali harga exchange diupdate
    pub last_update_timestamp: u64,
    // supply exchange price (1e12 -> max value 18_446_744_073_709_551_615)
    // Harga exchange supply dalam format 1e12 (untuk konversi raw ke normal)
    pub supply_exchange_price: u64,
    // borrow exchange price (1e12 -> max value 18_446_744_073_709_551_615)
    // Harga exchange borrow dalam format 1e12 (untuk konversi raw ke normal)
    pub borrow_exchange_price: u64,

    // _configs2
    // max allowed utilization (in 1e2: 100% = 10_000; 1% = 100 -> max value 65_535). configurable.
    // Utilization maksimal yang diizinkan dalam format 1e2 (dapat dikonfigurasi)
    pub max_utilization: u16,

    // _totalAmounts
    // total supply with interest
    // Total supply dalam mode dengan bunga (raw amount)
    pub total_supply_with_interest: u64,
    // total supply interest free
    // Total supply dalam mode tanpa bunga (normal amount)
    pub total_supply_interest_free: u64,
    // total borrow with interest
    // Total borrow dalam mode dengan bunga (raw amount)
    pub total_borrow_with_interest: u64,
    // total borrow interest free
    // Total borrow dalam mode tanpa bunga (normal amount)
    pub total_borrow_interest_free: u64,
    // total claim amount
    // Total jumlah token yang dapat di-claim oleh user
    pub total_claim_amount: u64,

    // The following variables are used by the liquidity layer to track which protocol is calling operate
    // Since deposits happen before the Operate CPI call, we need flag variables to track when someone has sent tokens to the liquidity layer
    // interacting protocol
    // Alamat pubkey dari protocol yang sedang berinteraksi dengan liquidity pool
    pub interacting_protocol: Pubkey,
    // interaction timestamp
    // Timestamp Unix saat protocol melakukan interaksi (pre_operate)
    pub interacting_timestamp: u64,
    // Balance vault saat pre_operate dipanggil untuk verifikasi transfer
    pub interacting_balance: u64,
}

// Konstanta untuk presisi output rate dalam perhitungan exchange price (10^17)
pub const EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS: u128 = 10u128.pow(17);

// Implementasi method untuk struct TokenReserve
impl TokenReserve {
    // Fungsi untuk menginisialisasi token reserve dengan mint dan vault
    pub fn init(&mut self, mint: Pubkey, vault: Pubkey) -> Result<()> {
        // Mengatur mint token yang reserve ini kelola
        self.mint = mint;
        // Mengatur vault token yang menyimpan token-token user
        self.vault = vault;
        // Mengatur timestamp terakhir update ke waktu saat ini
        self.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;

        // Mengambil harga exchange default (1e12)
        let default_exchange_price: u64 = EXCHANGE_PRICES_PRECISION.cast()?;
        // Mengatur harga exchange supply ke default
        self.supply_exchange_price = default_exchange_price;
        // Mengatur harga exchange borrow ke default
        self.borrow_exchange_price = default_exchange_price;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk menambahkan jumlah claim amount
    pub fn add_claim_amount(&mut self, amount: u64) -> Result<()> {
        // Menambahkan amount ke total_claim_amount dengan safe addition
        self.total_claim_amount = self.total_claim_amount.safe_add(amount)?;
        // Mengembalikan Ok jika penambahan berhasil
        Ok(())
    }

    // Fungsi untuk mengurangi jumlah claim amount
    pub fn reduce_claim_amount(&mut self, amount: u64) -> Result<()> {
        // Mengurangi amount dari total_claim_amount dengan safe subtraction
        self.total_claim_amount = self.total_claim_amount.safe_sub(amount)?;
        // Mengembalikan Ok jika pengurangan berhasil
        Ok(())
    }

    // Fungsi helper untuk menghitung rasio antara with_interest dan interest_free
    fn get_with_interest_vs_free_ratio(
        &self,
        // Jumlah dengan bunga
        with_interest: u128,
        // Jumlah tanpa bunga
        interest_free: u128,
    ) -> Result<u128> {
        // Menghitung rasio berdasarkan perbandingan with_interest dan interest_free
        let ratio: u128 = if with_interest > interest_free {
            // ratio with interest being larger
            // Jika with_interest lebih besar, hitung rasio interest_free / with_interest
            interest_free
                // Mengalikan dengan FOUR_DECIMALS untuk presisi
                .safe_mul(FOUR_DECIMALS)?
                // Membagi dengan with_interest
                .safe_div(with_interest)?
        } else if with_interest < interest_free {
            // ratio with interest free being larger
            // Jika interest_free lebih besar, hitung rasio with_interest / interest_free
            with_interest
                // Mengalikan dengan FOUR_DECIMALS untuk presisi
                .safe_mul(FOUR_DECIMALS)?
                // Membagi dengan interest_free
                .safe_div(interest_free)?
        } else {
            // amounts match exactly
            // Jika kedua jumlah sama
            if with_interest > 0 {
                // amounts are not 0 -> set ratio to 1
                // Jika tidak 0, set rasio ke 1 (FOUR_DECIMALS)
                FOUR_DECIMALS
            } else {
                // if total = 0
                // Jika total 0, set rasio ke 0
                0
            }
        };

        // Mengembalikan rasio yang sudah dihitung
        Ok(ratio)
    }

    // Fungsi untuk mendapatkan supply ratio
    fn get_supply_ratio(&self) -> Result<u128> {
        // Menghitung rasio supply dengan membandingkan with_interest dan interest_free
        let supply_ratio: u128 = self.get_with_interest_vs_free_ratio(
            // Mengambil total supply dengan bunga
            self.get_total_supply_with_interest()?,
            // Mengambil total supply tanpa bunga
            self.get_total_supply_interest_free()?,
        )?;

        // Mengembalikan supply ratio yang sudah dihitung
        Ok(supply_ratio)
    }

    // Fungsi untuk mendapatkan borrow ratio
    fn get_borrow_ratio(&self) -> Result<u128> {
        // Menghitung rasio borrow dengan membandingkan with_interest dan interest_free
        let borrow_ratio: u128 = self.get_with_interest_vs_free_ratio(
            // Mengambil total borrow dengan bunga
            self.get_total_borrow_with_interest()?,
            // Mengambil total borrow tanpa bunga
            self.get_total_borrow_interest_free()?,
        )?;

        // Mengembalikan borrow ratio yang sudah dihitung
        Ok(borrow_ratio)
    }

    // Fungsi untuk mengupdate harga exchange berdasarkan waktu yang telah berlalu
    pub fn update_exchange_price(&mut self) -> Result<(u128, u128)> {
        // calculate the new exchange prices based on earned interest
        // Menghitung harga exchange supply dan borrow yang baru
        let (supply_exchange_price_, borrow_exchange_price_) = self.calculate_exchange_prices()?;

        // Mengatur harga exchange supply yang baru
        self.supply_exchange_price = supply_exchange_price_.cast()?;
        // Mengatur harga exchange borrow yang baru
        self.borrow_exchange_price = borrow_exchange_price_.cast()?;
        // Mengatur timestamp terakhir update ke waktu saat ini
        self.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;

        // Emit event untuk mencatat update harga exchange
        emit!(LogUpdateExchangePrices {
            // Mint token yang harga exchange-nya diupdate
            token: self.mint,
            // Harga exchange supply yang baru
            supply_exchange_price: supply_exchange_price_,
            // Harga exchange borrow yang baru
            borrow_exchange_price: borrow_exchange_price_,
            // Borrow rate saat ini
            borrow_rate: self.borrow_rate,
            // Utilization saat ini
            utilization: self.last_utilization,
        });

        // Mengembalikan harga exchange supply dan borrow yang baru
        Ok((supply_exchange_price_, borrow_exchange_price_))
    }

    // Fungsi untuk mendapatkan balance interaksi dalam format u128
    pub fn get_interacting_balance(&self) -> Result<u128> {
        // Mengkonversi interacting_balance dari u64 ke u128 dan mengembalikannya
        Ok(self.interacting_balance.cast()?)
    }

    // Fungsi untuk mereset state interaksi setelah operasi selesai
    pub fn reset_interacting_state(&mut self) -> Result<()> {
        // Mereset balance interaksi ke 0
        self.interacting_balance = 0;
        // Mereset protocol yang berinteraksi ke default pubkey
        self.interacting_protocol = Pubkey::default();
        // Mereset timestamp interaksi ke 0
        self.interacting_timestamp = 0;
        // Mengembalikan Ok jika reset berhasil
        Ok(())
    }

    // Fungsi untuk mengatur total supply dengan bunga yang baru
    pub fn set_new_total_supply_with_interest(
        &mut self,
        // Jumlah perubahan supply dengan bunga (positif untuk supply, negatif untuk withdraw)
        new_supply_interest_raw: i128,
    ) -> Result<()> {
        // Menghitung total supply dengan bunga yang baru
        let new_supply_interest_raw: u128 =
            self.get_new_total_supply_interest_raw(new_supply_interest_raw)?;

        // Mengatur total supply dengan bunga ke nilai yang baru
        self.set_total_supply_with_interest(new_supply_interest_raw)?;

        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk menghitung total supply dengan bunga yang baru
    pub fn get_new_total_supply_interest_raw(&self, new_supply_interest_raw: i128) -> Result<u128> {
        // Mengambil total supply dengan bunga saat ini
        let mut current_supply_raw_interest = self.get_total_supply_with_interest()?;

        // Memeriksa apakah ada penambahan supply (positif)
        if new_supply_interest_raw > 0 {
            // Menambahkan jumlah supply ke total
            current_supply_raw_interest =
                current_supply_raw_interest.safe_add(new_supply_interest_raw.cast()?)?;
        } else {
            // Mengurangi jumlah withdraw dari total (menggunakan saturating_sub untuk menghindari underflow)
            current_supply_raw_interest =
                current_supply_raw_interest.saturating_sub(new_supply_interest_raw.abs().cast()?);

            // withdraw amount is > total supply -> withdraw total supply down to 0
            // Note no risk here as if the user withdraws more than supplied it would revert already
            // earlier. Total amounts can end up < sum of user amounts because of rounding
        }

        // Mengembalikan total supply dengan bunga yang baru
        Ok(current_supply_raw_interest)
    }

    // Fungsi untuk mendapatkan total supply dengan bunga dalam format u128
    pub fn get_total_supply_with_interest(&self) -> Result<u128> {
        // Mengkonversi total_supply_with_interest dari u64 ke u128 dan mengembalikannya
        Ok(self.total_supply_with_interest.cast()?)
    }

    // Fungsi untuk mengatur total supply dengan bunga
    pub fn set_total_supply_with_interest(&mut self, value: u128) -> Result<()> {
        // Mengkonversi value dari u128 ke u64 dan menyimpannya
        self.total_supply_with_interest = value.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi helper untuk menghitung supply dengan bunga dalam format normal dengan ceiling
    fn get_supply_with_interest_normal_ceil(&self, supply_exchange_price: u128) -> Result<u128> {
        // @dev Only gets used in cal_revenue
        // Menghitung total supply dengan bunga dalam format normal dengan ceiling division
        Ok(self
            // Mengambil total supply dengan bunga
            .get_total_supply_with_interest()?
            // Mengalikan dengan harga exchange supply
            .safe_mul(supply_exchange_price)?
            // Membagi dengan EXCHANGE_PRICES_PRECISION dengan ceiling (round up)
            .safe_div_ceil(EXCHANGE_PRICES_PRECISION)?)
    }

    // Fungsi untuk mengatur total supply tanpa bunga yang baru
    pub fn set_new_total_supply_interest_free(
        &mut self,
        // Jumlah perubahan supply tanpa bunga (positif untuk supply, negatif untuk withdraw)
        new_supply_interest_free: i128,
    ) -> Result<()> {
        // Menghitung total supply tanpa bunga yang baru
        let new_supply_interest_free =
            self.get_new_total_supply_interest_free(new_supply_interest_free)?;

        // Mengatur total supply tanpa bunga ke nilai yang baru
        self.set_total_supply_interest_free(new_supply_interest_free)?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk menghitung total supply tanpa bunga yang baru
    pub fn get_new_total_supply_interest_free(
        &self,
        // Jumlah perubahan supply tanpa bunga (positif untuk supply, negatif untuk withdraw)
        new_supply_interest_free: i128,
    ) -> Result<u128> {
        // Mengambil total supply tanpa bunga saat ini
        let mut current_supply_interest_free = self.get_total_supply_interest_free()?;

        // supply or withdraw interest free -> normal amount
        // Memeriksa apakah ada penambahan supply (positif)
        if new_supply_interest_free > 0 {
            // Menambahkan jumlah supply ke total
            current_supply_interest_free =
                current_supply_interest_free.safe_add(new_supply_interest_free.cast()?)?;
        } else {
            // Mengurangi jumlah withdraw dari total (menggunakan saturating_sub untuk menghindari underflow)
            current_supply_interest_free =
                current_supply_interest_free.saturating_sub(new_supply_interest_free.abs().cast()?);
            // withdraw amount is > total supply -> withdraw total supply down to 0
            // Note no risk here as if the user withdraws more than supplied it would revert already
            // earlier. Total amounts can end up < sum of user amounts because of rounding
        }

        // Memeriksa apakah total supply tanpa bunga melebihi batas maksimal
        if current_supply_interest_free > MAX_TOKEN_AMOUNT_CAP {
            // Mengembalikan error jika melebihi batas
            return Err(ErrorCodes::ValueOverflowTotalSupply.into());
        }

        // Mengembalikan total supply tanpa bunga yang baru
        Ok(current_supply_interest_free)
    }

    // Fungsi untuk mendapatkan total supply tanpa bunga dalam format u128
    pub fn get_total_supply_interest_free(&self) -> Result<u128> {
        // Mengkonversi total_supply_interest_free dari u64 ke u128 dan mengembalikannya
        Ok(self.total_supply_interest_free.cast()?)
    }

    // Fungsi untuk mengatur total supply tanpa bunga
    pub fn set_total_supply_interest_free(&mut self, value: u128) -> Result<()> {
        // Mengkonversi value dari u128 ke u64 dan menyimpannya
        self.total_supply_interest_free = value.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mengatur total borrow dengan bunga yang baru
    pub fn set_new_total_borrow_with_interest(
        &mut self,
        // Jumlah perubahan borrow dengan bunga (positif untuk borrow, negatif untuk payback)
        new_borrow_interest_raw: i128,
    ) -> Result<()> {
        // Menghitung total borrow dengan bunga yang baru
        let new_borrow_interest_raw: u128 =
            self.get_new_total_borrow_interest_raw(new_borrow_interest_raw)?;

        // Mengatur total borrow dengan bunga ke nilai yang baru
        self.set_total_borrow_with_interest(new_borrow_interest_raw)?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk menghitung total borrow dengan bunga yang baru
    pub fn get_new_total_borrow_interest_raw(&self, new_borrow_interest_raw: i128) -> Result<u128> {
        // Mengambil total borrow dengan bunga saat ini
        let mut current_borrow_raw_interest = self.get_total_borrow_with_interest()?;

        // Memeriksa apakah ada penambahan borrow (positif)
        if new_borrow_interest_raw > 0 {
            // Menambahkan jumlah borrow ke total
            current_borrow_raw_interest =
                current_borrow_raw_interest.safe_add(new_borrow_interest_raw.cast()?)?;
        } else {
            // Mengurangi jumlah payback dari total (menggunakan saturating_sub untuk menghindari underflow)
            current_borrow_raw_interest =
                current_borrow_raw_interest.saturating_sub(new_borrow_interest_raw.abs().cast()?);

            // payback amount is > total borrow -> payback total borrow down to 0
        }

        // Mengembalikan total borrow dengan bunga yang baru
        Ok(current_borrow_raw_interest)
    }

    // Fungsi helper untuk menghitung borrow dengan bunga dalam format normal
    fn get_borrow_with_interest_normal(&self, borrow_exchange_price: u128) -> Result<u128> {
        // Menghitung total borrow dengan bunga dalam format normal
        Ok(self
            // Mengambil total borrow dengan bunga
            .get_total_borrow_with_interest()?
            // Mengalikan dengan harga exchange borrow
            .safe_mul(borrow_exchange_price)?
            // Membagi dengan EXCHANGE_PRICES_PRECISION
            .safe_div(EXCHANGE_PRICES_PRECISION)?)
    }

    // Fungsi untuk mendapatkan total borrow dengan bunga dalam format u128
    pub fn get_total_borrow_with_interest(&self) -> Result<u128> {
        // Mengkonversi total_borrow_with_interest dari u64 ke u128 dan mengembalikannya
        Ok(self.total_borrow_with_interest.cast()?)
    }

    // Fungsi untuk mengatur total borrow dengan bunga
    pub fn set_total_borrow_with_interest(&mut self, value: u128) -> Result<()> {
        // Mengkonversi value dari u128 ke u64 dan menyimpannya
        self.total_borrow_with_interest = value.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mengatur total borrow tanpa bunga yang baru
    pub fn set_new_total_borrow_interest_free(
        &mut self,
        // Jumlah perubahan borrow tanpa bunga (positif untuk borrow, negatif untuk payback)
        new_borrow_interest_free: i128,
    ) -> Result<()> {
        // Menghitung total borrow tanpa bunga yang baru
        let new_borrow_interest_free =
            self.get_new_total_borrow_interest_free(new_borrow_interest_free)?;

        // Mengatur total borrow tanpa bunga ke nilai yang baru
        self.set_total_borrow_interest_free(new_borrow_interest_free)?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk menghitung total borrow tanpa bunga yang baru
    pub fn get_new_total_borrow_interest_free(
        &self,
        // Jumlah perubahan borrow tanpa bunga (positif untuk borrow, negatif untuk payback)
        new_borrow_interest_free: i128,
    ) -> Result<u128> {
        // Mengambil total borrow tanpa bunga saat ini
        let mut current_borrow_interest_free = self.get_total_borrow_interest_free()?;

        // borrow or payback interest free -> normal amount
        // Memeriksa apakah ada penambahan borrow (positif)
        if new_borrow_interest_free > 0 {
            // Menambahkan jumlah borrow ke total
            current_borrow_interest_free =
                current_borrow_interest_free.safe_add(new_borrow_interest_free.cast()?)?;
        } else {
            // Mengurangi jumlah payback dari total (menggunakan saturating_sub untuk menghindari underflow)
            current_borrow_interest_free =
                current_borrow_interest_free.saturating_sub(new_borrow_interest_free.abs().cast()?);

            // payback amount is > total borrow -> payback total borrow down to 0
        }

        // Memeriksa apakah total borrow tanpa bunga melebihi batas maksimal
        if current_borrow_interest_free > MAX_TOKEN_AMOUNT_CAP {
            // Mengembalikan error jika melebihi batas
            return Err(ErrorCodes::ValueOverflowTotalBorrow.into());
        }

        // Mengembalikan total borrow tanpa bunga yang baru
        Ok(current_borrow_interest_free)
    }

    // Fungsi untuk mendapatkan total borrow tanpa bunga dalam format u128
    pub fn get_total_borrow_interest_free(&self) -> Result<u128> {
        // Mengkonversi total_borrow_interest_free dari u64 ke u128 dan mengembalikannya
        Ok(self.total_borrow_interest_free.cast()?)
    }

    // Fungsi untuk mengatur total borrow tanpa bunga
    pub fn set_total_borrow_interest_free(&mut self, value: u128) -> Result<()> {
        // Mengkonversi value dari u128 ke u64 dan menyimpannya
        self.total_borrow_interest_free = value.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mengupdate harga exchange dan borrow rate berdasarkan rate model
    pub fn update_exchange_prices_and_rates<'info>(
        &mut self,
        // Rate model yang digunakan untuk menghitung borrow rate
        rate_model: &RateModel,
    ) -> Result<(u128, u128)> {
        // Calculate the new exchange prices based on earned interest
        // Menghitung harga exchange supply dan borrow yang baru
        let (supply_exchange_price, borrow_exchange_price) = self.calculate_exchange_prices()?;

        // Calculate utilization: totalBorrow / totalSupply
        // If no supply, utilization must be 0 (avoid division by 0)
        // Menghitung utilization berdasarkan harga exchange yang baru
        let utilization: u16 =
            self.calc_utilization(supply_exchange_price, borrow_exchange_price, None, None)?;

        // Calculate updated borrow rate from utilization
        // Menghitung borrow rate baru berdasarkan utilization
        let borrow_rate: u16 = rate_model.calc_borrow_rate_from_utilization(utilization.cast()?)?;

        // Mengatur harga exchange supply yang baru
        self.supply_exchange_price = supply_exchange_price.cast()?;
        // Mengatur harga exchange borrow yang baru
        self.borrow_exchange_price = borrow_exchange_price.cast()?;
        // Mengatur utilization terakhir yang dihitung
        self.last_utilization = utilization;
        // Mengatur borrow rate yang baru
        self.borrow_rate = borrow_rate;

        // Mengatur timestamp terakhir update ke waktu saat ini
        self.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;

        // Emit event untuk mencatat update harga exchange dan borrow rate
        emit!(LogUpdateExchangePrices {
            // Mint token yang harga exchange-nya diupdate
            token: self.mint,
            // Harga exchange supply yang baru
            supply_exchange_price: supply_exchange_price,
            // Harga exchange borrow yang baru
            borrow_exchange_price: borrow_exchange_price,
            // Borrow rate yang baru
            borrow_rate: borrow_rate,
            // Utilization yang baru
            utilization: utilization,
        });

        // Mengembalikan harga exchange supply dan borrow yang baru
        Ok((supply_exchange_price, borrow_exchange_price))
    }

// Fungsi untuk menghitung harga exchange supply dan borrow berdasarkan bunga yang diperoleh
    pub fn calculate_exchange_prices(&self) -> Result<(u128, u128)> {
        // Mengkonversi supply_exchange_price dari u64 ke u128
        let mut supply_exchange_price: u128 = self.supply_exchange_price.cast()?;
        // Mengkonversi borrow_exchange_price dari u64 ke u128
        let mut borrow_exchange_price: u128 = self.borrow_exchange_price.cast()?;

        // Memeriksa apakah supply_exchange_price atau borrow_exchange_price adalah 0
        if supply_exchange_price == 0 || borrow_exchange_price == 0 {
            // Mengembalikan error jika harga exchange adalah 0
            return Err(ErrorCodes::ExchangePriceZero.into());
        }

        // Mengkonversi borrow_rate dari u16 ke u128
        let borrow_rate: u128 = self.borrow_rate.cast()?;

        // Mengambil timestamp Unix saat ini dari blockchain
        let timestamp: u128 = Clock::get()?.unix_timestamp.cast()?; // current block timestamp
        // Mengkonversi last_update_timestamp dari u64 ke u128
        let last_update_timestamp: u128 = self.last_update_timestamp.cast()?;

        // last timestamp can not be > current timestamp
        // Menghitung jumlah detik yang telah berlalu sejak update terakhir
        let seconds_since_last_update: u128 = timestamp.safe_sub(last_update_timestamp)?;

        // Memeriksa apakah tidak ada waktu yang berlalu, borrow rate 0, atau tidak ada borrow dengan interest
        if seconds_since_last_update == 0
            || borrow_rate == 0
            || self.total_borrow_with_interest == 0
        {
            // if no time passed, borrow rate is 0, or no raw borrowings: no exchange price update needed
            // Mengembalikan harga exchange tanpa perubahan jika tidak perlu update
            return Ok((supply_exchange_price, borrow_exchange_price));
        }

        // calculate new borrow exchange price.
        // formula borrowExchangePriceIncrease: previous price * borrow rate * secondsSinceLastUpdate_.
        // Menghitung peningkatan harga exchange borrow berdasarkan formula
        borrow_exchange_price = borrow_exchange_price.safe_add(
            // Mengalikan harga exchange borrow dengan borrow rate
            borrow_exchange_price
                .safe_mul(borrow_rate)?
                // Mengalikan dengan jumlah detik yang telah berlalu
                .safe_mul(seconds_since_last_update)?
                // Membagi dengan (detik per tahun * FOUR_DECIMALS) dengan ceiling
                .safe_div_ceil(SECONDS_PER_YEAR.safe_mul(FOUR_DECIMALS)?)?,
        )?;

        // FOR SUPPLY EXCHANGE PRICE:
        // all yield paid by borrowers (in mode with interest) goes to suppliers in mode with interest.
        // formula: previous price * supply rate * secondsSinceLastUpdate_.
        // where supply rate = (borrow rate  - revenueFee%) * ratioSupplyYield. And
        // ratioSupplyYield = utilization * supplyRatio * borrowRatio
        //
        // Example:
        // supplyRawInterest is 80, supplyInterestFree is 20. totalSupply is 100. BorrowedRawInterest is 50.
        // BorrowInterestFree is 10. TotalBorrow is 60. borrow rate 40%, revenueFee 10%.
        // yield is 10 (so half a year must have passed).
        // supplyRawInterest must become worth 89. totalSupply must become 109. BorrowedRawInterest must become 60.
        // borrowInterestFree must still be 10. supplyInterestFree still 20. totalBorrow 70.
        // supplyExchangePrice would have to go from 1 to 1,125 (+ 0.125). borrowExchangePrice from 1 to 1,2 (+0.2).
        // utilization is 60%. supplyRatio = 20 / 80 = 25% (only 80% of lenders receiving yield).
        // borrowRatio = 10 / 50 = 20% (only 83,333% of borrowers paying yield):
        // x of borrowers paying yield = 100% - (20 / (100 + 20)) = 100% - 16.6666666% = 83,333%.
        // ratioSupplyYield = 60% * 83,33333% * (100% + 25%) = 62,5%
        // supplyRate = (40% * (100% - 10%)) * 62,5% = 36% * 62,5% = 22.5%
        // increase in supplyExchangePrice, assuming 100 as previous price.
        // 100 * 22,5% * 1/2 (half a year) = 0,1125.
        // cross-check supplyRawInterest worth = 80 * 1.1125 = 89. totalSupply worth = 89 + 20.

        // -------------- 1. calculate ratioSupplyYield --------------------------------
        // step1: utilization * supplyRatio (or actually part of lenders receiving yield)

        // Memeriksa apakah total supply dengan interest adalah 0
        if self.total_supply_with_interest == 0 {
            // if no raw supply: no exchange price update needed
            // Mengembalikan harga exchange tanpa perubahan jika tidak ada supply dengan interest
            return Ok((supply_exchange_price, borrow_exchange_price));
        }

        // Mengambil supply ratio dari method get_supply_ratio
        let supply_ratio = self.get_supply_ratio()?;

        // this ratio_supply_yield doesn't contain the borrow_ratio part
        // Menghitung ratio_supply_yield berdasarkan perbandingan supply dengan interest dan tanpa interest
        let mut ratio_supply_yield: u128 =
            // Memeriksa apakah supply dengan interest lebih kecil dari supply tanpa interest
            if self.total_supply_with_interest < self.total_supply_interest_free {
                // ratio is supplyWithInterest / supplyInterestFree (supplyInterestFree is bigger)

                // Memeriksa apakah supply_ratio adalah 0
                if supply_ratio == 0 {
                    // @dev if supply_ratio == 0 and supply interest free > with interest then
                    // no one is earning interest or total_supply is 0, so no exchange price update needed.
                    // this covers the case where supply with interest exists but it is tiny compared to interest free supply.

                    // Mengembalikan harga exchange tanpa perubahan jika supply_ratio adalah 0
                    return Ok((supply_exchange_price, borrow_exchange_price));
                }

                // Menghitung supply_ratio yang diinversi dengan presisi EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
                let supply_ratio: u128 = EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
                    // Mengalikan dengan FOUR_DECIMALS
                    .safe_mul(FOUR_DECIMALS)?
                    // Membagi dengan supply_ratio asli
                    .safe_div(supply_ratio)?;

                // Note: case where temp_ == 0 (only supplyInterestFree, no yield) already covered by early return
                // in the if statement a little above.

                // based on above example but supplyRawInterest is 20, supplyInterestFree is 80. no fee.
                // supplyRawInterest must become worth 30. totalSupply must become 110.
                // supplyExchangePrice would have to go from 1 to 1,5. borrowExchangePrice from 1 to 1,2.
                // so ratioSupplyYield must come out as 2.5 (250%).
                // supplyRatio would be (20 * 10_000 / 80) = 2500. but must be inverted.

                // Mengkonversi last_utilization dari u16 ke u128
                let utilization: u128 = self.last_utilization.cast()?;

                // Menghitung ratio_supply_yield dengan mengalikan utilization dengan (EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS + supply_ratio)
                utilization
                    // Mengalikan dengan (EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS + supply_ratio)
                    .safe_mul(EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS.safe_add(supply_ratio)?)?
                    // Membagi dengan FOUR_DECIMALS
                    .safe_div(FOUR_DECIMALS)?
            } else {
                // Mengkonversi last_utilization dari u16 ke u128
                let utilization: u128 = self.last_utilization.cast()?;

                // when with interest = 1e10 and interest free = 100, then ratio is 100 * 1e4 / 1e10 = 0
                // when only with interest exists, then also ratio is 0
                // so allowing the supply_ratio 0 case here is fine.

                // if ratio == 0 then only supplyWithInterest => full yield. ratio is already 0
                // e.g. 5_000 * 10_000 + (20 * 10_000 / 80) / 10_000 = 5000 * 12500 / 10000 = 6250 (=62.5%).
                // 1e17 * utilization * (100% + supplyRatio) / 100%
                // Menghitung ratio_supply_yield dengan formula untuk kasus supply dengan interest >= supply tanpa interest
                utilization
                    // Mengalikan dengan EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
                    .safe_mul(EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS)?
                    // Mengalikan dengan (FOUR_DECIMALS + supply_ratio)
                    .safe_mul(FOUR_DECIMALS.safe_add(supply_ratio)?)?
                    // Membagi dengan (FOUR_DECIMALS * FOUR_DECIMALS)
                    .safe_div(FOUR_DECIMALS.safe_mul(FOUR_DECIMALS)?)?
            };

        // Mengambil borrow ratio dari method get_borrow_ratio
        let borrow_ratio = self.get_borrow_ratio()?;

        // Menghitung borrow_ratio yang sudah disesuaikan berdasarkan perbandingan borrow dengan interest dan tanpa interest
        let borrow_ratio = if self.total_borrow_with_interest < self.total_borrow_interest_free {
            // ratio is borrowWithInterest / borrowInterestFree (borrowInterestFree is bigger)
            // borrowRatio_ => x of total borrowers paying yield. scale to 1e17.

            // Note: case where borrowRatio_ == 0 (only borrowInterestFree, no yield) already covered
            // at the beginning of the method by early return if `borrowRatio_ == 1`.

            // based on above example but borrowRawInterest is 10, borrowInterestFree is 50. no fee. borrowRatio = 20%.
            // so only 16.66% of borrowers are paying yield. so the 100% - part of the formula is not needed.
            // x of borrowers paying yield = (borrowRatio / (100 + borrowRatio)) = 16.6666666%
            // borrowRatio_ => x of total borrowers paying yield. scale to 1e17.
            // Menghitung borrow_ratio dengan formula untuk kasus borrow dengan interest < borrow tanpa interest
            let _borrow_ratio: u128 = (borrow_ratio)
                // Mengalikan dengan EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
                .safe_mul(EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS)?
                // Membagi dengan (FOUR_DECIMALS + borrow_ratio)
                .safe_div(FOUR_DECIMALS.safe_add(borrow_ratio)?)?;

            // max value here for borrowRatio_ is (1e31 / (1e4 + 1e4))= 5e26 (= 50% of borrowers paying yield).
            // Mengembalikan _borrow_ratio yang sudah dihitung
            _borrow_ratio
        } else {
            // ratio is borrowInterestFree / borrowWithInterest (borrowWithInterest is bigger)
            // borrowRatio_ => x of total borrowers paying yield. scale to 1e17.

            // x of borrowers paying yield = 100% - (borrowRatio / (100 + borrowRatio)) = 100% - 16.6666666% = 83,333%.
            // Menghitung borrow_ratio dengan formula untuk kasus borrow dengan interest >= borrow tanpa interest
            let _borrow_ratio: u128 = EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS.safe_sub(
                // Menghitung (borrow_ratio / (FOUR_DECIMALS + borrow_ratio)) * EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
                borrow_ratio
                    // Mengalikan dengan EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
                    .safe_mul(EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS)?
                    // Membagi dengan (FOUR_DECIMALS + borrow_ratio)
                    .safe_div(FOUR_DECIMALS.safe_add(borrow_ratio)?)?,
            )?;
            // borrowRatio can never be > 100%. so max subtraction can be 100% - 100% / 200%.
            // or if borrowRatio_ is 0 -> 100% - 0. or if borrowRatio_ is 1 -> 100% - 1 / 101.
            // max value here for borrowRatio_ is 1e17 - 0 = 1e17 (= 100% of borrowers paying yield).

            // Mengembalikan _borrow_ratio yang sudah dihitung
            _borrow_ratio
        };

        // Menghitung ratio_supply_yield akhir dengan mengalikan dengan borrow_ratio dan melakukan pembagian
        ratio_supply_yield = safe_multiply_divide(
            // Mengalikan ratio_supply_yield dengan borrow_ratio
            ratio_supply_yield,
            // Dengan borrow_ratio
            borrow_ratio,
            // Dibagi dengan EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
            EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS,
        )?
        // Mengalikan dengan FOUR_DECIMALS
        .safe_mul(FOUR_DECIMALS)?
        // Membagi dengan EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS
        .safe_div(EXCHANGE_PRICE_RATE_OUTPUT_DECIMALS)?;

        // 2. calculate supply rate
        // supply rate (borrow rate  - revenueFee%) * ratioSupplyYield.
        // division part is done in next step to increase precision. (divided by 2x FOUR_DECIMALS, fee + borrowRate)
        // Note that all calculation divisions for supplyExchangePrice are rounded down.
        // Note supply rate can be bigger than the borrowRate, e.g. if there are only few lenders with interest
        // but more suppliers not earning interest.
        // Menghitung supply_rate dengan formula: borrow_rate * ratio_supply_yield * (FOUR_DECIMALS - fee_on_interest)
        let supply_rate: u128 = borrow_rate
            // Mengalikan dengan ratio_supply_yield
            .safe_mul(ratio_supply_yield)?
            // Mengalikan dengan (FOUR_DECIMALS - fee_on_interest)
            .safe_mul(FOUR_DECIMALS.safe_sub(self.fee_on_interest.cast()?)?)?;
        // fee can not be > 100%. max possible = 65535 * ~1.64e8 * 1e4 =~1.074774e17.

        // 3. calculate increase in supply exchange price
        // Menghitung peningkatan harga exchange supply berdasarkan formula
        supply_exchange_price = supply_exchange_price.safe_add(
            // Mengalikan harga exchange supply dengan supply_rate
            supply_exchange_price
                .safe_mul(supply_rate)?
                // Mengalikan dengan jumlah detik yang telah berlalu
                .safe_mul(seconds_since_last_update)?
                // Membagi dengan (detik per tahun * FOUR_DECIMALS)
                .safe_div(SECONDS_PER_YEAR.safe_mul(FOUR_DECIMALS)?)?
                // Membagi dengan (FOUR_DECIMALS * FOUR_DECIMALS)
                .safe_div(FOUR_DECIMALS.safe_mul(FOUR_DECIMALS)?)?,
        )?;

        // Mengembalikan harga exchange supply dan borrow yang sudah diupdate
        Ok((supply_exchange_price, borrow_exchange_price))
    }

    // Gets the total supply by combining interest free and interest-bearing supply
    // Fungsi untuk mendapatkan total supply dengan menggabungkan supply tanpa interest dan dengan interest
    pub fn get_total_supply_ceil(&self, supply_exchange_price: u128) -> Result<u128> {
        // Extract interest free supply
        // Mengambil total supply tanpa interest
        let supply_interest_free: u128 = self.get_total_supply_interest_free()?;

        // Convert raw interest-bearing supply to normalized amount
        // Mengkonversi supply dengan interest dari raw ke normal dengan ceiling
        let normalized_interest_supply: u128 =
            self.get_supply_with_interest_normal_ceil(supply_exchange_price)?;

        // Total supply = interest_free + normalized_interest_supply
        // Mengembalikan total supply dengan menambahkan supply tanpa interest dan dengan interest
        Ok(supply_interest_free.safe_add(normalized_interest_supply)?)
    }

    // Gets the total borrow by combining interest free and interest-bearing borrow
    // Fungsi untuk mendapatkan total borrow dengan menggabungkan borrow tanpa interest dan dengan interest
    pub fn get_total_borrow(&self, borrow_exchange_price: u128) -> Result<u128> {
        // Extract interest free borrow
        // Mengambil total borrow tanpa interest
        let borrow_interest_free: u128 = self.get_total_borrow_interest_free()?;

        // Convert raw interest-bearing borrow to normalized amount
        // Mengkonversi borrow dengan interest dari raw ke normal
        let normalized_interest_borrow: u128 =
            self.get_borrow_with_interest_normal(borrow_exchange_price)?;

        // Total borrow = interest_free + normalized_interest_borrow
        // Mengembalikan total borrow dengan menambahkan borrow tanpa interest dan dengan interest
        Ok(borrow_interest_free.safe_add(normalized_interest_borrow)?)
    }

    /// Check if scaled amounts exceed maximum token cap
    /// Used to prevent overflow when calculating utilization for supply or borrow operations
    // Fungsi untuk memeriksa apakah jumlah yang diskalakan melebihi batas maksimal token
    fn check_scaled_amount_overflow(
        &self,
        // Jumlah perubahan opsional (positif atau negatif)
        amount: Option<i128>,
        // Jumlah interest yang sudah diskalakan
        interest_amount: u128,
        // Jumlah total yang sudah diskalakan
        scaled_amount: u128,
        // Flag untuk menentukan apakah ini supply atau borrow
        is_supply: bool,
    ) -> Result<()> {
        // Memeriksa apakah amount ada dan positif
        if let Some(amt) = amount {
            // Memeriksa apakah amount positif dan jumlah interest atau scaled amount melebihi batas
            if amt > 0
                && (interest_amount > MAX_TOKEN_AMOUNT_CAP * EXCHANGE_PRICES_PRECISION
                    || scaled_amount > MAX_TOKEN_AMOUNT_CAP * EXCHANGE_PRICES_PRECISION)
            {
                // Mengembalikan error yang sesuai berdasarkan is_supply flag
                return Err(if is_supply {
                    // Mengembalikan error untuk supply overflow
                    ErrorCodes::ValueOverflowTotalSupply.into()
                } else {
                    // Mengembalikan error untuk borrow overflow
                    ErrorCodes::ValueOverflowTotalBorrow.into()
                });
            }
        }
        // Mengembalikan Ok jika tidak ada overflow
        Ok(())
    }

    /// Calculates utilization over scaled borrow and supply values
    // Fungsi untuk menghitung utilization berdasarkan nilai supply dan borrow yang diskalakan
    pub fn calc_utilization(
        &self,
        // Harga exchange supply
        supply_exchange_price: u128,
        // Harga exchange borrow
        borrow_exchange_price: u128,
        // Jumlah perubahan supply opsional
        supply_amount: Option<i128>,
        // Jumlah perubahan borrow opsional
        borrow_amount: Option<i128>,
    ) -> Result<u16> {
        // Mengambil total supply tanpa interest
        let supply_interest_free: u128 = self.get_total_supply_interest_free()?;
        // Mengambil total supply dengan interest
        let supply_with_interest: u128 = self.get_total_supply_with_interest()?;
        // Mengambil total borrow tanpa interest
        let borrow_interest_free: u128 = self.get_total_borrow_interest_free()?;
        // Mengambil total borrow dengan interest
        let borrow_with_interest: u128 = self.get_total_borrow_with_interest()?;

        // Scale interest-free amounts by EXCHANGE_PRICES_PRECISION to match the precision of interest-bearing amounts
        // Menskalakan supply tanpa interest dengan EXCHANGE_PRICES_PRECISION
        let interest_free_supply = supply_interest_free.safe_mul(EXCHANGE_PRICES_PRECISION)?;
        // Menskalakan borrow tanpa interest dengan EXCHANGE_PRICES_PRECISION
        let interest_free_borrow = borrow_interest_free.safe_mul(EXCHANGE_PRICES_PRECISION)?;

        // Menskalakan supply dengan interest dengan harga exchange supply
        let interest_supply = supply_with_interest.safe_mul(supply_exchange_price)?;
        // Menskalakan borrow dengan interest dengan harga exchange borrow
        let interest_borrow = borrow_with_interest.safe_mul(borrow_exchange_price)?;

        // Combine to get total scaled amounts
        // Menggabungkan supply dengan interest dan tanpa interest untuk mendapatkan total supply yang diskalakan
        let total_scaled_supply = interest_supply.safe_add(interest_free_supply)?;
        // Menggabungkan borrow dengan interest dan tanpa interest untuk mendapatkan total borrow yang diskalakan
        let total_scaled_borrow = interest_borrow.safe_add(interest_free_borrow)?;

        // If no supply, utilization must be 0 (avoid division by 0)
        // Memeriksa apakah total supply yang diskalakan adalah 0
        if total_scaled_supply == 0 {
            // Mengembalikan utilization 0 jika tidak ada supply
            return Ok(0);
        }

        // Check for overflow on both supply and borrow scaled amounts
        // Memeriksa apakah ada overflow pada supply yang diskalakan
        self.check_scaled_amount_overflow(
            // Meneruskan supply_amount
            supply_amount,
            // Meneruskan interest_supply
            interest_supply,
            // Meneruskan total_scaled_supply
            total_scaled_supply,
            // Flag true untuk supply
            true,
        )?;

        // Memeriksa apakah ada overflow pada borrow yang diskalakan
        self.check_scaled_amount_overflow(
            // Meneruskan borrow_amount
            borrow_amount,
            // Meneruskan interest_borrow
            interest_borrow,
            // Meneruskan total_scaled_borrow
            total_scaled_borrow,
            // Flag false untuk borrow
            false,
        )?;

        // utilization = scaled_borrow * FOUR_DECIMALS / total_scaled_supply
        // Menghitung utilization dengan membagi total borrow yang diskalakan dengan total supply yang diskalakan
        let utilization = total_scaled_borrow
            // Mengalikan dengan FOUR_DECIMALS untuk presisi
            .safe_mul(FOUR_DECIMALS)?
            // Membagi dengan total supply yang diskalakan
            .safe_div(total_scaled_supply)?;

        // Mengkonversi utilization dari u128 ke u16 dan mengembalikannya
        Ok(utilization.cast()?)
    }

    // Fungsi untuk menghitung revenue yang dapat dikumpulkan dari token reserve
    pub fn calc_revenue(&self, liquidity_token_balance: u128) -> Result<u128> {
        // Calculate the new exchange prices based on earned interest
        // Menghitung harga exchange supply dan borrow yang baru berdasarkan bunga yang diperoleh
        let (supply_exchange_price, borrow_exchange_price) = self.calculate_exchange_prices()?;

        // Get total supply and borrow amounts
        // Mengambil total supply dengan ceiling division
        let total_supply: u128 = self.get_total_supply_ceil(supply_exchange_price)?;

        // Memeriksa apakah total supply lebih besar dari 0
        if total_supply > 0 {
            // Available revenue: balanceOf(token) + totalBorrowings - totalLendings
            // Mengambil total borrow
            let total_borrow: u128 = self.get_total_borrow(borrow_exchange_price)?;

            // Ensure there is no possible case because of rounding etc. where this would revert
            // Menghitung revenue amount dengan formula: balance + total_borrow - total_claim_amount
            let revenue_amount: u128 = liquidity_token_balance
                // Menambahkan total borrow
                .safe_add(total_borrow)?
                // Mengurangi total claim amount (karena claim amount masih ada di vault, bukan revenue)
                .saturating_sub(self.total_claim_amount.cast()?); // Since claim amount is still in the vault, but that is not revenue

            // @dev no safe_sub here, because we need 0 as result if total_supply >= revenue_amount
            // Mengembalikan revenue dengan mengurangi total supply dari revenue_amount
            Ok(revenue_amount.saturating_sub(total_supply))
        } else {
            // If supply is 0, then rest of balance can be withdrawn as revenue so that no amounts get stuck
            // Jika supply adalah 0, mengembalikan balance dikurangi total claim amount sebagai revenue
            Ok(liquidity_token_balance.saturating_sub(self.total_claim_amount.cast()?))
            // Since claim amount is still in the vault, but that is not revenue
        }
    }
}
