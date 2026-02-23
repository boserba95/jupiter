use anchor_lang::prelude::*;
use std::{
    cell::{Ref, RefMut},
    collections::HashMap,
};

use library::math::casting::*;

use crate::errors::ErrorCodes;

/// Struktur data tick untuk menyimpan informasi tick dalam vault
// Macro untuk mendeklarasikan sebagai Anchor account dengan zero_copy
#[account(zero_copy)]
// Macro untuk layout memory yang packed
#[repr(C, packed)]
// Macro untuk menghitung ukuran space
#[derive(InitSpace)]
// Struct Tick untuk menyimpan data tick
pub struct Tick {
    // ID vault tempat tick berada
    pub vault_id: u16, // Vault ID

    // Nilai tick yang unik dalam vault
    pub tick: i32,         // Tick key in the original mapping
    // Flag untuk menandai apakah tick sudah dilunasi (1 = dilunasi, 0 = belum)
    pub is_liquidated: u8, // If 1 then liquidated else not liquidated
    // Total ID yang pernah dibuat untuk tick ini (dimulai dari 1, bertambah setiap liquidation)
    pub total_ids: u32,    // Total IDs. ID should start from 1. Increases every time when a tick gets liquidated as each liquidation must be 
                           // stored uniquely, see connection for this with tick_id_liquidation

    // Jumlah utang raw dalam tick (hanya jika belum dilunasi)
    pub raw_debt: u64, // Raw debt (if not liquidated)

    // Flag untuk menandai apakah tick 100% dilunasi (1 = 100% dilunasi, 0 = belum)
    pub is_fully_liquidated: u8,    // Is 100% liquidated?
    // ID branch tempat tick dilunasi
    pub liquidation_branch_id: u32, // Branch ID where this tick got liquidated
    // Koefisien debt factor untuk perhitungan posisi terbaru (35 bit koefisien | 15 bit exponent)
    pub debt_factor: u64,           // Debt factor coefficient, 35 coefficient | 15 exponent
}

// Implementasi method untuk struct Tick
impl Tick {
    // Fungsi untuk memvalidasi bahwa tick yang diberikan sesuai dengan tick yang tersimpan
    pub fn validate(&self, tick: i32) -> Result<()> {
        // Mengambil nilai tick dari struct
        let self_tick = self.tick;
        // Memeriksa apakah tick yang diberikan sesuai dengan tick yang tersimpan
        if self_tick != tick {
            // Menampilkan pesan error ke log program
            msg!("Tick mismatch: expected {} but got {}", tick, self_tick);
            // Mengembalikan error jika tidak sesuai
            return Err(error!(ErrorCodes::VaultTickMismatch));
        }

        // Mengembalikan Ok jika validasi berhasil
        Ok(())
    }

    // Fungsi untuk memeriksa apakah tick sudah dilunasi
    pub fn is_liquidated(&self) -> bool {
        // Mengembalikan true jika is_liquidated sama dengan 1
        self.is_liquidated == 1
    }

    // Fungsi untuk memeriksa apakah tick 100% dilunasi
    pub fn is_fully_liquidated(&self) -> bool {
        // Mengembalikan true jika is_fully_liquidated sama dengan 1
        self.is_fully_liquidated == 1
    }

    // Fungsi untuk mengatur tick sebagai 100% dilunasi
    pub fn set_fully_liquidated(&mut self) {
        // Mengatur tick sebagai dilunasi dengan branch_id 0 dan debt_factor 0
        self.set_liquidated(0, 0);
        // Mengatur flag is_fully_liquidated ke 1
        self.is_fully_liquidated = 1;
    }

    // Fungsi untuk mengatur tick sebagai dilunasi dengan branch_id dan debt_factor
    pub fn set_liquidated(&mut self, branch_id: u32, debt_factor: u64) {
        // Mengatur raw_debt ke 0 karena tick sudah dilunasi
        self.raw_debt = 0;
        // Mengatur flag is_liquidated ke 1
        self.is_liquidated = 1;
        // Mengatur debt_factor dengan nilai yang diberikan
        self.debt_factor = debt_factor;
        // Mengatur liquidation_branch_id dengan branch_id yang diberikan
        self.liquidation_branch_id = branch_id;
    }

    // Fungsi untuk mengambil raw debt dalam format u128
    pub fn get_raw_debt(&self) -> Result<u128> {
        // Mengkonversi raw_debt dari u64 ke u128 dan mengembalikannya
        Ok(self.raw_debt.cast()?)
    }

    // Fungsi untuk mengatur raw debt dengan nilai baru
    pub fn set_raw_debt(&mut self, new_raw_debt: u128) -> Result<()> {
        // Mengkonversi new_raw_debt dari u128 ke u64 dan menyimpannya
        self.raw_debt = new_raw_debt.cast()?;
        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengambil status tick (is_fully_liquidated, liquidation_branch_id, debt_factor)
    pub fn get_tick_status(&self) -> Result<(bool, u32, u64)> {
        // Mengembalikan tuple berisi status tick
        Ok((
            // Mengambil flag is_fully_liquidated
            self.is_fully_liquidated(),
            // Mengambil liquidation_branch_id
            self.liquidation_branch_id,
            // Mengambil debt_factor
            self.debt_factor,
        ))
    }
}

// Struct untuk menyimpan daftar Tick accounts dengan mapping index
pub struct TickAccounts<'info> {
    // Vector yang berisi AccountLoader untuk Tick accounts
    pub accounts: Vec<AccountLoader<'info, Tick>>,
    // HashMap yang memetakan tick ke indeks dalam vector accounts
    pub indices: HashMap<i32, usize>,
}

// Implementasi method untuk struct TickAccounts
impl<'info> TickAccounts<'info> {
    // Fungsi private untuk mengambil indeks dari HashMap berdasarkan tick
    fn get_index(&self, tick: i32) -> Result<&usize> {
        // Melakukan pattern matching pada HashMap untuk mencari indeks
        match self.indices.get(&tick) {
            // Jika ditemukan, mengembalikan referensi indeks
            Some(index) => Ok(index),
            // Jika tidak ditemukan, menampilkan pesan error dan mengembalikan error
            None => {
                // Menampilkan pesan error ke log program
                msg!("Tick not found: tick = {}", tick);
                // Mengembalikan error VaultTickNotFound
                Err(error!(ErrorCodes::VaultTickNotFound))
            }
        }
    }

    // Fungsi untuk memuat Tick dengan read-only access
    pub fn load(&self, tick: i32) -> Result<Ref<Tick>> {
        // Mengambil indeks dari HashMap berdasarkan tick
        let index = self.get_index(tick)?;
        // Memuat Tick dengan read-only access menggunakan indeks
        let loaded = self.accounts[*index].load()?;

        // Mengembalikan referensi read-only ke Tick
        Ok(loaded)
    }

    // Fungsi untuk memuat Tick dengan mutable access
    pub fn load_mut(&self, tick: i32) -> Result<RefMut<Tick>> {
        // Mengambil indeks dari HashMap berdasarkan tick
        let index = self.get_index(tick)?;
        // Memuat Tick dengan mutable access menggunakan indeks
        let loaded = self.accounts[*index].load_mut()?;

        // Mengembalikan referensi mutable ke Tick
        Ok(loaded)
    }
}

// Fungsi untuk mengambil Tick accounts dari remaining_accounts
pub fn get_ticks_from_remaining_accounts<'info>(
    // Slice dari remaining_accounts yang berisi Tick accounts
    remaining_accounts: &'info [AccountInfo<'info>],
    // Vector yang berisi indeks untuk mengakses remaining_accounts
    remaining_accounts_indices: &Vec<u8>,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<Box<TickAccounts<'info>>> {
    // Mengambil panjang tick accounts dari indeks
    let total_ticks_length: usize = remaining_accounts_indices[2].cast::<usize>()?;

    // remaining_accounts_indices[0] adalah panjang oracle sources
    // remaining_accounts_indices[1] adalah panjang branches
    // remaining_accounts_indices[2] adalah panjang ticks
    // remaining_accounts_indices[3] adalah panjang tick has debt

    // Mengambil start index dari panjang oracle sources dan branches
    let start_index: usize = remaining_accounts_indices[0].cast::<usize>()?
        + remaining_accounts_indices[1].cast::<usize>()?;

    // Menghitung end index dengan menambahkan start index dan total ticks length
    let end_index: usize = start_index + total_ticks_length;

    // Membuat struct TickAccounts dengan kapasitas yang sesuai
    let mut tick_accounts = Box::new(TickAccounts {
        // Membuat vector dengan kapasitas total_ticks_length
        accounts: Vec::with_capacity(total_ticks_length),
        // Membuat HashMap dengan kapasitas total_ticks_length
        indices: HashMap::with_capacity(total_ticks_length),
    });

    // Memeriksa apakah remaining_accounts memiliki cukup accounts
    if remaining_accounts.len() < end_index {
        // Mengembalikan error jika remaining_accounts terlalu pendek
        return Err(error!(ErrorCodes::VaultLiquidateRemainingAccountsTooShort));
    }

    // Mengisi vector dengan akun-akun yang sebenarnya
    // Melakukan iterasi pada remaining_accounts dari start_index hingga end_index
    for account in remaining_accounts.iter().take(end_index).skip(start_index) {
        // Memeriksa apakah owner akun adalah program vault
        if *account.owner != crate::ID {
            // Mengembalikan error jika owner tidak valid
            return Err(error!(ErrorCodes::VaultTickOwnerNotValid));
        }

        // Memuat akun sebagai lazy loaded account
        // Mengkonversi AccountInfo menjadi AccountLoader<Tick>
        let tick_data = AccountLoader::<'info, Tick>::try_from(account)?;
        // Menambahkan tick ke vector
        tick_accounts.accounts.push(tick_data);
    }

    // Membuat mapping tick ke index
    // Memanggil fungsi get_tick_accounts_indices untuk membuat HashMap
    tick_accounts.indices = get_tick_accounts_indices(&tick_accounts.accounts, vault_id)?;

    // Mengembalikan TickAccounts yang sudah diisi
    Ok(tick_accounts)
}

// Fungsi untuk membuat mapping tick ke index
fn get_tick_accounts_indices<'info>(
    // Vector yang berisi AccountLoader untuk Tick accounts
    tick_accounts: &Vec<AccountLoader<'info, Tick>>,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<HashMap<i32, usize>> {
    // Melakukan iterasi pada tick accounts dengan index
    tick_accounts
        // Mengkonversi vector menjadi iterator dengan enumerate
        .iter()
        .enumerate()
        // Melakukan mapping pada setiap (index, tick) tuple
        .map(|(idx, t)| {
            // Memuat tick untuk mengambil tick value dan vault_id
            let tick_data = t.load()?;
            // Memeriksa apakah vault_id sesuai
            if tick_data.vault_id != vault_id {
                // Mengembalikan error jika vault_id tidak sesuai
                return Err(error!(ErrorCodes::VaultTickVaultIdMismatch));
            }
            // Mengembalikan tuple (tick, index)
            Ok((tick_data.tick, idx))
        })
        // Mengumpulkan hasil ke dalam HashMap
        .collect()
}

// Fungsi untuk mengambil reference tick berikutnya untuk liquidation
pub fn get_next_ref_tick(
    // Minima tick dari current branch
    minima_tick: i32,
    // Next tick dengan liquidity dari tickHasDebt
    next_tick: i32,
    // Liquidation threshold tick
    liquidation_tick: i32,
) -> Result<(i32, u8)> {
    // Mengambil reference tick yang merupakan tick terbesar dari 3 pilihan
    // 1. Next tick dengan liquidity (dari tickHasDebt)
    // 2. Minima tick dari current branch
    // 3. Liquidation threshold tick

    // Memeriksa apakah minima_tick lebih besar dari next_tick dan liquidation_tick
    if minima_tick > next_tick && minima_tick > liquidation_tick {
        // Mengembalikan minima_tick dengan status 2 (minima tick dari branch)
        Ok((minima_tick, 2))
    } else if next_tick > liquidation_tick {
        // Mengembalikan next_tick dengan status 1 (next tick dari perfect tick)
        // next tick akan menjadi next tick dari perfect tick
        Ok((next_tick, 1))
    } else {
        // Mengembalikan liquidation_tick dengan status 3 (liquidation threshold tick)
        // next tick adalah threshold tick
        Ok((liquidation_tick, 3))
    }
}
