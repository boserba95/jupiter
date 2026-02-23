use anchor_lang::prelude::*;

use crate::constants::*;
use crate::errors::*;

use library::math::{casting::*, safe_math::*};

// Enum untuk status user borrow position
pub enum UserBorrowPositionStatus {
    // Status aktif (user dapat melakukan borrow/payback)
    Active,
    // Status pause (user tidak dapat melakukan operasi)
    Paused,
    // Status belum dikonfigurasi (config belum diatur)
    NotSet,
}

/// User borrow position
// Macro untuk mendefinisikan struct sebagai Anchor account dengan zero-copy deserialization
#[account(zero_copy)]
// Macro untuk derive InitSpace trait yang menghitung ukuran account secara otomatis
#[derive(InitSpace)]
// Macro untuk mengatur memory layout struct (C-compatible dan packed)
#[repr(C, packed)]
// Struct untuk menyimpan posisi borrow user per token
pub struct UserBorrowPosition {
    // Alamat pubkey dari protocol yang memiliki borrow position ini
    pub protocol: Pubkey, // Protocol public key
    // Alamat pubkey dari mint token yang di-borrow
    pub mint: Pubkey,     // Token mint public key

    // Previously packed in _userBorrowData
    // Flag mode borrow (0 = tanpa bunga, 1 = dengan bunga)
    pub with_interest: u8,      // Mode flag
    // Jumlah borrow user saat ini (normal atau raw tergantung mode)
    pub amount: u64,            // user borrow amount (normal or raw depends on with_interest)
    // Debt ceiling sebelumnya yang disimpan (normal atau raw tergantung mode)
    pub debt_ceiling: u64, // previous user debt ceiling (normal or raw depends on with_interest)
    // Timestamp Unix terakhir kali borrow limit diupdate
    pub last_update: u64,  // last triggered process timestamp
    // Persentase ekspansi debt ceiling (dalam 1e2: 100% = 10_000; 1% = 100)
    pub expand_pct: u16, //expand debt ceiling percentage (in 1e2: 100% = 10_000; 1% = 100 -> max value 65_535).
    // Durasi ekspansi debt ceiling dalam detik (maksimal ~49710 hari)
    pub expand_duration: u32, // debt ceiling expand duration in seconds.(Max value 4_294_967_295; ~11_93_046 hours, ~49710 days)
    // Base debt ceiling: di bawah ini tidak ada limit debt ceiling (normal atau raw tergantung mode)
    pub base_debt_ceiling: u64, // base debt ceiling: below this, there's no debt ceiling limits (normal or raw depends on with_interest)
    // Max debt ceiling: di atas ini user tidak dapat borrow (normal atau raw tergantung mode)
    pub max_debt_ceiling: u64, // base debt ceiling: below this, there's no debt ceiling limits (normal or raw depends on with_interest)
    // Status pause (0 = aktif, 1 = pause, 2 = belum dikonfigurasi)
    pub status: u8, // Pause status, 0 = false, 1 = true, if status = 2, then config yet to be set
}

// Implementasi method untuk struct UserBorrowPosition
impl UserBorrowPosition {
    // Fungsi untuk menginisialisasi user borrow position dengan protocol dan mint
    pub fn init(&mut self, protocol: Pubkey, mint: Pubkey) -> Result<()> {
        // Mengatur protocol yang memiliki borrow position ini
        self.protocol = protocol;
        // Mengatur mint token yang di-borrow
        self.mint = mint;
        // Mengatur timestamp terakhir update ke waktu saat ini
        self.last_update = Clock::get()?.unix_timestamp.cast()?;
        // Mengatur status menjadi NotSet (belum dikonfigurasi)
        self.status = UserBorrowPositionStatus::NotSet as u8;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk memeriksa apakah konfigurasi belum diatur
    pub fn configs_not_set(&self) -> bool {
        // Mengembalikan true jika status adalah NotSet
        self.status == UserBorrowPositionStatus::NotSet as u8
    }

    // Fungsi untuk memeriksa apakah user borrow position aktif
    pub fn is_active(&self) -> bool {
        // Mengembalikan true jika status adalah Active
        self.status == UserBorrowPositionStatus::Active as u8
    }

    // Fungsi untuk mengatur status menjadi aktif
    pub fn set_status_as_active(&mut self) -> Result<()> {
        // Mengatur status menjadi Active
        self.status = UserBorrowPositionStatus::Active as u8;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk memeriksa apakah mode borrow adalah dengan bunga
    pub fn with_interest(&self) -> bool {
        // Mengembalikan true jika with_interest adalah 1
        self.with_interest == 1
    }

    // Fungsi untuk mengatur mode borrow (0 = tanpa bunga, 1 = dengan bunga)
    pub fn set_interest_mode(&mut self, mode: u8) -> Result<()> {
        // Mengatur mode borrow dengan nilai yang diberikan
        self.with_interest = mode;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mendapatkan debt ceiling dalam format u128
    pub fn get_debt_ceiling(&self) -> Result<u128> {
        // Mengkonversi debt_ceiling dari u64 ke u128 dan mengembalikannya
        Ok(self.debt_ceiling.cast()?)
    }

    // Fungsi untuk mengatur debt ceiling yang baru
    pub fn set_debt_ceiling(&mut self, new_debt_ceiling: u128) -> Result<()> {
        // Mengkonversi new_debt_ceiling dari u128 ke u64 dan menyimpannya
        self.debt_ceiling = new_debt_ceiling.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mendapatkan base debt ceiling dalam format u128
    pub fn get_base_debt_ceiling(&self) -> Result<u128> {
        // Mengkonversi base_debt_ceiling dari u64 ke u128 dan mengembalikannya
        Ok(self.base_debt_ceiling.cast()?)
    }

    // Fungsi untuk mengatur base debt ceiling yang baru
    pub fn set_base_debt_ceiling(&mut self, new_base_debt_ceiling: u128) -> Result<()> {
        // Mengkonversi new_base_debt_ceiling dari u128 ke u64 dan menyimpannya
        self.base_debt_ceiling = new_base_debt_ceiling.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mengatur expand duration yang baru
    pub fn set_expand_duration(&mut self, new_expand_duration: u128) -> Result<()> {
        // Mengkonversi new_expand_duration dari u128 ke u32 dan menyimpannya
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

    // Fungsi untuk mendapatkan max debt ceiling dalam format u128
    pub fn get_max_debt_ceiling(&self) -> Result<u128> {
        // Mengkonversi max_debt_ceiling dari u64 ke u128 dan mengembalikannya
        Ok(self.max_debt_ceiling.cast()?)
    }

    // Fungsi untuk mengatur max debt ceiling yang baru
    pub fn set_max_debt_ceiling(&mut self, new_max_debt_ceiling: u128) -> Result<()> {
        // Mengkonversi new_max_debt_ceiling dari u128 ke u64 dan menyimpannya
        self.max_debt_ceiling = new_max_debt_ceiling.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk mendapatkan jumlah borrow dalam format u128
    pub fn get_amount(&self) -> Result<u128> {
        // Mengkonversi amount dari u64 ke u128 dan mengembalikannya
        Ok(self.amount.cast()?)
    }

    // Fungsi untuk mengatur jumlah borrow yang baru
    pub fn set_amount(&mut self, new_amount: u128) -> Result<()> {
        // Mengkonversi new_amount dari u128 ke u64 dan menyimpannya
        self.amount = new_amount.cast()?;
        // Mengembalikan Ok jika pengaturan berhasil
        Ok(())
    }

    // Fungsi untuk menghitung borrow limit sebelum operasi dilakukan
    pub fn calc_borrow_limit_before_operate(
        &self,
        // Jumlah borrow user saat ini
        user_borrow_position_amount: u128,
    ) -> Result<u128> {
        // @dev must support handling the case where timestamp is 0 (config is set but no interactions yet) -> base limit.
        // first tx where timestamp is 0 will enter `if (max_expanded_borrow_limit < base_borrow_limit)` because `user_borrow_position_amount` and thus
        // `max_expansion_limit` and thus `max_expanded_borrow_limit` is 0 and `baseBorrowLimit_` can not be 0.

        // Menghitung maksimal ekspansi limit berdasarkan jumlah borrow dan expand percentage
        // userBorrow_ needs to be at least 1e15 to overflow max limit of ~1e19 in u64
        let max_expansion_limit: u128 = user_borrow_position_amount
            // Mengalikan dengan expand_pct
            .safe_mul(self.expand_pct.cast()?)?
            // Membagi dengan FOUR_DECIMALS untuk mendapatkan nilai sebenarnya
            .safe_div(FOUR_DECIMALS)?;

        // Menghitung maksimal borrow limit yang dapat dicapai dengan ekspansi penuh
        // calculate max borrow limit: Max point limit can increase to since last interaction
        let max_expanded_borrow_limit: u128 =
            // Menambahkan jumlah borrow dengan maksimal ekspansi limit
            user_borrow_position_amount.safe_add(max_expansion_limit)?;

        // Mengambil base debt ceiling sebagai borrow limit dasar
        // Get base borrow limit
        let base_borrow_limit: u128 = self.get_base_debt_ceiling()?;

        // Memeriksa apakah maksimal ekspansi limit lebih kecil dari base limit
        // If max expanded limit is less than base limit, return base limit
        if max_expanded_borrow_limit < base_borrow_limit {
            // Mengembalikan base limit jika maksimal ekspansi lebih kecil
            return Ok(base_borrow_limit);
        }

        // Menghitung waktu yang telah berlalu sejak update terakhir dalam detik
        // time elapsed since last borrow limit was set (in seconds)
        let time_since_last_update: u128 = Clock::get()?
            // Mengambil timestamp Unix saat ini
            .unix_timestamp
            // Mengurangi dengan last_update timestamp
            .safe_sub(self.last_update.cast()?)?
            // Mengkonversi ke u128
            .cast()?;

        // Mengambil debt ceiling sebelumnya yang disimpan
        let previous_borrow_limit: u128 = self.get_debt_ceiling()?;

        // Menghitung borrow limit saat ini dengan mempertimbangkan ekspansi waktu
        // Calculate expanded borrowable amount + last set borrow limit
        // Calculate borrow limit expansion since last interaction
        let mut current_borrow_limit: u128 = max_expansion_limit
            // Mengalikan dengan waktu yang telah berlalu
            .safe_mul(time_since_last_update)?
            // Membagi dengan expand_duration untuk mendapatkan ekspansi per detik
            .safe_div(self.expand_duration.cast()?)?
            // Menambahkan dengan debt ceiling sebelumnya
            .safe_add(previous_borrow_limit)?;

        // Memeriksa apakah waktu yang berlalu lebih besar dari expand duration
        // If time elapsed is bigger than expand duration, new borrow limit would be > max expansion,
        // so set to max_expanded_borrow_limit in that case
        if current_borrow_limit > max_expanded_borrow_limit {
            // Mengatur current_borrow_limit ke maksimal ekspansi limit
            current_borrow_limit = max_expanded_borrow_limit;
        }

        // Mengambil maksimal debt ceiling yang tidak dapat dilampaui
        // Get hard max borrow limit. Above this user can never borrow (not expandable above)
        let max_borrow_limit: u128 = self.get_max_debt_ceiling()?;

        // Memeriksa apakah current borrow limit melebihi maksimal limit
        // If current limit exceeds hard max limit, cap it
        if current_borrow_limit > max_borrow_limit {
            // Mengatur current_borrow_limit ke maksimal limit
            current_borrow_limit = max_borrow_limit;
        }

        // Mengembalikan borrow limit yang sudah dihitung
        Ok(current_borrow_limit)
    }

    // Fungsi untuk menghitung borrow limit setelah operasi dilakukan
    pub fn calc_borrow_limit_after_operate(
        &self,
        // Jumlah borrow user setelah operasi
        user_borrow_position_amount: u128,
        // Borrow limit sebelum operasi
        new_borrow_limit: u128,
    ) -> Result<u128> {
        // Mengambil expand percentage dalam format 1e2
        // extract borrow expand percent (is in 1e2 decimals)
        let borrow_expand_pct: u128 = self.expand_pct.cast()?;

        // Menghitung maksimal borrow limit dengan ekspansi penuh
        // Calculate maximum borrow limit at full expansion
        // userBorrow_ needs to be at least 1e15 to overflow max limit of ~1e19 in u64
        let mut borrow_limit: u128 = user_borrow_position_amount.safe_add(
            // Mengalikan jumlah borrow dengan expand percentage
            user_borrow_position_amount
                .safe_mul(borrow_expand_pct)?
                // Membagi dengan FOUR_DECIMALS untuk mendapatkan nilai sebenarnya
                .safe_div(FOUR_DECIMALS)?,
        )?;

        // Mengambil base debt ceiling sebagai borrow limit dasar
        // Get base borrow limit
        let base_borrow_limit: u128 = self.get_base_debt_ceiling()?;

        // Memeriksa apakah borrow limit lebih kecil dari base limit
        // If below base limit, borrow limit is always base limit
        if borrow_limit < base_borrow_limit {
            // Mengembalikan base limit jika borrow limit lebih kecil
            return Ok(base_borrow_limit);
        }

        // Mengambil maksimal debt ceiling yang tidak dapat dilampaui
        // Get hard max borrow limit. Above this user can never borrow (not expandable above)
        let max_borrow_limit: u128 = self.get_max_debt_ceiling()?;

        // Memeriksa apakah borrow limit melebihi maksimal limit
        // Make sure fully expanded borrow limit is not above hard max borrow limit
        if borrow_limit > max_borrow_limit {
            // Mengatur borrow_limit ke maksimal limit
            borrow_limit = max_borrow_limit;
        }

        // Memeriksa apakah new_borrow_limit lebih besar dari borrow_limit
        // If new borrow limit (from before operate) is > max borrow limit, set max borrow limit
        // (e.g. on a repay shrinking instantly to fully expanded borrow limit from new borrow amount. shrinking is instant)
        if new_borrow_limit > borrow_limit {
            // Mengembalikan borrow_limit jika new_borrow_limit lebih besar
            return Ok(borrow_limit);
        }

        // Mengembalikan new_borrow_limit jika tidak ada kondisi di atas
        Ok(new_borrow_limit)
    }

    // Fungsi untuk melakukan operasi borrow atau payback
    pub fn borrow_or_payback(
        &mut self,
        // Jumlah borrow (positif) atau payback (negatif)
        amount_: i128,
        // Harga exchange borrow untuk konversi raw ke normal
        borrow_exchange_price: u128,
    ) -> Result<(i128, i128)> {
        // Memeriksa apakah user borrow position aktif
        if !self.is_active() {
            // Mengembalikan error jika user di-pause
            return Err(ErrorCodes::UserPaused.into());
        }

        // Mengambil jumlah borrow user saat ini
        // extract user borrow amount
        let mut user_borrow_position_amount: u128 = self.get_amount()?;

        // Menghitung borrow limit saat ini sebelum operasi
        // calculate current, updated (expanded etc.) borrow limit
        let current_borrow_limit: u128 =
            self.calc_borrow_limit_before_operate(user_borrow_position_amount)?;

        // Menginisialisasi variabel untuk menyimpan perubahan borrow dengan dan tanpa bunga
        // calculate updated user borrow amount
        let mut new_borrow_interest_raw: i128 = 0;
        // Variabel untuk menyimpan perubahan borrow tanpa bunga
        let mut new_borrow_interest_free: i128 = 0;

        // Memeriksa apakah mode borrow adalah dengan bunga
        if self.with_interest() {
            // with interest
            // Memeriksa apakah amount positif (borrow)
            if amount_ > 0 {
                // Mengkonversi amount dari normal ke raw dengan ceiling (round up untuk borrow)
                // convert amount from normal to raw (divide by exchange price) -> round up for borrow
                new_borrow_interest_raw = amount_
                    // Mengalikan dengan EXCHANGE_PRICES_PRECISION
                    .safe_mul(EXCHANGE_PRICES_PRECISION.cast()?)?
                    // Membagi dengan borrow_exchange_price dengan ceiling
                    .safe_div_ceil(borrow_exchange_price.cast()?)?
                    // Mengkonversi ke i128
                    .cast()?;

                // Menambahkan jumlah borrow ke total borrow user
                user_borrow_position_amount =
                    user_borrow_position_amount.safe_add(new_borrow_interest_raw.cast()?)?;
            } else {
                // Mengkonversi amount dari normal ke raw dengan floor (round down untuk payback)
                // convert amount from normal to raw (divide by exchange price) -> round down for payback
                new_borrow_interest_raw = amount_
                    // Mengalikan dengan EXCHANGE_PRICES_PRECISION
                    .safe_mul(EXCHANGE_PRICES_PRECISION.cast()?)?
                    // Membagi dengan borrow_exchange_price
                    .safe_div(borrow_exchange_price.cast()?)?
                    // Mengkonversi ke i128
                    .cast()?;

                // Mengurangi jumlah payback dari total borrow user
                user_borrow_position_amount =
                    user_borrow_position_amount.safe_sub(new_borrow_interest_raw.abs().cast()?)?;
            }

            // Memeriksa apakah new_borrow_interest_raw adalah 0
            if new_borrow_interest_raw == 0 {
                // Mengembalikan error jika amount terlalu kecil
                return Err(ErrorCodes::OperateAmountsInsufficient.into());
            }
        } else {
            // without interest
            // Mengatur new_borrow_interest_free dengan amount yang diberikan
            new_borrow_interest_free = amount_;
            // Memeriksa apakah new_borrow_interest_free positif (borrow)
            if new_borrow_interest_free > 0 {
                // borrowing
                // Menambahkan jumlah borrow ke total borrow user
                user_borrow_position_amount =
                    user_borrow_position_amount.safe_add(new_borrow_interest_free.cast()?)?;
            } else {
                // payback
                // Mengurangi jumlah payback dari total borrow user
                user_borrow_position_amount =
                    user_borrow_position_amount.safe_sub(new_borrow_interest_free.abs().cast()?)?;
            }
        }

        // Memeriksa apakah amount positif (borrow) dan total borrow melebihi borrow limit
        if amount_ > 0 && user_borrow_position_amount > current_borrow_limit {
            // if borrow, then check the user borrow amount after borrowing is below borrow limit
            // Mengembalikan error jika borrow limit tercapai
            return Err(ErrorCodes::BorrowLimitReached.into());
        }

        // Menghitung borrow limit yang baru untuk disimpan sebagai debt ceiling
        // calculate borrow limit to store as previous borrow limit in storage
        let new_borrow_limit = self
            // Menghitung borrow limit setelah operasi
            .calc_borrow_limit_after_operate(user_borrow_position_amount, current_borrow_limit)?;

        // Mengatur timestamp terakhir update ke waktu saat ini
        self.last_update = Clock::get()?.unix_timestamp.cast()?;
        // Mengatur jumlah borrow yang baru
        self.set_amount(user_borrow_position_amount)?;
        // Mengatur debt ceiling yang baru
        self.set_debt_ceiling(new_borrow_limit)?;

        // Mengembalikan perubahan borrow dengan dan tanpa bunga
        Ok((new_borrow_interest_raw, new_borrow_interest_free))
    }
}
