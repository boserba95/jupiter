use anchor_lang::prelude::*;

use crate::{
    constants::{EXCHANGE_PRICES_PRECISION, FOUR_DECIMALS},
    errors::ErrorCodes,
    state::{structs::OperateMemoryVars, COLD_TICK},
};

use library::math::{casting::*, safe_math::*, tick::TickMath};

/// Struktur data posisi pengguna di vault
#[account(zero_copy)]
#[repr(C, packed)]
#[derive(InitSpace)]
pub struct Position {
    // ID vault tempat posisi berada
    pub vault_id: u16, // Vault ID

    // ID unik NFT posisi
    pub nft_id: u32,           // Position index
    // Alamat pubkey dari mint token NFT posisi
    pub position_mint: Pubkey, // NFT address

    // Flag untuk menentukan tipe posisi (0 = posisi borrow, 1 = posisi supply saja)
    pub is_supply_only_position: u8, // Position type (0 => borrow position; 1 => supply position)
    // Tick saat ini dari posisi pengguna
    pub tick: i32,                   // User's tick
    // ID tick saat ini dari posisi pengguna
    pub tick_id: u32,                // User's tick's id
    // Jumlah supply/collateral yang disimpan pengguna
    pub supply_amount: u64,          // User's supply amount
    // Jumlah dust debt yang tersisa dari liquidation
    pub dust_debt_amount: u64,       // User's dust debt amount
}

// Struct untuk menyimpan harga exchange dari vault dan fee borrow
#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct VaultExchangePrices {
    // Harga exchange untuk supply token di vault
    pub supply_ex_price: u128,
    // Harga exchange untuk borrow token di vault
    pub borrow_ex_price: u128,
    // Fee borrow dalam basis points
    pub borrow_fee: u16,
}

// Struct untuk menyimpan informasi jumlah yang akan dioperasikan
#[derive(AnchorSerialize, AnchorDeserialize)]
pub struct AmountInfo {
    // Jumlah collateral baru yang akan ditambah (positif) atau dikurangi (negatif)
    pub new_col: i128,
    // Jumlah debt baru yang akan ditambah (positif) atau dikurangi (negatif)
    pub new_debt: i128,
    // Jumlah collateral raw saat ini
    pub col_raw: u128,
    // Jumlah debt raw saat ini
    pub debt_raw: u128,
}

// Implementasi method untuk struct Position
impl Position {
    // Fungsi untuk mengambil jumlah supply amount dalam format u128
    pub fn get_supply_amount(&self) -> Result<u128> {
        // Mengkonversi supply_amount dari u64 ke u128
        Ok(self.supply_amount.cast()?)
    }

    // Fungsi untuk mengatur jumlah supply amount
    pub fn set_supply_amount(&mut self, amount: u128) -> Result<()> {
        // Mengkonversi amount dari u128 ke u64 dan menyimpannya
        self.supply_amount = amount.cast()?;
        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengambil jumlah dust debt amount dalam format u128
    pub fn get_dust_debt_amount(&self) -> Result<u128> {
        // Mengkonversi dust_debt_amount dari u64 ke u128
        Ok(self.dust_debt_amount.cast()?)
    }

    // Fungsi untuk mengatur jumlah dust debt amount
    pub fn set_dust_debt_amount(&mut self, amount: u128) -> Result<()> {
        // Mengkonversi amount dari u128 ke u64 dan menyimpannya
        self.dust_debt_amount = amount.cast()?;
        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk memeriksa apakah posisi adalah supply-only position
    pub fn is_supply_only_position(&self) -> bool {
        // Mengembalikan true jika is_supply_only_position sama dengan 1
        self.is_supply_only_position == 1
    }

    // Fungsi untuk mengatur tipe posisi (supply-only atau borrow)
    pub fn set_is_supply_only_position(&mut self, is_supply_only_position: bool) -> Result<()> {
        // Mengatur is_supply_only_position ke 1 jika true, 0 jika false
        self.is_supply_only_position = if is_supply_only_position { 1 } else { 0 };
        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengambil informasi posisi saat ini (collateral, dust debt, debt, tick, tick_id)
    pub fn get_position_info(&self) -> Result<(u128, u128, u128, i32, u32)> {
        // Mengambil jumlah collateral raw dari supply amount
        let col_raw: u128 = self.get_supply_amount()?;
        // Mengambil jumlah dust debt raw dari dust debt amount
        let dust_debt_raw: u128 = self.get_dust_debt_amount()?;

        // Menentukan tick dan tick_id berdasarkan tipe posisi
        let (tick, tick_id) = if self.is_supply_only_position() {
            // Jika supply-only position, gunakan COLD_TICK dan tick_id 0
            (COLD_TICK, 0)
        } else {
            // Jika borrow position, gunakan tick dan tick_id yang tersimpan
            (self.tick, self.tick_id)
        };

        // Menghitung debt raw berdasarkan tick dan collateral
        let debt_raw: u128 = if tick > COLD_TICK {
            // Jika tick lebih besar dari COLD_TICK, hitung debt dari ratio tick
            // Bulatkan ke atas collateral untuk perhitungan debt
            let collateral_for_debt_calc: u128 = col_raw.safe_add(1)?;

            // Ambil debt saat ini berdasarkan ratio tick dan collateral
            // Bulatkan ke atas debt
            TickMath::get_ratio_at_tick(tick)?
                .safe_mul(collateral_for_debt_calc)?
                .safe_shr(TickMath::SHIFT)?
                .safe_add(1)?
        } else {
            // Jika tick adalah COLD_TICK atau lebih kecil, debt adalah 0
            0
        };

        // Mengembalikan tuple (col_raw, dust_debt_raw, debt_raw, tick, tick_id)
        Ok((col_raw, dust_debt_raw, debt_raw, tick, tick_id))
    }

    // Fungsi untuk menghitung informasi posisi baru setelah operasi
    pub fn get_new_position_info(
        &self,
        // Struct yang berisi informasi jumlah baru dan raw saat ini
        mut info: Box<AmountInfo>,
        // Struct yang berisi harga exchange dan fee
        exchange_prices: Box<VaultExchangePrices>,
    ) -> Result<(i128, i128, u128, u128)> {
        // Proses supply atau withdraw
        if info.new_col > 0 {
            // Jika ada supply baru, tambahkan ke collateral raw
            // Supply collateral baru, pembulatan ke bawah
            info.col_raw = info.col_raw.safe_add(
                // Konversi new_col dari i128 ke u128
                info.new_col
                    .cast::<u128>()?
                    // Kalikan dengan EXCHANGE_PRICES_PRECISION untuk scaling
                    .safe_mul(EXCHANGE_PRICES_PRECISION)?
                    // Bagi dengan supply exchange price untuk mendapat raw amount
                    .safe_div(exchange_prices.supply_ex_price)?,
            )?;

            // Periksa apakah collateral final tidak melebihi 2**64
            if info.col_raw > u64::MAX.cast()? {
                // Mengembalikan error jika collateral melebihi batas
                return Err(error!(ErrorCodes::VaultUserCollateralDebtExceed));
            }
        } else if info.new_col < 0 {
            // Jika ada withdraw, kurangi dari collateral raw
            // Jika withdraw sama dengan i128::MIN maka max withdraw
            if info.new_col > i128::MIN {
                // Partial withdraw, pembulatan ke atas menghilangkan wei ekstra dari collateral
                let withdraw_amount: u128 = (info.new_col.abs())
                    // Konversi absolute value dari i128 ke u128
                    .cast::<u128>()?
                    // Kalikan dengan EXCHANGE_PRICES_PRECISION untuk scaling
                    .safe_mul(EXCHANGE_PRICES_PRECISION)?
                    // Bagi dengan supply exchange price dengan pembulatan ke atas
                    .safe_div_ceil(exchange_prices.supply_ex_price)?;

                // Periksa apakah withdraw amount tidak melebihi collateral raw
                if withdraw_amount > info.col_raw {
                    // Mengembalikan error jika withdraw melebihi collateral
                    return Err(error!(ErrorCodes::VaultExcessCollateralWithdrawal));
                }

                // Kurangi collateral raw dengan withdraw amount
                info.col_raw -= withdraw_amount;
            } else if info.new_col == i128::MIN {
                // Max withdraw, pembulatan ke atas:
                // Tambahkan +1 ke negative withdrawAmount newCol_ untuk pembulatan aman (mengurangi withdraw)
                let withdraw_amount: i128 = info
                    // Kalikan collateral raw dengan supply exchange price
                    .col_raw
                    .safe_mul(exchange_prices.supply_ex_price)?
                    // Bagi dengan EXCHANGE_PRICES_PRECISION
                    .safe_div(EXCHANGE_PRICES_PRECISION)?
                    // Konversi ke i128
                    .cast::<i128>()?
                    // Kalikan dengan -1 untuk membuat negatif
                    .safe_mul(-1)?
                    // Tambahkan 1 untuk pembulatan aman
                    .safe_add(1)?;

                // Atur new_col dengan withdraw amount yang dihitung
                info.new_col = withdraw_amount;
                // Set collateral raw ke 0 karena max withdraw
                info.col_raw = 0;
            } else {
                // Jika new_col tidak valid, kembalikan error
                return Err(error!(ErrorCodes::VaultUserCollateralDebtExceed));
            }
        }

        // Proses borrow atau payback
        if info.new_debt > 0 {
            // Jika ada borrow baru, tambahkan ke debt raw
            // Borrow debt baru, pembulatan ke atas menambah wei ekstra di debt
            let borrow_amount: u128 = info
                // Konversi new_debt dari i128 ke u128
                .new_debt
                .cast::<u128>()?
                // Kalikan dengan EXCHANGE_PRICES_PRECISION untuk scaling
                .safe_mul(EXCHANGE_PRICES_PRECISION)?
                // Bagi dengan borrow exchange price dengan pembulatan ke atas
                .safe_div_ceil(exchange_prices.borrow_ex_price)?;

            // Hitung borrow amount dengan fee
            let borrow_amount_with_fee: u128 = borrow_amount.safe_add(
                // Kalikan borrow amount dengan borrow fee
                borrow_amount
                    .safe_mul(exchange_prices.borrow_fee.cast()?)?
                    // Bagi dengan FOUR_DECIMALS dengan pembulatan ke atas
                    .safe_div_ceil(FOUR_DECIMALS)?,
            )?;

            // Jika borrow fee adalah 0 maka akan menjadi borrow_amount + 0.
            // Hanya menambah fee di debt_raw dan bukan di new_debt karena new_debt adalah debt yang perlu dipinjam dari Liquidity
            // Karena kita menambah fee di debtRaw maka akan ditambahkan di posisi pengguna & total borrow vault.
            // Dapat dikumpulkan dengan fungsi rebalance.
            info.debt_raw = info.debt_raw.safe_add(borrow_amount_with_fee)?;

            // Periksa apakah debt raw final tidak melebihi 2**64
            if info.debt_raw > u64::MAX.cast()? {
                // Mengembalikan error jika debt melebihi batas
                return Err(error!(ErrorCodes::VaultUserCollateralDebtExceed));
            }
        } else if info.new_debt < 0 {
            // Jika ada payback, kurangi dari debt raw
            // Jika payback sama dengan i128::MIN maka max payback
            if info.new_debt > i128::MIN {
                // Partial payback.
                // Pembulatan aman ke atas negative amount untuk mengurangi payback
                let payback_amount: u128 = (info.new_debt.abs())
                    // Konversi absolute value dari i128 ke u128
                    .cast::<u128>()?
                    // Kalikan dengan EXCHANGE_PRICES_PRECISION untuk scaling
                    .safe_mul(EXCHANGE_PRICES_PRECISION.cast()?)?
                    // Bagi dengan borrow exchange price
                    .safe_div(exchange_prices.borrow_ex_price.cast()?)?
                    // Kurangi 1 untuk pembulatan aman
                    .safe_sub(1)?;

                // Periksa apakah payback amount tidak melebihi debt raw
                if payback_amount > info.debt_raw.cast()? {
                    // Mengembalikan error jika payback melebihi debt
                    return Err(error!(ErrorCodes::VaultExcessDebtPayback));
                }

                // Kurangi debt raw dengan payback amount
                info.debt_raw -= payback_amount;
            } else if info.new_debt == i128::MIN {
                // Max payback, pembulatan ke atas jumlah yang akan ditransfer untuk melunasi full debt:
                // Kurangi -1 dari negative debtAmount newDebt_ untuk pembulatan aman (meningkatkan payback)
                let payback_amount: i128 = (info.debt_raw)
                    // Kalikan debt raw dengan borrow exchange price
                    .safe_mul(exchange_prices.borrow_ex_price)?
                    // Bagi dengan EXCHANGE_PRICES_PRECISION dengan pembulatan ke atas
                    .safe_div_ceil(EXCHANGE_PRICES_PRECISION)?
                    // Konversi ke i128
                    .cast::<i128>()?
                    // Kalikan dengan -1 untuk membuat negatif
                    .safe_mul(-1)?;

                // Atur new_debt dengan payback amount yang dihitung
                info.new_debt = payback_amount;
                // Set debt raw ke 0 karena max payback
                info.debt_raw = 0;
            } else {
                // Jika new_debt tidak valid, kembalikan error
                return Err(error!(ErrorCodes::VaultUserCollateralDebtExceed));
            }
        }

        // Mengembalikan tuple (new_col, new_debt, col_raw, debt_raw)
        Ok((info.new_col, info.new_debt, info.col_raw, info.debt_raw))
    }

    // Fungsi untuk mengupdate posisi setelah operasi selesai
    pub fn update_position_after_operate(&mut self, memory_vars: &OperateMemoryVars) -> Result<()> {
        // Perbarui posisi pengguna
        if memory_vars.tick == COLD_TICK {
            // Jika tick adalah COLD_TICK, tandai sebagai supply-only position
            self.set_is_supply_only_position(true)?;
        } else {
            // Jika tick bukan COLD_TICK, tandai sebagai borrow position
            self.set_is_supply_only_position(false)?;
        }

        // Atur tick dengan tick dari memory vars
        self.tick = memory_vars.tick;

        // Atur tick_id dengan tick_id dari memory vars
        self.tick_id = memory_vars.tick_id;
        // Atur supply amount dengan collateral raw dari memory vars
        self.set_supply_amount(memory_vars.col_raw)?;
        // Atur dust debt amount dengan dust debt raw dari memory vars
        self.set_dust_debt_amount(memory_vars.dust_debt_raw)?;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }
}
