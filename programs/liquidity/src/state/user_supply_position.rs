use anchor_lang::prelude::*;
use std::ops::Neg;

use crate::constants::*;
use crate::errors::*;

use library::math::{casting::*, safe_math::*};

// Enum untuk status user supply position
pub enum UserSupplyPositionStatus {
    // Status aktif (user dapat melakukan supply/withdraw)
    Active,
    // Status pause (user tidak dapat melakukan operasi)
    Paused,
    // Status belum dikonfigurasi (config belum diatur)
    NotSet,
}

/// User supply position
// Macro untuk mendefinisikan struct sebagai Anchor account dengan zero-copy deserialization
#[account(zero_copy)]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Macro untuk mengatur memory layout struct (C-compatible dan packed)
#[repr(C, packed)]
// Struct untuk menyimpan posisi supply user per token
pub struct UserSupplyPosition {
    // Alamat pubkey dari protocol yang memiliki supply position ini
    pub protocol: Pubkey, // Protocol public key
    // Alamat pubkey dari mint token yang di-supply
    pub mint: Pubkey,     // Token mint public key

    // Flag mode supply (0 = tanpa bunga, 1 = dengan bunga)
    pub with_interest: u8,          // Mode flag, 0 = false, 1 = true
    // Jumlah supply user saat ini (normal atau raw tergantung mode)
    pub amount: u64,                // user supply amount (normal or raw depends on with_interest)
    // Withdrawal limit sebelumnya yang disimpan (normal atau raw tergantung mode)
    pub withdrawal_limit: u128, // previous user withdrawal limit (normal or raw depends on with_interest)
    // Timestamp Unix terakhir kali withdrawal limit diupdate
    pub last_update: u64,       // last triggered process timestamp
    // Persentase ekspansi withdrawal limit (dalam 1e2: 100% = 10_000; 1% = 100)
    pub expand_pct: u16, //expand withdrawal limit percentage (in 1e2: 100% = 10_000; 1% = 100 -> max value 65_535).
    // Durasi ekspansi withdrawal limit dalam detik (maksimal ~49710 hari)
    pub expand_duration: u64, // withdrawal limit expand duration in seconds.(Max value 4_294_967_295; ~11_93_046 hours, ~49710 days)
    // Base withdrawal limit: di bawah ini user dapat withdraw 100% (normal atau raw tergantung mode)
    pub base_withdrawal_limit: u64, // base withdrawal limit: below this, 100% withdrawals can be done (normal or raw depends on with_interest)
    // Status pause (0 = aktif, 1 = pause, 2 = belum dikonfigurasi)
    pub status: u8, // Pause status, 0 = false, 1 = true, if status = 2, then config yet to be set
}

// Implementasi method untuk struct UserSupplyPosition
impl UserSupplyPosition {
    // Fungsi untuk menginisialisasi user supply position dengan protocol dan mint
    pub fn init(&mut self, protocol: Pubkey, mint: Pubkey) -> Result<()> {
        // Mengatur protocol yang memiliki supply position ini
        self.protocol = protocol;
        // Mengatur mint token yang di-supply
        self.mint = mint;
        // Mengatur timestamp terakhir update ke waktu saat ini
        self.last_update = Clock::get()?.unix_timestamp.cast()?;
        // Mengatur status menjadi NotSet (belum dikonfigurasi)
        self.status = UserSupplyPositionStatus::NotSet as u8;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk memeriksa apakah konfigurasi belum diatur
    pub fn configs_not_set(&self) -> bool {
        // Mengembalikan true jika status adalah NotSet
        self.status == UserSupplyPositionStatus::NotSet as u8
    }

    // Fungsi untuk memeriksa apakah user supply position aktif
    pub fn is_active(&self) -> bool {
        // Mengembalikan true jika status adalah Active
        self.status == UserSupplyPositionStatus::Active as u8
    }

    // Fungsi untuk mengatur status menjadi aktif
    pub fn set_status_as_active(&mut self) -> Result<()> {
        // Mengatur status menjadi Active
        self.status = UserSupplyPositionStatus::Active as u8;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk memeriksa apakah mode supply adalah dengan bunga
    pub fn with_interest(&self) -> bool {
        // Mengembalikan true jika with_interest adalah 1
        self.with_interest == 1
    }

    // Fungsi untuk mengatur mode supply (0 = tanpa bunga, 1 = dengan bunga)
    pub fn set_interest_mode(&mut self, mode: u8) -> Result<()> {
        // Mengatur mode supply dengan nilai yang diberikan
        self.with_interest = mode;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mendapatkan withdrawal limit dalam format u128
    pub fn get_withdrawal_limit(&self) -> Result<u128> {
        // Mengembalikan withdrawal_limit yang sudah ada
        Ok(self.withdrawal_limit)
    }

    // Fungsi untuk mengatur withdrawal limit yang baru
    pub fn set_withdrawal_limit(&mut self, new_withdrawal_limit: u128) -> Result<()> {
        // Memeriksa apakah new_withdrawal_limit melebihi nilai maksimal u64
        if new_withdrawal_limit > u64::MAX as u128 {
            // Mengembalikan error jika melebihi batas
            return Err(ErrorCodes::ValueOverflow.into());
        }
        // Mengatur withdrawal_limit dengan nilai yang baru
        self.withdrawal_limit = new_withdrawal_limit;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mendapatkan base withdrawal limit dalam format u128
    pub fn get_base_withdrawal_limit(&self) -> Result<u128> {
        // Mengkonversi base_withdrawal_limit dari u64 ke u128 dan mengembalikannya
        Ok(self.base_withdrawal_limit.cast()?)
    }

    // Fungsi untuk mengatur base withdrawal limit yang baru
    pub fn set_base_withdrawal_limit(&mut self, new_base_withdrawal_limit: u128) -> Result<()> {
        // Mengkonversi new_base_withdrawal_limit dari u128 ke u64 dan menyimpannya
        self.base_withdrawal_limit = new_base_withdrawal_limit.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mengatur expand duration yang baru
    pub fn set_expand_duration(&mut self, new_expand_duration: u128) -> Result<()> {
        // Mengkonversi new_expand_duration dari u128 ke u64 dan menyimpannya
        self.expand_duration = new_expand_duration.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mengatur expand percentage yang baru
    pub fn set_expand_pct(&mut self, new_expand_pct: u128) -> Result<()> {
        // Mengkonversi new_expand_pct dari u128 ke u16 dan menyimpannya
        self.expand_pct = new_expand_pct.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mendapatkan jumlah supply dalam format u128
    pub fn get_amount(&self) -> Result<u128> {
        // Mengkonversi amount dari u64 ke u128 dan mengembalikannya
        Ok(self.amount.cast()?)
    }

    // Fungsi untuk mengatur jumlah supply yang baru
    pub fn set_amount(&mut self, new_amount: u128) -> Result<()> {
        // Mengkonversi new_amount dari u128 ke u64 dan menyimpannya
        self.amount = new_amount.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk menghitung withdrawal limit sebelum operasi dilakukan
    pub fn calc_withdrawal_limit_before_operate(&self) -> Result<(u128, u128)> {
        // Mengambil withdrawal limit sebelumnya yang disimpan
        let last_withdrawal_limit: u128 = self.get_withdrawal_limit()?;
        // Mengambil jumlah supply user saat ini
        let user_supply_position_amount: u128 = self.get_amount()?;

        // Memeriksa apakah last_withdrawal_limit adalah 0
        if last_withdrawal_limit == 0 {
            // Mengembalikan (0, user_supply_position_amount) jika withdrawal limit adalah 0
            return Ok((0, user_supply_position_amount));
        }

        // extract max withdrawable percent of user supply and
        // calculate maximum withdrawable amount expandPercentage of user supply at full expansion duration elapsed
        // e.g.: if 10% expandPercentage, meaning 10% is withdrawable after full expandDuration has elapsed.
        // Mengambil expand percentage dalam format 1e2
        let user_supply_expand_pct: u128 = self.expand_pct.cast()?;

        // userSupply_ needs to be at least 1e15 to overflow max limit of ~1e19 in u64 (no token in existence where this is possible).
        // Menghitung maksimal jumlah yang dapat di-withdraw berdasarkan expand percentage
        let max_withdrawable_amount: u128 = user_supply_position_amount
            // Mengalikan dengan expand percentage
            .safe_mul(user_supply_expand_pct)?
            // Membagi dengan FOUR_DECIMALS untuk mendapatkan nilai sebenarnya
            .safe_div(FOUR_DECIMALS)?;

        // Menghitung waktu yang telah berlalu sejak update terakhir dalam detik
        let time_since_last_update: u128 = (Clock::get()?.unix_timestamp)
            // Mengurangi dengan last_update timestamp
            .safe_sub(self.last_update.cast()?)?
            // Mengkonversi ke u128
            .cast()?;

        // calculate withdrawable amount of expandPercent that is elapsed of expandDuration.
        // e.g. if 60% of expandDuration has elapsed, then user should be able to withdraw 6% of user supply, down to 94%.
        // Note: no explicit check for this needed, it is covered by setting minWithdrawalLimit_ if needed.

        // Menghitung jumlah yang dapat di-withdraw berdasarkan waktu yang telah berlalu
        let withdrawal_amount: u128 = max_withdrawable_amount
            // Mengalikan dengan waktu yang telah berlalu
            .safe_mul(time_since_last_update)?
            // Membagi dengan expand_duration untuk mendapatkan withdrawal per detik
            .safe_div(self.expand_duration.cast()?)?;

        // Menghitung withdrawal limit saat ini dengan mengurangi jumlah yang dapat di-withdraw
        let mut current_withdrawal_limit: u128 =
            last_withdrawal_limit.saturating_sub(withdrawal_amount);

        // Menghitung minimum withdrawal amount (jumlah yang tidak dapat di-withdraw)
        let minimum_withdrawal_amount: u128 =
            user_supply_position_amount.safe_sub(max_withdrawable_amount)?;

        // Memeriksa apakah minimum withdrawal amount lebih besar dari current withdrawal limit
        if minimum_withdrawal_amount > current_withdrawal_limit {
            // Mengatur current_withdrawal_limit ke minimum_withdrawal_amount
            current_withdrawal_limit = minimum_withdrawal_amount;
        }

        // Mengembalikan current withdrawal limit dan user supply position amount
        Ok((current_withdrawal_limit, user_supply_position_amount))
    }

    // Fungsi untuk menghitung withdrawal limit setelah operasi dilakukan
    pub fn calc_withdrawal_limit_after_operate(
        &self,
        // Jumlah supply user setelah operasi
        user_supply_position_amount: u128,
        // Withdrawal limit sebelum operasi
        new_withdrawal_limit: u128,
    ) -> Result<u128> {
        // temp_ => base withdrawal limit. below this, maximum withdrawals are allowed
        // Mengambil base withdrawal limit
        let base_withdrawal_limit: u128 = self.get_base_withdrawal_limit()?;

        // if user supply is below base limit then max withdrawals are allowed
        // Memeriksa apakah user supply lebih kecil dari base limit
        if user_supply_position_amount < base_withdrawal_limit {
            // Mengembalikan 0 jika user supply lebih kecil dari base limit (withdrawal 100% diizinkan)
            return Ok(0);
        }

        // minimum withdrawal limit: userSupply - max withdrawable limit (userSupply * expandPercent))
        // userSupply_ needs to be at least 1e15 to overflow max limit of ~1e19 in u64 (no token in existence where this is possible).
        // subtraction can not underflow as maxWithdrawableLimit_ is a percentage amount (<=100%) of userSupply_
        // Menghitung minimum withdrawal limit berdasarkan expand percentage
        let minimum_withdrawal_limit: u128 = user_supply_position_amount.safe_sub(
            // Mengalikan user supply dengan expand percentage
            user_supply_position_amount
                .safe_mul(self.expand_pct.cast()?)?
                // Membagi dengan FOUR_DECIMALS untuk mendapatkan nilai sebenarnya
                .safe_div(FOUR_DECIMALS)?,
        )?;

        // Memeriksa apakah minimum withdrawal limit lebih besar dari new withdrawal limit
        if minimum_withdrawal_limit > new_withdrawal_limit {
            // Mengembalikan minimum_withdrawal_limit jika lebih besar
            return Ok(minimum_withdrawal_limit);
        }

        // Mengembalikan new_withdrawal_limit jika tidak ada kondisi di atas
        Ok(new_withdrawal_limit)
    }

    // Fungsi untuk melakukan operasi supply atau withdraw
    pub fn supply_or_withdraw(
        &mut self,
        // Jumlah supply (positif) atau withdraw (negatif)
        amount_: i128,
        // Harga exchange supply untuk konversi raw ke normal
        supply_exchange_price: u128,
    ) -> Result<(i128, i128)> {
        // Memeriksa apakah user supply position aktif
        if !self.is_active() {
            // Mengembalikan error jika user di-pause
            return Err(ErrorCodes::UserPaused.into());
        }

        // Menghitung withdrawal limit saat ini sebelum operasi
        let (current_withdrawal_limit, mut user_supply_position_amount) =
            self.calc_withdrawal_limit_before_operate()?;

        // Menginisialisasi variabel untuk menyimpan perubahan supply dengan bunga
        let mut new_supply_interest_raw: i128 = 0;
        // Menginisialisasi variabel untuk menyimpan perubahan supply tanpa bunga
        let mut new_supply_interest_free: i128 = 0;

        // Memeriksa apakah mode supply adalah dengan bunga
        if self.with_interest() {
            // Memeriksa apakah amount positif (supply)
            if amount_ > 0 {
                // convert amount from normal to raw (divide by exchange price) -> round down for deposit
                // Mengkonversi amount dari normal ke raw dengan floor (round down untuk deposit)
                new_supply_interest_raw = amount_
                    // Mengalikan dengan EXCHANGE_PRICES_PRECISION
                    .safe_mul(EXCHANGE_PRICES_PRECISION.cast()?)?
                    // Membagi dengan supply_exchange_price
                    .safe_div(supply_exchange_price.cast()?)?;

                // Menambahkan jumlah supply ke total supply user
                user_supply_position_amount =
                    user_supply_position_amount.safe_add(new_supply_interest_raw.cast()?)?;
            } else {
                // convert amount from normal to raw (divide by exchange price) -> round up for withdraw
                // Mengkonversi amount dari normal ke raw dengan ceiling (round up untuk withdraw)
                new_supply_interest_raw = amount_
                    // Mengambil nilai absolut dari amount
                    .abs()
                    // Mengalikan dengan EXCHANGE_PRICES_PRECISION
                    .safe_mul(EXCHANGE_PRICES_PRECISION.cast()?)?
                    // Membagi dengan supply_exchange_price dengan ceiling
                    .safe_div_ceil(supply_exchange_price.cast()?)?
                    // Mengubah tanda menjadi negatif
                    .neg();

                // Mengurangi jumlah withdraw dari total supply user
                user_supply_position_amount =
                    user_supply_position_amount.safe_sub(new_supply_interest_raw.abs().cast()?)?;
            }

            // Memeriksa apakah new_supply_interest_raw adalah 0
            if new_supply_interest_raw == 0 {
                // Mengembalikan error jika amount terlalu kecil
                return Err(ErrorCodes::OperateAmountsInsufficient.into());
            }
        } else {
            // Mode tanpa bunga
            // Mengatur new_supply_interest_free dengan amount yang diberikan
            new_supply_interest_free = amount_;
            // Memeriksa apakah new_supply_interest_free positif (supply)
            if new_supply_interest_free > 0 {
                // Menambahkan jumlah supply ke total supply user
                user_supply_position_amount =
                    user_supply_position_amount.safe_add(new_supply_interest_free.cast()?)?;
            } else {
                // if withdrawal is more than user's supply then rust will throw here
                // Mengurangi jumlah withdraw dari total supply user
                user_supply_position_amount =
                    user_supply_position_amount.safe_sub(new_supply_interest_free.abs().cast()?)?;
            }
        }

        // Memeriksa apakah amount negatif (withdraw) dan total supply lebih kecil dari withdrawal limit
        if amount_ < 0 && user_supply_position_amount < current_withdrawal_limit {
            // Mengembalikan error jika withdrawal limit tercapai
            return Err(ErrorCodes::WithdrawalLimitReached.into());
        }

        // Menghitung withdrawal limit yang baru untuk disimpan
        let new_withdrawal_limit = self.calc_withdrawal_limit_after_operate(
            // Meneruskan user supply position amount setelah operasi
            user_supply_position_amount,
            // Meneruskan current withdrawal limit
            current_withdrawal_limit,
        )?;

        // Mengatur jumlah supply yang baru
        self.set_amount(user_supply_position_amount)?;
        // Mengatur withdrawal limit yang baru
        self.set_withdrawal_limit(new_withdrawal_limit)?;
        // Mengatur timestamp terakhir update ke waktu saat ini
        self.last_update = Clock::get()?.unix_timestamp.cast()?;

        // Mengembalikan perubahan supply dengan dan tanpa bunga
        Ok((new_supply_interest_raw, new_supply_interest_free))
    }
}
