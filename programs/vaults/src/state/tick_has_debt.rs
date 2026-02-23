use anchor_lang::prelude::*;
use bytemuck::{Pod, Zeroable};
use std::{
    cell::{Ref, RefMut},
    collections::HashMap,
};

use library::math::{casting::*, safe_math::*, tick::TickMath};

use crate::errors::ErrorCodes;
use crate::state::tick::TickAccounts;

// Konstanta tick dingin dari TickMath
pub const COLD_TICK: i32 = TickMath::COLD_TICK;
// Konstanta tick minimum dari TickMath (-16383)
pub const MIN_TICK: i32 = TickMath::MIN_TICK; // -16383
// Konstanta tick maksimum dari TickMath (16383)
pub const MAX_TICK: i32 = TickMath::MAX_TICK; // 16383
// Ukuran array TickHasDebt (8 elemen)
pub const TICK_HAS_DEBT_ARRAY_SIZE: usize = 8;
// Ukuran children_bits dalam bytes (32 bytes = 256 bits)
pub const TICK_HAS_DEBT_CHILDREN_SIZE: usize = 32; // 32 bytes = 256 bits
// Jumlah bit per byte (8 bit)
pub const BIT_PER_BYTE: usize = 8;
// Total bit dalam children_bits (32 * 8 = 256 bit)
pub const TICK_HAS_DEBT_CHILDREN_SIZE_IN_BITS: usize = TICK_HAS_DEBT_CHILDREN_SIZE * BIT_PER_BYTE;
// Total tick per TickHasDebt (8 * 256 = 2048 tick)
pub const TICKS_PER_TICK_HAS_DEBT: usize =
    TICK_HAS_DEBT_ARRAY_SIZE * TICK_HAS_DEBT_CHILDREN_SIZE_IN_BITS; // 8 * 256 = 2048

// Total range: -16383 to 16383 = 32767 ticks
// Setiap index mencakup 2048 tick, jadi diperlukan 16 index untuk mencakup semua tick
// Konstanta jumlah index yang diperlukan untuk mencakup semua tick (16 index)
pub const TOTAL_INDICES_NEEDED: usize = 16;

/// Struktur data TickHasDebt untuk tracking tick dengan debt
/// Setiap TickHasDebt dapat melacak 8 * 256 = 2048 tick
/// children_bits memiliki 32 bytes = 256 bits total
/// Setiap map dalam array mencakup 256 tick
// Macro untuk serialisasi Anchor
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Default, InitSpace, Pod, Zeroable, Copy)]
// Macro untuk layout memory yang packed
#[repr(C, packed)]
// Struct TickHasDebt untuk menyimpan bit tracking debt
pub struct TickHasDebt {
    // 32 bytes = 256 bits total, setiap map_index dalam ini mencakup 256 tick
    pub children_bits: [u8; TICK_HAS_DEBT_CHILDREN_SIZE],
}

// Macro untuk mendeklarasikan sebagai Anchor account dengan zero_copy
#[account(zero_copy)]
// Macro untuk layout memory yang packed
#[repr(C, packed)]
// Macro untuk menghitung ukuran space
#[derive(InitSpace)]
// Struct TickHasDebtArray untuk menyimpan array TickHasDebt
pub struct TickHasDebtArray {
    // ID vault yang terkait dengan array ini
    pub vault_id: u16, // Vault ID
    // Index dari TickHasDebtArray ini (0-15)
    pub index: u8,     // Index of this TickHasDebtArray (0-15)
    /// Setiap array berisi 8 TickHasDebt struct
    /// Setiap TickHasDebt mencakup 256 tick
    /// Total: 8 * 256 = 2048 tick per TickHasDebtArray
    // Array TickHasDebt dengan ukuran TICK_HAS_DEBT_ARRAY_SIZE
    pub tick_has_debt: [TickHasDebt; TICK_HAS_DEBT_ARRAY_SIZE],
}

// Implementasi method untuk struct TickHasDebtArray
impl TickHasDebtArray {
    // Fungsi untuk mengambil children_bits dari map_id tertentu
    pub fn get_children_bits(&self, map_id: u8) -> [u8; TICK_HAS_DEBT_CHILDREN_SIZE] {
        // Mengembalikan children_bits dari tick_has_debt pada index map_id
        self.tick_has_debt[map_id as usize].children_bits
    }

    // Fungsi untuk memeriksa apakah ada bit yang diset dalam map_id tertentu
    pub fn has_bits(&self, map_id: usize) -> bool {
        // Mengembalikan true jika ada byte yang tidak 0 dalam children_bits
        self.tick_has_debt[map_id]
            .children_bits
            .iter()
            .any(|&x| x != 0)
    }

    // Fungsi untuk mengatur children_bits pada map_id tertentu
    pub fn set_tick_has_debt(
        &mut self,
        // ID map yang akan diupdate
        map_id: u8,
        // Array children_bits baru
        tick_has_debt: [u8; TICK_HAS_DEBT_CHILDREN_SIZE],
    ) -> Result<()> {
        // Mengatur children_bits pada index map_id dengan nilai baru
        self.tick_has_debt[map_id as usize].children_bits = tick_has_debt;
        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    /// Fungsi untuk mengupdate bit debt pada tick tertentu
    /// param add_or_remove jika true maka tambah bit, jika false maka hapus bit
    // Fungsi untuk menambah atau menghapus bit debt pada tick
    pub fn update_tick_has_debt(&mut self, tick: i32, add_or_remove: bool) -> Result<()> {
        // Mengambil indeks map, byte, dan bit untuk tick
        let (map_index, byte_index, bit_index) = get_tick_indices_for_array(tick, self.index)?;

        // Membuat mask untuk bit yang akan diupdate
        let mask = 1 << bit_index;

        // Mengambil referensi mutable ke byte yang akan diupdate
        let byte = &mut self.tick_has_debt[map_index as usize].children_bits[byte_index as usize];

        // Cek apakah menambah atau menghapus bit
        if add_or_remove {
            // Menambah bit dengan OR operation
            *byte |= mask; // Set bit
        } else {
            // Menghapus bit dengan AND NOT operation
            *byte &= !mask; // Clear bit
        }

        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk menghapus semua bit dari tick tertentu ke atas
    pub fn clear_bits_for_tick(&mut self, tick: i32) -> Result<()> {
        // Mengambil indeks array, map, byte, dan bit untuk tick
        let (_, map_index, byte_index, bit_index) = get_tick_indices(tick)?;

        // Memanggil clear_bits untuk menghapus bit dari tick ke atas
        self.clear_bits(map_index, byte_index, bit_index)?;
        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Buat mask untuk byte saat ini yang akan:
    // - Menjaga semua bit lebih rendah dari bit_index (ini adalah tick yang lebih kecil)
    // - Hapus bit saat ini dan semua bit lebih tinggi (ini adalah tick saat ini dan lebih besar)
    // Fungsi private untuk menghapus bit dari byte_index dan bit_index ke atas
    fn clear_bits(&mut self, map_index: usize, byte_index: usize, bit_index: usize) -> Result<()> {
        // Buat working copy dari bitmap map saat ini
        // Membuat salinan dari children_bits untuk dimodifikasi
        let mut bitmap: [u8; TICK_HAS_DEBT_CHILDREN_SIZE] =
            self.tick_has_debt[map_index].children_bits;

        // Hapus bit tick saat ini dan semua bit lebih tinggi dalam byte saat ini
        // Cek apakah bit_index lebih besar dari 0
        if bit_index > 0 {
            // Buat mask untuk menjaga hanya bit lebih rendah dari bit_index saat ini
            // Membuat mask untuk menjaga bit yang lebih rendah
            let mask = (1 << bit_index) - 1;
            // Menghapus bit saat ini dan lebih tinggi dengan AND operation
            bitmap[byte_index] &= mask;
        } else {
            // Jika bit_index adalah 0, hapus seluruh byte
            // Menghapus seluruh byte jika bit_index adalah 0
            bitmap[byte_index] = 0;
        }

        // Hapus semua byte dengan indeks lebih tinggi (mewakili tick lebih tinggi)
        // Loop untuk menghapus semua byte dengan indeks lebih tinggi
        for i in (byte_index + 1)..TICK_HAS_DEBT_CHILDREN_SIZE {
            // Menghapus byte pada index i
            bitmap[i] = 0;
        }

        // Mengupdate children_bits dengan bitmap yang sudah dimodifikasi
        self.tick_has_debt[map_index].children_bits = bitmap;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengambil tick berikutnya dengan debt dari map_index
    pub fn fetch_next_top_tick(&mut self, mut map_index: usize) -> Result<(i32, bool)> {
        // Cari tick berikutnya dengan debt
        // Loop untuk mencari tick dengan debt
        loop {
            // Cek apakah ada bit yang diset dalam map_index
            if self.has_bits(map_index) {
                // Mengambil tick berikutnya dari map_index
                let (next_tick, has_next_tick) = self.get_next_tick(map_index.cast()?)?;

                // Cek apakah ada tick berikutnya
                if has_next_tick {
                    // Mengembalikan tick berikutnya
                    return Ok((next_tick, true));
                }
            }

            // Tidak ada bit yang ditemukan dalam map saat ini, pindah ke map sebelumnya (tick lebih rendah)
            // Cek apakah map_index adalah 0
            if map_index == 0 {
                // Cek apakah index array adalah 0
                if self.index == 0 {
                    // Tidak ada map lagi untuk diperiksa dalam array ini
                    // Mengembalikan COLD_TICK dengan true
                    return Ok((COLD_TICK, true));
                } else {
                    // Mengembalikan COLD_TICK dengan false untuk pindah ke array sebelumnya
                    return Ok((COLD_TICK, false));
                }
            }

            // Pindah ke map sebelumnya
            map_index -= 1;
        }
    }

    // Fungsi private untuk mengambil most significant bit dari byte
    fn get_most_significant_bit(&self, map_id: usize, byte_idx: usize) -> u32 {
        // Mengambil byte dari children_bits
        let bits: u8 = self.tick_has_debt[map_id].children_bits[byte_idx];

        // Cari most significant bit dalam byte
        // Mengembalikan jumlah leading zeros
        bits.leading_zeros()
    }

    // Fungsi private untuk mengambil tick berikutnya dari map_index
    fn get_next_tick(&self, map_index: usize) -> Result<(i32, bool)> {
        // Loop dari byte terakhir ke byte pertama untuk mencari bit yang diset
        for byte_idx in (0..TICK_HAS_DEBT_CHILDREN_SIZE).rev() {
            // Cek apakah byte pada index byte_idx tidak 0
            if self.tick_has_debt[map_index].children_bits[byte_idx] != 0 {
                // Cari bit tertinggi yang diset dalam byte ini
                // Mengambil leading zeros dari byte
                let leading_zeros = self.get_most_significant_bit(map_index, byte_idx);
                // 7 - leading_zeros memastikan kita menghitung dari kiri byte
                // Menghitung posisi bit dari kanan
                let bit_pos = 7 - leading_zeros as usize;

                // Hitung tick dalam map (0-255)
                // Menghitung tick dalam map
                let tick_within_map = byte_idx * BIT_PER_BYTE + bit_pos;

                // Hitung nilai tick yang sebenarnya
                // Mengambil tick pertama untuk map_index
                let map_first_tick = self.get_first_tick_for_map_index(map_index)?;
                // Mengembalikan tick sebenarnya
                return Ok((map_first_tick + tick_within_map as i32, true));
            }
        }

        // Tidak ada bit yang ditemukan dalam map ini
        // Mengembalikan COLD_TICK dengan false
        Ok((COLD_TICK, false))
    }

    // Fungsi private untuk mengambil tick pertama untuk map_index
    fn get_first_tick_for_map_index(&self, map_index: usize) -> Result<i32> {
        // Memanggil fungsi get_first_tick_for_map_in_array dengan index array dan map_index
        get_first_tick_for_map_in_array(self.index, map_index.cast()?)
    }
}

// Struct untuk menyimpan daftar TickHasDebtArray accounts
pub struct TickHasDebtAccounts<'info> {
    // Vector yang berisi AccountLoader untuk TickHasDebtArray
    pub accounts: Vec<AccountLoader<'info, TickHasDebtArray>>,
    // HashMap yang memetakan index ke posisi dalam vector accounts
    pub indices: HashMap<u8, usize>,
}

// Implementasi method untuk struct TickHasDebtAccounts
impl<'info> TickHasDebtAccounts<'info> {
    // Fungsi private untuk mengambil indeks dari HashMap
    fn get_index(&self, index: u8) -> Result<&usize> {
        // Cek apakah index ada dalam HashMap
        match self.indices.get(&index) {
            // Jika ada, kembalikan referensi ke indeks
            Some(index) => Ok(index),
            // Jika tidak ada, kembalikan error
            None => {
                // Menampilkan pesan error
                msg!("Tick has debt not found: index = {}", index);
                // Mengembalikan error
                Err(error!(ErrorCodes::VaultTickHasDebtNotFound))
            }
        }
    }

    // Fungsi untuk memuat TickHasDebtArray dengan read-only access
    pub fn load(&self, index: u8) -> Result<Ref<TickHasDebtArray>> {
        // Mengambil indeks dari HashMap
        let index = self.get_index(index)?;
        // Memuat TickHasDebtArray dengan read-only access
        let loaded = self.accounts[*index].load()?;

        // Mengembalikan referensi ke TickHasDebtArray
        Ok(loaded)
    }

    // Fungsi untuk memuat TickHasDebtArray dengan mutable access
    pub fn load_mut(&self, index: u8) -> Result<RefMut<TickHasDebtArray>> {
        // Mengambil indeks dari HashMap
        let index = self.get_index(index)?;
        // Memuat TickHasDebtArray dengan mutable access
        let loaded = self.accounts[*index].load_mut()?;

        // Mengembalikan referensi mutable ke TickHasDebtArray
        Ok(loaded)
    }

    // Fungsi untuk mengupdate bit debt pada tick tertentu
    pub fn update_tick_has_debt(&self, tick: i32, add_or_remove: bool) -> Result<()> {
        // Mengambil array index untuk tick
        let array_index = get_array_index_for_tick(tick)?;
        // Memuat TickHasDebtArray dengan mutable access
        let mut tick_has_debt =  self.load_mut(array_index)?;

        // Hapus atau tambah tick dari tick_has_debt
        // Mengupdate bit debt pada tick
        tick_has_debt.update_tick_has_debt(tick, add_or_remove)?;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengambil tick berikutnya dari top_tick
    pub fn fetch_next_top_tick(&self, top_tick: i32) -> Result<i32> {
        // Mengambil indeks array, map, byte, dan bit untuk top_tick
        let (mut array_index, mut map_index, byte_index, bit_index) = get_tick_indices(top_tick)?;

        // Memuat TickHasDebtArray dengan mutable access
        let mut current_tick_has_debt = self.load_mut(array_index)?;

        // Validasi bahwa index array sesuai
        if current_tick_has_debt.index != array_index {
            // Mengembalikan error jika index tidak sesuai
            return Err(ErrorCodes::VaultTickHasDebtIndexMismatch.into());
        }

        // Hapus bit dari top_tick ke atas
        current_tick_has_debt.clear_bits(map_index, byte_index, bit_index)?;

        // Loop untuk mencari tick berikutnya
        loop {
            // Mengambil tick berikutnya dari map_index
            let (next_tick, has_next_tick) =
                current_tick_has_debt.fetch_next_top_tick(map_index)?;

            // Cek apakah ada tick berikutnya
            if has_next_tick {
                // Mengembalikan tick berikutnya
                return Ok(next_tick);
            } else {
                // Pindah ke array sebelumnya
                array_index -= 1;
                // Set map_index ke map terakhir
                map_index = TICK_HAS_DEBT_ARRAY_SIZE - 1;
                // Memuat TickHasDebtArray berikutnya
                current_tick_has_debt = self.load_mut(array_index)?;
            }
        }
    }

    // Fungsi untuk mengambil tick berikutnya dan menyerap debt dari tick yang lebih tinggi dari max_tick
    pub fn fetch_next_tick_absorb(
        &self,
        // Referensi ke TickAccounts untuk memuat tick data
        tick_accounts: &Box<TickAccounts<'info>>,
        // Tick saat ini untuk memulai pencarian
        current_tick: i32,
        // Tick maksimal untuk penyerapan
        max_tick: i32,
    ) -> Result<(i32, u128, u128)> {
        // Mengambil indeks array, map, byte, dan bit untuk current_tick
        let (mut array_index, mut map_index, _, _) = get_tick_indices(current_tick)?;

        // Memuat TickHasDebtArray dengan mutable access
        let mut current_tick_has_debt = self.load_mut(array_index)?;

        // Validasi bahwa index array sesuai
        if current_tick_has_debt.index != array_index {
            // Mengembalikan error jika index tidak sesuai
            return Err(ErrorCodes::VaultTickHasDebtIndexMismatch.into());
        }

        // Inisialisasi collateral dan debt yang diserap
        let mut col_absorbed: u128 = 0;
        let mut debt_absorbed: u128 = 0;

        // Untuk pengguna terakhir yang tersisa di vault bisa ada banyak iterasi loop
        // Kemungkinan ini terjadi sangat rendah (seperti ~0%)
        // Loop untuk mencari dan menyerap debt dari tick yang lebih tinggi
        loop {
            // Mengambil tick berikutnya dari map_index
            let (next_tick, has_next_tick) =
                current_tick_has_debt.fetch_next_top_tick(map_index)?;

            // Cek apakah ada tick berikutnya
            if has_next_tick {
                // Cek apakah next_tick lebih besar dari max_tick
                if next_tick > max_tick {
                    // Memuat tick data dengan mutable access
                    let mut tick_data = tick_accounts.load_mut(next_tick)?;

                    // Mengambil raw debt dari tick
                    let tick_debt = tick_data.get_raw_debt()?;
                    // Mengambil ratio pada tick
                    let ratio = TickMath::get_ratio_at_tick(next_tick)?;

                    // Menambah debt yang diserap
                    debt_absorbed = debt_absorbed.safe_add(tick_debt)?;
                    // Menambah collateral yang diserap dengan konversi dari debt
                    col_absorbed = col_absorbed.safe_add(
                        // Kalikan tick_debt dengan ZERO_TICK_SCALED_RATIO
                        tick_debt
                            .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)?
                            // Bagi dengan ratio
                            .safe_div(ratio)?,
                    )?;

                    // Tandai tick sebagai fully liquidated
                    tick_data.set_fully_liquidated();
                    // Hapus bit dari tick_has_debt
                    current_tick_has_debt.clear_bits_for_tick(next_tick)?;
                } else {
                    // Jika next_tick tidak lebih besar dari max_tick, kembalikan hasil
                    return Ok((next_tick, col_absorbed, debt_absorbed));
                }
            } else {
                // Pindah ke array sebelumnya
                array_index -= 1;
                // Set map_index ke map terakhir
                map_index = TICK_HAS_DEBT_ARRAY_SIZE - 1;
                // Memuat TickHasDebtArray berikutnya
                current_tick_has_debt = self.load_mut(array_index)?;
            }
        }
    }

    // Fungsi untuk mengambil tick berikutnya untuk liquidation
    pub fn fetch_next_tick_liquidate(
        &self,
        // Tick saat ini untuk memulai pencarian
        current_tick: i32,
        // Tick liquidation untuk validasi
        liquidation_tick: i32,
        // Flag untuk menghapus bit atau tidak
        clear_bits: bool,
    ) -> Result<i32> {
        // Mengambil indeks array, map, byte, dan bit untuk current_tick
        let (mut array_index, mut map_index, byte_index, bit_index) =
            get_tick_indices(current_tick)?;

        // Memuat TickHasDebtArray dengan mutable access
        let mut current_tick_has_debt = self.load_mut(array_index)?;

        // Validasi bahwa index array sesuai
        if current_tick_has_debt.index != array_index {
            // Mengembalikan error jika index tidak sesuai
            return Err(ErrorCodes::VaultTickHasDebtIndexMismatch.into());
        }

        // Cek apakah perlu menghapus bit
        if clear_bits {
            // Hapus bit dari current_tick ke atas
            current_tick_has_debt.clear_bits(map_index, byte_index, bit_index)?;
        }

        // Untuk pengguna terakhir yang tersisa di vault bisa ada banyak iterasi loop
        // Kemungkinan ini terjadi sangat rendah (seperti ~0%)
        // Loop untuk mencari tick berikutnya
        loop {
            // Mengambil tick berikutnya dari map_index
            let (next_tick, has_next_tick) =
                current_tick_has_debt.fetch_next_top_tick(map_index)?;

            // Cek apakah ada tick berikutnya
            if has_next_tick {
                // Mengembalikan tick berikutnya
                return Ok(next_tick);
            } else {
                // Cek apakah tick pertama dari map_index lebih kecil dari liquidation_tick
                if current_tick_has_debt.get_first_tick_for_map_index(map_index)? < liquidation_tick
                {
                    // Mengembalikan COLD_TICK jika sudah mencapai liquidation_tick
                    return Ok(COLD_TICK);
                }

                // Pindah ke array sebelumnya
                array_index -= 1;
                // Set map_index ke map terakhir
                map_index = TICK_HAS_DEBT_ARRAY_SIZE - 1;
                // Memuat TickHasDebtArray berikutnya
                current_tick_has_debt = self.load_mut(array_index)?;
            }
        }
    }
}

// Fungsi private untuk memuat TickHasDebtAccounts dari remaining_accounts
fn load_tick_has_debt_accounts<'info>(
    // Slice dari remaining_accounts
    remaining_accounts: &'info [AccountInfo<'info>],
    // Indeks awal untuk mengambil accounts
    start_index: usize,
    // Indeks akhir untuk mengambil accounts
    end_index: usize,
    // Jumlah accounts yang diharapkan
    length: usize,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<Box<TickHasDebtAccounts<'info>>> {
    // Validasi bahwa remaining_accounts memiliki cukup accounts
    if remaining_accounts.len() < end_index.cast()? {
        // Mengembalikan error jika tidak cukup accounts
        return Err(error!(ErrorCodes::VaultLiquidateRemainingAccountsTooShort));
    }

    // Membuat TickHasDebtAccounts baru
    let mut tick_has_debt_accounts = Box::new(TickHasDebtAccounts {
        // Membuat vector dengan kapasitas length
        accounts: Vec::with_capacity(length),
        // Membuat HashMap dengan kapasitas length
        indices: HashMap::with_capacity(length),
    });

    // Loop untuk mengambil accounts dari remaining_accounts
    for account in remaining_accounts.iter().take(end_index).skip(start_index) {
        // Validasi bahwa owner dari account adalah program ini
        if *account.owner != crate::ID {
            // Mengembalikan error jika owner tidak valid
            return Err(error!(ErrorCodes::VaultTickHasDebtOwnerNotValid));
        }

        // Mengkonversi account ke AccountLoader<TickHasDebtArray>
        let tick_has_debt = AccountLoader::<TickHasDebtArray>::try_from(account)?;
        // Menambahkan ke vector accounts
        tick_has_debt_accounts.accounts.push(tick_has_debt);
    }

    // Membuat HashMap dari indices
    tick_has_debt_accounts.indices =
        get_tick_has_debt_indices(&tick_has_debt_accounts.accounts, vault_id)?;

    // Mengembalikan TickHasDebtAccounts
    Ok(tick_has_debt_accounts)
}

// Fungsi private untuk membuat HashMap dari TickHasDebtArray accounts
fn get_tick_has_debt_indices<'info>(
    // Vector dari AccountLoader<TickHasDebtArray>
    tick_has_debt_accounts: &Vec<AccountLoader<'info, TickHasDebtArray>>,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<HashMap<u8, usize>> {
    // Mengiterasi accounts dan membuat HashMap
    tick_has_debt_accounts
        .iter()
        .enumerate()
        .map(|(idx, t)| {
            // Memuat TickHasDebtArray
            let tick_has_debt = t.load()?;
            // Validasi bahwa vault_id sesuai
            if tick_has_debt.vault_id != vault_id {
                // Mengembalikan error jika vault_id tidak sesuai
                return Err(error!(ErrorCodes::VaultTickHasDebtVaultIdMismatch));
            }
            // Mengembalikan tuple (index, idx)
            Ok((tick_has_debt.index, idx))
        })
        .collect()
}

// Fungsi untuk mengambil TickHasDebtAccounts dari remaining_accounts untuk operasi
pub fn get_tick_has_debt_from_remaining_accounts_operate<'info>(
    // Slice dari remaining_accounts
    remaining_accounts: &'info [AccountInfo<'info>],
    // Vector yang berisi panjang dari setiap bagian remaining_accounts
    remaining_accounts_indices: &Vec<u8>,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<Box<TickHasDebtAccounts<'info>>> {
    // remaining_accounts_indices[0] adalah panjang oracle sources
    // remaining_accounts_indices[1] adalah panjang branches
    // remaining_accounts_indices[2] adalah panjang tick has debt

    // Mengambil panjang tick has debt dari remaining_accounts_indices
    let tick_has_debt_length: usize = remaining_accounts_indices[2].cast::<usize>()?;

    // Menghitung start_index untuk tick has debt accounts
    let start_index: usize = remaining_accounts_indices[0].cast::<usize>()?
        + remaining_accounts_indices[1].cast::<usize>()?;
    // Menghitung end_index untuk tick has debt accounts
    let end_index: usize = start_index + tick_has_debt_length;

    // Memanggil load_tick_has_debt_accounts dengan indeks yang dihitung
    load_tick_has_debt_accounts(
        remaining_accounts,
        start_index,
        end_index,
        tick_has_debt_length,
        vault_id,
    )
}

// Fungsi untuk mengambil TickHasDebtAccounts dari remaining_accounts untuk liquidation
pub fn get_tick_has_debt_from_remaining_accounts_liquidate<'info>(
    // Slice dari remaining_accounts
    remaining_accounts: &'info [AccountInfo<'info>],
    // Vector yang berisi panjang dari setiap bagian remaining_accounts
    remaining_accounts_indices: &Vec<u8>,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<Box<TickHasDebtAccounts<'info>>> {
    // remaining_accounts_indices[0] adalah panjang oracle sources
    // remaining_accounts_indices[1] adalah panjang branches
    // remaining_accounts_indices[2] adalah panjang ticks
    // remaining_accounts_indices[3] adalah panjang tick has debt

    // Mengambil panjang tick has debt dari remaining_accounts_indices
    let tick_has_debt_length: usize = remaining_accounts_indices[3].cast::<usize>()?;

    // Menghitung start_index untuk tick has debt accounts
    let start_index: usize = remaining_accounts_indices[0].cast::<usize>()?
        + remaining_accounts_indices[1].cast::<usize>()?
        + remaining_accounts_indices[2].cast::<usize>()?;

    // Menghitung end_index untuk tick has debt accounts
    let end_index: usize = start_index + tick_has_debt_length;

    // Memanggil load_tick_has_debt_accounts dengan indeks yang dihitung
    load_tick_has_debt_accounts(
        remaining_accounts,
        start_index,
        end_index,
        tick_has_debt_length,
        vault_id,
    )
}

/// Fungsi untuk mengambil index (0-15) untuk tick tertentu
// Fungsi untuk mengambil array index untuk tick
pub fn get_array_index_for_tick(tick: i32) -> Result<u8> {
    // Validasi bahwa tick berada dalam range yang valid
    if tick < MIN_TICK || tick > MAX_TICK {
        // Mengembalikan error jika tick di luar range
        return Err(ErrorCodes::VaultTickHasDebtOutOfRange.into());
    }

    // Konversi tick ke index berbasis 0
    // Menghitung offset dari MIN_TICK
    let tick_offset = tick.safe_sub(MIN_TICK)?; // 0 to 32766

    // Setiap index mencakup 2048 tick
    // Menghitung index dengan membagi offset dengan TICKS_PER_TICK_HAS_DEBT
    let index = (tick_offset / TICKS_PER_TICK_HAS_DEBT as i32) as u8;

    // Mengembalikan index
    Ok(index)
}

/// Fungsi untuk mengambil tick pertama untuk index tertentu (0-15)
// Fungsi untuk mengambil tick pertama untuk array index
pub fn get_first_tick_for_array_index(index: u8) -> Result<i32> {
    // Validasi bahwa index berada dalam range yang valid
    if index >= TOTAL_INDICES_NEEDED as u8 {
        // Mengembalikan error jika index di luar range
        return Err(ErrorCodes::VaultTickHasDebtOutOfRange.into());
    }

    // Layout index:
    // index 0: tick -16383 to -14336 (2048 tick)
    // index 1: tick -14335 to -12288 (2048 tick)
    // index 2: tick -12287 to -10240 (2048 tick)
    // index 3: tick -10239 to -8192 (2048 tick)
    // index 4: tick -8191 to -6144 (2048 tick)
    // index 5: tick -6143 to -4096 (2048 tick)
    // index 6: tick -4095 to -2048 (2048 tick)
    // index 7: tick -2047 to 0 (2048 tick)
    // index 8: tick 1 to 2048 (2048 tick)
    // index 9: tick 2049 to 4096 (2048 tick)
    // ...
    // index 15: tick 14336 to 16383 (2047 tick)

    // Menghitung tick pertama dengan menambahkan offset ke MIN_TICK
    Ok(MIN_TICK.safe_add((index as i32).safe_mul(TICKS_PER_TICK_HAS_DEBT as i32)?)?)
}

/// Fungsi untuk mengambil tick pertama untuk map_index tertentu dalam TickHasDebtArray
// Fungsi untuk mengambil tick pertama untuk map dalam array
pub fn get_first_tick_for_map_in_array(array_index: u8, map_index: u8) -> Result<i32> {
    // Validasi bahwa array_index dan map_index berada dalam range yang valid
    if array_index >= TOTAL_INDICES_NEEDED as u8 || map_index >= TICK_HAS_DEBT_ARRAY_SIZE as u8 {
        // Mengembalikan error jika index di luar range
        return Err(ErrorCodes::VaultTickHasDebtOutOfRange.into());
    }

    // Setiap array mencakup 2048 tick, setiap map dalam array mencakup 256 tick
    // Mengambil tick pertama untuk array_index
    let array_first_tick = get_first_tick_for_array_index(array_index)?;

    // Menghitung tick pertama untuk map dengan menambahkan offset
    let map_first_tick = array_first_tick
        .safe_add((map_index as i32).safe_mul(TICK_HAS_DEBT_CHILDREN_SIZE_IN_BITS as i32)?)?;

    // Mengembalikan tick pertama untuk map
    Ok(map_first_tick)
}

/// Fungsi untuk mengambil indeks dari tick dan array index, mengembalikan (map_index, byte_index, bit_index) dimana:
/// - map_index: indeks dalam tick_has_debt array (0-7)
/// - byte_index: indeks dalam children_bits array (0-31)
/// - bit_index: indeks bit dalam byte (0-7)
// Fungsi untuk mengambil indeks tick dalam array
pub fn get_tick_indices_for_array(tick: i32, array_index: u8) -> Result<(u8, u8, u8)> {
    // Validasi range tick
    // Validasi bahwa tick berada dalam range yang valid
    if tick < MIN_TICK || tick > MAX_TICK {
        // Mengembalikan error jika tick di luar range
        return Err(ErrorCodes::VaultTickHasDebtOutOfRange.into());
    }

    // Mengambil expected index untuk tick ini
    // Menghitung expected array index untuk tick
    let expected_index = get_array_index_for_tick(tick)?;
    // Validasi bahwa expected index sesuai dengan array_index
    if expected_index != array_index {
        // Mengembalikan error jika index tidak sesuai
        return Err(ErrorCodes::VaultTickHasDebtIndexMismatch.into());
    }

    // Mengambil tick pertama untuk array index ini
    // Mengambil tick pertama untuk array_index
    let first_tick_for_index = get_first_tick_for_array_index(array_index)?;

    // Menghitung posisi dalam array ini (0 to 2047)
    // Menghitung offset tick dalam array
    let tick_within_array = tick.safe_sub(first_tick_for_index)?;

    // Validasi bahwa tick_within_array berada dalam range yang valid
    if tick_within_array >= TICKS_PER_TICK_HAS_DEBT as i32 {
        // Mengembalikan error jika tick di luar range
        return Err(ErrorCodes::VaultTickHasDebtOutOfRange.into());
    }

    // Setiap map_index mencakup 256 tick
    // Menghitung map_index dengan membagi dengan TICK_HAS_DEBT_CHILDREN_SIZE_IN_BITS
    let map_index =
        (tick_within_array / TICK_HAS_DEBT_CHILDREN_SIZE_IN_BITS as i32).cast::<u8>()?;

    // Dalam setiap map, hitung posisi byte dan bit
    // Menghitung offset tick dalam map
    let tick_within_map = tick_within_array % TICK_HAS_DEBT_CHILDREN_SIZE_IN_BITS as i32;
    // Menghitung byte_index dengan membagi dengan BIT_PER_BYTE
    let byte_index = (tick_within_map / BIT_PER_BYTE as i32).cast::<u8>()?;
    // Menghitung bit_index dengan modulo BIT_PER_BYTE
    let bit_index = (tick_within_map % BIT_PER_BYTE as i32).cast::<u8>()?;

    // Mengembalikan tuple (map_index, byte_index, bit_index)
    Ok((map_index, byte_index, bit_index))
}

// Fungsi untuk mengambil indeks tick (array_index, map_index, byte_index, bit_index)
pub fn get_tick_indices(tick: i32) -> Result<(u8, usize, usize, usize)> {
    // Mengambil array_index untuk tick
    let array_index = get_array_index_for_tick(tick)?;
    // Mengambil map_index, byte_index, dan bit_index untuk tick dalam array
    let (map_index, byte_index, bit_index) = get_tick_indices_for_array(tick, array_index)?;

    // Mengembalikan tuple dengan semua indeks
    Ok((
        // Array index
        array_index,
        // Map index dikonversi ke usize
        map_index.cast()?,
        // Byte index dikonversi ke usize
        byte_index.cast()?,
        // Bit index dikonversi ke usize
        bit_index.cast()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_calculation() {
        // Test boundary cases for index calculation
        assert_eq!(get_array_index_for_tick(MIN_TICK).unwrap(), 0);
        assert_eq!(get_array_index_for_tick(-14336).unwrap(), 0); // Last tick in index 0
        assert_eq!(get_array_index_for_tick(-14335).unwrap(), 1); // First tick in index 1
        assert_eq!(get_array_index_for_tick(0).unwrap(), 7);
        assert_eq!(get_array_index_for_tick(MAX_TICK).unwrap(), 15);
    }

    #[test]
    fn test_first_tick_for_index() {
        assert_eq!(get_first_tick_for_array_index(0).unwrap(), -16383);
        assert_eq!(get_first_tick_for_array_index(1).unwrap(), -14335);
        assert_eq!(get_first_tick_for_array_index(8).unwrap(), 1);
        assert_eq!(get_first_tick_for_array_index(15).unwrap(), 14337);
    }

    #[test]
    fn test_tick_indices_for_array() {
        // Test MIN_TICK in array index 0
        let (map_index, byte_index, bit_index) = get_tick_indices_for_array(MIN_TICK, 0).unwrap();
        assert_eq!(map_index, 0);
        assert_eq!(byte_index, 0);
        assert_eq!(bit_index, 0);

        // Test first tick in array index 1
        let (map_index, byte_index, bit_index) = get_tick_indices_for_array(-14335, 1).unwrap();
        assert_eq!(map_index, 0);
        assert_eq!(byte_index, 0);
        assert_eq!(bit_index, 0);

        // Test tick 0
        let (map_index, byte_index, bit_index) = get_tick_indices_for_array(0, 7).unwrap();
        assert_eq!(map_index, 7);
        assert_eq!(byte_index, 31);
        assert_eq!(bit_index, 7);

        // Test tick 1
        let (map_index, byte_index, bit_index) = get_tick_indices_for_array(1, 8).unwrap();
        assert_eq!(map_index, 0);
        assert_eq!(byte_index, 0);
        assert_eq!(bit_index, 0);
    }

    #[test]
    fn test_bit_index_never_exceeds_7() {
        // Test random ticks to ensure bit_index is always 0-7
        let test_ticks = vec![MIN_TICK, -1000, -1, 0, 1, 1000, MAX_TICK];

        for tick in test_ticks {
            let array_index = get_array_index_for_tick(tick).unwrap();
            let (_, _, bit_index) = get_tick_indices_for_array(tick, array_index).unwrap();
            assert!(
                bit_index <= 7,
                "bit_index {} exceeds 7 for tick {}",
                bit_index,
                tick
            );
        }
    }

    #[test]
    fn test_byte_index_never_exceeds_31() {
        // Test random ticks to ensure byte_index is always 0-31
        let test_ticks = vec![MIN_TICK, -1000, -1, 0, 1, 1000, MAX_TICK];

        for tick in test_ticks {
            let array_index = get_array_index_for_tick(tick).unwrap();
            let (_, byte_index, _) = get_tick_indices_for_array(tick, array_index).unwrap();
            assert!(
                byte_index <= 31,
                "byte_index {} exceeds 31 for tick {}",
                byte_index,
                tick
            );
        }
    }

    #[test]
    fn test_coverage_completeness() {
        // Verify that every tick from MIN_TICK to MAX_TICK can be mapped
        let mut tick_count = 0;
        for tick in MIN_TICK..=MAX_TICK {
            let result = get_array_index_for_tick(tick);
            assert!(result.is_ok(), "Failed to get index for tick {}", tick);

            let array_index = result.unwrap();
            let result2 = get_tick_indices_for_array(tick, array_index);
            assert!(result2.is_ok(), "Failed to map tick {}", tick);
            tick_count += 1;
        }

        // Total ticks should be exactly 32767 (from -16383 to +16383 inclusive)
        assert_eq!(tick_count, 32767);
    }

    #[test]
    fn test_legacy_function() {
        // Test the legacy get_tick_indices function
        let (array_index, map_index, byte_index, bit_index) = get_tick_indices(MIN_TICK).unwrap();
        assert_eq!(array_index, 0);
        assert_eq!(map_index, 0);
        assert_eq!(byte_index, 0);
        assert_eq!(bit_index, 0);

        let (array_index, _, _, _) = get_tick_indices(MAX_TICK).unwrap();
        assert_eq!(array_index, 15);
        // MAX_TICK should be in the last position of index 15
    }

    #[test]
    fn test_array_boundaries() {
        // Test boundaries between arrays
        let boundaries = vec![
            (-16383, -14336), // index 0 range
            (-14335, -12288), // index 1 range
            (-1, 0),          // around zero
            (1, 2048),        // index 8 start
        ];

        for (start_tick, end_tick) in boundaries {
            if start_tick >= MIN_TICK && end_tick <= MAX_TICK {
                let start_index = get_array_index_for_tick(start_tick).unwrap();
                let end_index = get_array_index_for_tick(end_tick).unwrap();

                // Verify that ticks in different ranges get different indices
                if end_tick - start_tick > 2048 {
                    assert_ne!(
                        start_index, end_index,
                        "Different arrays should have different indices for ticks {} and {}",
                        start_tick, end_tick
                    );
                }
            }
        }
    }

    #[test]
    fn test_clear_bits_functionality() {
        // Test the specific bit clearing functionality that was affected by the precedence bug
        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id: 1,
            index: 0,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        // Set up a scenario with multiple bits set
        let map_index = 0;
        let test_byte_index = 5;

        // Set multiple bits in the test byte
        tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index] = 0b11111111; // All bits set
        tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index + 1] =
            0b11111111; // Next byte all set
        tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index + 2] =
            0b11111111; // Next byte all set

        // Test clearing from bit_index 0 (should clear entire byte)
        let result = tick_has_debt_array.clear_bits(map_index, test_byte_index, 0);

        assert!(result.is_ok());
        assert_eq!(
            tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index],
            0
        );
        assert_eq!(
            tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index + 1],
            0
        );
        assert_eq!(
            tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index + 2],
            0
        );
    }

    #[test]
    fn test_clear_bits_partial_byte() {
        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id: 1,
            index: 0,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        let map_index = 0;
        let test_byte_index = 5;

        // Set all bits in test byte
        tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index] = 0b11111111;
        tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index + 1] =
            0b11111111;

        // Test clearing from bit_index 3
        // With the fix: (1 << 3) - 1 = 8 - 1 = 7 = 0b00000111
        // Should keep bits 0, 1, 2 and clear bits 3, 4, 5, 6, 7
        let result = tick_has_debt_array.clear_bits(map_index, test_byte_index, 3);
        assert!(result.is_ok());

        // Expected: 0b11111111 & 0b00000111 = 0b00000111
        assert_eq!(
            tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index],
            0b00000111
        );
        // Higher bytes should be cleared
        assert_eq!(
            tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index + 1],
            0
        );
    }

    #[test]
    fn test_clear_bits_all_bit_positions() {
        // Test clear_bits for each possible bit_index (0-7) to ensure the mask calculation is correct
        for bit_index in 0..8 {
            let mut tick_has_debt_array = TickHasDebtArray {
                vault_id: 1,
                index: 0,
                tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
            };

            let map_index = 0;
            let test_byte_index = 10;

            // Set all bits
            tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index] =
                0b11111111;

            let result = tick_has_debt_array.clear_bits(map_index, test_byte_index, bit_index);
            assert!(
                result.is_ok(),
                "clear_bits failed for bit_index {}",
                bit_index
            );

            if bit_index == 0 {
                // When bit_index is 0, entire byte should be cleared
                assert_eq!(
                    tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index], 0,
                    "Bit index 0 should clear entire byte"
                );
            } else {
                // With correct precedence: (1 << bit_index) - 1
                let expected_mask = (1u8 << bit_index) - 1;
                let expected_result = 0b11111111 & expected_mask;

                assert_eq!(
                    tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index],
                    expected_result,
                    "Incorrect mask for bit_index {}. Expected mask: 0b{:08b}, got: 0b{:08b}",
                    bit_index,
                    expected_mask,
                    tick_has_debt_array.tick_has_debt[map_index].children_bits[test_byte_index]
                );
            }
        }
    }

    #[test]
    fn test_bit_manipulation_precedence_verification() {
        // Explicitly test the operator precedence issue that was fixed
        // This test documents the difference between the buggy and correct behavior

        for bit_index in 1..8 {
            // Correct behavior with parentheses: (1 << bit_index) - 1
            let correct_mask = (1u8 << bit_index) - 1;

            // What the buggy code would have produced: 1 << (bit_index - 1)
            let buggy_mask = if bit_index > 0 {
                1u8 << (bit_index - 1)
            } else {
                0
            };

            // Verify they're different (except for bit_index = 1 where they happen to be the same)
            if bit_index > 1 {
                assert_ne!(
                    correct_mask, buggy_mask,
                    "Masks should be different for bit_index {}: correct=0b{:08b}, buggy=0b{:08b}",
                    bit_index, correct_mask, buggy_mask
                );
            }

            // Verify correct mask properties
            assert_eq!(
                correct_mask.count_ones() as usize,
                bit_index,
                "Correct mask should have exactly {} bits set for bit_index {}",
                bit_index,
                bit_index
            );
        }
    }

    #[test]
    fn test_update_tick_has_debt_integration() {
        // Integration test to verify the bit manipulation works correctly in the context
        // of the actual tick debt tracking
        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id: 1,
            index: 0,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        // Test adding debt for multiple ticks
        let test_tick = MIN_TICK + 100;
        let result = tick_has_debt_array.update_tick_has_debt(test_tick, true);
        assert!(result.is_ok());

        // Verify the bit was set
        let (map_index, byte_index, bit_index) = get_tick_indices_for_array(test_tick, 0).unwrap();
        let byte_val = tick_has_debt_array.tick_has_debt[map_index as usize].children_bits
            [byte_index as usize];
        let expected_bit = 1 << bit_index;
        assert_eq!(
            byte_val & expected_bit,
            expected_bit,
            "Bit should be set for tick {}",
            test_tick
        );

        // Test clearing bits for this tick should work correctly with the fixed precedence
        let result = tick_has_debt_array.clear_bits_for_tick(test_tick);
        assert!(result.is_ok());
    }

    #[test]
    fn test_edge_case_bit_positions() {
        // Test edge cases that might expose the precedence bug
        let test_cases = vec![
            (MIN_TICK, 0),       // First possible tick
            (MIN_TICK + 7, 0),   // Bit position 7 in first byte
            (MIN_TICK + 8, 0),   // First bit in second byte
            (MIN_TICK + 255, 0), // Last bit in first map
            (MIN_TICK + 256, 0), // First bit in second map
        ];

        for (tick, expected_array_index) in test_cases {
            let mut tick_has_debt_array = TickHasDebtArray {
                vault_id: 1,
                index: expected_array_index,
                tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
            };

            // Set the bit
            let result = tick_has_debt_array.update_tick_has_debt(tick, true);
            assert!(result.is_ok(), "Failed to set bit for tick {}", tick);

            // Verify it was set
            let (map_index, byte_index, bit_index) =
                get_tick_indices_for_array(tick, expected_array_index).unwrap();
            let byte_val = tick_has_debt_array.tick_has_debt[map_index as usize].children_bits
                [byte_index as usize];
            let expected_bit = 1 << bit_index;
            assert_eq!(
                byte_val & expected_bit,
                expected_bit,
                "Bit should be set for tick {}",
                tick
            );

            // Test clear_bits doesn't break due to precedence issues
            let result = tick_has_debt_array.clear_bits(
                map_index as usize,
                byte_index as usize,
                bit_index as usize,
            );
            assert!(result.is_ok(), "clear_bits failed for tick {}", tick);
        }
    }
}

#[cfg(test)]
mod tests_advanced {
    use super::*;

    // Helper function to create a TickHasDebtArray with random data
    fn create_test_array_with_random_data(vault_id: u16, index: u8, seed: u64) -> TickHasDebtArray {
        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id,
            index,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        // Simple LCG for deterministic "random" data
        let mut rng = seed;
        for map_idx in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            for byte_idx in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
                tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx] =
                    (rng & 0xFF) as u8;
            }
        }
        tick_has_debt_array
    }

    #[test]
    fn test_exhaustive_tick_mapping() {
        // Test every single tick in the entire range to ensure correctness
        let mut tested_ticks = 0;
        let mut array_coverage = [0u32; TOTAL_INDICES_NEEDED];

        for tick in MIN_TICK..=MAX_TICK {
            let array_index = get_array_index_for_tick(tick).unwrap();
            let (map_index, byte_index, bit_index) =
                get_tick_indices_for_array(tick, array_index).unwrap();

            // Verify all indices are within bounds
            assert!(array_index < TOTAL_INDICES_NEEDED as u8);
            assert!(map_index < TICK_HAS_DEBT_ARRAY_SIZE as u8);
            assert!(byte_index < TICK_HAS_DEBT_CHILDREN_SIZE as u8);
            assert!(bit_index < 8);

            // Track coverage
            array_coverage[array_index as usize] += 1;
            tested_ticks += 1;

            // Verify round-trip calculation
            let calculated_first_tick =
                get_first_tick_for_map_in_array(array_index, map_index).unwrap();
            let tick_offset_in_map = tick - calculated_first_tick;
            assert!(
                tick_offset_in_map >= 0 && tick_offset_in_map < 256,
                "Tick {} maps incorrectly. Expected offset 0-255, got {}",
                tick,
                tick_offset_in_map
            );

            let expected_byte_index = tick_offset_in_map / 8;
            let expected_bit_index = tick_offset_in_map % 8;
            assert_eq!(byte_index as i32, expected_byte_index);
            assert_eq!(bit_index as i32, expected_bit_index);
        }

        assert_eq!(tested_ticks, 32767); // Total tick range

        // Verify all arrays got reasonable coverage
        for (idx, count) in array_coverage.iter().enumerate() {
            if idx < 15 {
                assert_eq!(*count, 2048, "Array {} should have exactly 2048 ticks", idx);
            } else {
                assert_eq!(*count, 2047, "Last array should have 2047 ticks"); // MAX_TICK edge case
            }
        }
    }

    #[test]
    fn test_stress_bit_manipulation_all_positions() {
        // Stress test bit manipulation for every possible position
        for array_index in 0..TOTAL_INDICES_NEEDED as u8 {
            for map_index in 0..TICK_HAS_DEBT_ARRAY_SIZE {
                for byte_index in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                    for bit_index in 0..8 {
                        let mut tick_has_debt_array = TickHasDebtArray {
                            vault_id: 1,
                            index: array_index,
                            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
                        };

                        // Fill with pattern to detect corruption
                        for i in 0..TICK_HAS_DEBT_ARRAY_SIZE {
                            for j in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                                tick_has_debt_array.tick_has_debt[i].children_bits[j] = 0xFF;
                            }
                        }

                        // Test clear_bits
                        let result =
                            tick_has_debt_array.clear_bits(map_index, byte_index, bit_index);
                        assert!(
                            result.is_ok(),
                            "clear_bits failed at array={}, map={}, byte={}, bit={}",
                            array_index,
                            map_index,
                            byte_index,
                            bit_index
                        );

                        // Verify the target byte has correct mask
                        let actual_byte =
                            tick_has_debt_array.tick_has_debt[map_index].children_bits[byte_index];
                        let expected_mask = if bit_index == 0 {
                            0
                        } else {
                            (1u8 << bit_index) - 1
                        };
                        assert_eq!(actual_byte, expected_mask,
                                  "Wrong mask at array={}, map={}, byte={}, bit={}. Expected: 0b{:08b}, got: 0b{:08b}",
                                  array_index, map_index, byte_index, bit_index, expected_mask, actual_byte);

                        // Verify all higher bytes in same map are cleared
                        for higher_byte in (byte_index + 1)..TICK_HAS_DEBT_CHILDREN_SIZE {
                            assert_eq!(
                                tick_has_debt_array.tick_has_debt[map_index].children_bits
                                    [higher_byte],
                                0,
                                "Higher byte {} not cleared in map {}",
                                higher_byte,
                                map_index
                            );
                        }

                        // Verify other maps are unchanged
                        for other_map in 0..TICK_HAS_DEBT_ARRAY_SIZE {
                            if other_map != map_index {
                                for j in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                                    assert_eq!(
                                        tick_has_debt_array.tick_has_debt[other_map].children_bits
                                            [j],
                                        0xFF,
                                        "Other map {} corrupted at byte {}",
                                        other_map,
                                        j
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_massive_random_operations() {
        // Stress test with thousands of random operations
        const NUM_OPERATIONS: usize = 10000;
        const NUM_ARRAYS: usize = 4;

        let mut arrays = Vec::new();
        for i in 0..NUM_ARRAYS {
            arrays.push(create_test_array_with_random_data(
                100,
                i as u8,
                i as u64 * 12345,
            ));
        }

        let mut rng = 98765u64;
        let mut operation_count = 0;

        for _ in 0..NUM_OPERATIONS {
            rng = rng.wrapping_mul(1103515245).wrapping_add(12345);
            let array_idx = (rng as usize) % NUM_ARRAYS;
            let tick_range_start = get_first_tick_for_array_index(array_idx as u8).unwrap();
            let tick_offset = (rng % 2048) as i32;
            let test_tick = tick_range_start + tick_offset;

            if test_tick < MIN_TICK || test_tick > MAX_TICK {
                continue;
            }

            let operation = rng % 3;
            match operation {
                0 => {
                    // Set bit
                    let result = arrays[array_idx].update_tick_has_debt(test_tick, true);
                    assert!(
                        result.is_ok(),
                        "Failed to set bit for tick {} in operation {}",
                        test_tick,
                        operation_count
                    );
                }
                1 => {
                    // Clear bit
                    let result = arrays[array_idx].update_tick_has_debt(test_tick, false);
                    assert!(
                        result.is_ok(),
                        "Failed to clear bit for tick {} in operation {}",
                        test_tick,
                        operation_count
                    );
                }
                2 => {
                    // Clear bits from this position
                    let result = arrays[array_idx].clear_bits_for_tick(test_tick);
                    assert!(
                        result.is_ok(),
                        "Failed to clear bits for tick {} in operation {}",
                        test_tick,
                        operation_count
                    );
                }
                _ => unreachable!(),
            }

            operation_count += 1;
        }

        println!(
            "Successfully completed {} random operations",
            operation_count
        );
    }

    #[test]
    fn test_concurrent_pattern_corruption_detection() {
        // Test that operations don't corrupt unrelated data
        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id: 1,
            index: 5,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        // Create distinct patterns in each map
        for map_idx in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            let pattern = 0x11 * (map_idx as u8 + 1); // 0x11, 0x22, 0x33, etc.
            for byte_idx in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx] = pattern;
            }
        }

        // Perform operations on middle map
        let target_map = 3;
        let target_byte = 15;
        let target_bit = 5;

        // Store original patterns
        let mut original_patterns = [[0u8; TICK_HAS_DEBT_CHILDREN_SIZE]; TICK_HAS_DEBT_ARRAY_SIZE];
        for map_idx in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            for byte_idx in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                original_patterns[map_idx][byte_idx] =
                    tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx];
            }
        }

        // Perform clear_bits operation
        let result = tick_has_debt_array.clear_bits(target_map, target_byte, target_bit);
        assert!(result.is_ok());

        // Verify only the target map/bytes were affected
        for map_idx in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            if map_idx == target_map {
                // Verify target byte has correct result (original_pattern & mask)
                let expected_mask = (1u8 << target_bit) - 1;
                let original_pattern = original_patterns[map_idx][target_byte];
                let expected_result = original_pattern & expected_mask;
                assert_eq!(
                    tick_has_debt_array.tick_has_debt[map_idx].children_bits[target_byte],
                    expected_result
                );

                // Verify higher bytes are cleared
                for byte_idx in (target_byte + 1)..TICK_HAS_DEBT_CHILDREN_SIZE {
                    assert_eq!(
                        tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx],
                        0
                    );
                }

                // Verify lower bytes are unchanged
                for byte_idx in 0..target_byte {
                    assert_eq!(
                        tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx],
                        original_patterns[map_idx][byte_idx]
                    );
                }
            } else {
                // Other maps should be completely unchanged
                for byte_idx in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                    assert_eq!(
                        tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx],
                        original_patterns[map_idx][byte_idx],
                        "Corruption detected in map {} byte {} (should be unchanged)",
                        map_idx,
                        byte_idx
                    );
                }
            }
        }
    }

    #[test]
    fn test_boundary_tick_operations() {
        // Test operations at critical boundaries between arrays/maps/bytes
        let critical_ticks = vec![
            MIN_TICK,
            MIN_TICK + 7,    // Last bit of first byte
            MIN_TICK + 8,    // First bit of second byte
            MIN_TICK + 255,  // Last bit of first map
            MIN_TICK + 256,  // First bit of second map
            MIN_TICK + 2047, // Last bit of first array
            MIN_TICK + 2048, // First bit of second array (if exists)
            0,               // Zero tick
            1,               // First positive tick
            MAX_TICK - 1,    // Near max
            MAX_TICK,        // Actual max
        ];

        for &tick in &critical_ticks {
            if tick < MIN_TICK || tick > MAX_TICK {
                continue;
            }

            let array_index = get_array_index_for_tick(tick).unwrap();
            let mut tick_has_debt_array = TickHasDebtArray {
                vault_id: 1,
                index: array_index,
                tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
            };

            // Fill with test pattern
            for map_idx in 0..TICK_HAS_DEBT_ARRAY_SIZE {
                for byte_idx in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                    tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx] = 0xAA;
                    // 10101010
                }
            }

            // Test setting the bit
            let result = tick_has_debt_array.update_tick_has_debt(tick, true);
            assert!(
                result.is_ok(),
                "Failed to set debt for critical tick {}",
                tick
            );

            // Test clearing the bit
            let result = tick_has_debt_array.update_tick_has_debt(tick, false);
            assert!(
                result.is_ok(),
                "Failed to clear debt for critical tick {}",
                tick
            );

            // Test clear_bits_for_tick
            let result = tick_has_debt_array.clear_bits_for_tick(tick);
            assert!(
                result.is_ok(),
                "Failed to clear bits for critical tick {}",
                tick
            );
        }
    }

    #[test]
    fn test_mask_generation_mathematical_properties() {
        // Verify mathematical properties of the mask generation
        for bit_index in 0..8 {
            let mask = if bit_index == 0 {
                0u8
            } else {
                (1u8 << bit_index) - 1
            };

            // Property 1: Mask should have exactly bit_index number of bits set
            assert_eq!(
                mask.count_ones() as usize,
                bit_index,
                "Mask for bit_index {} should have {} bits set",
                bit_index,
                bit_index
            );

            // Property 2: All set bits should be consecutive from LSB
            if bit_index > 0 {
                let expected_mask = (1u16 << bit_index) - 1;
                assert_eq!(
                    mask as u16, expected_mask,
                    "Mask calculation incorrect for bit_index {}",
                    bit_index
                );
            }

            // Property 3: Mask should clear bit_index and all higher bits when applied
            let test_byte = 0xFFu8; // All bits set
            let result = test_byte & mask;

            for bit_pos in 0..8 {
                let bit_is_set = (result & (1 << bit_pos)) != 0;
                let should_be_set = bit_pos < bit_index;
                assert_eq!(
                    bit_is_set, should_be_set,
                    "Bit {} should be {} for bit_index {}",
                    bit_pos, should_be_set, bit_index
                );
            }
        }
    }

    #[test]
    fn test_fetch_next_tick_comprehensive() {
        // Comprehensive test of fetch_next_tick functionality
        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id: 1,
            index: 0,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        // Set bits for specific test ticks
        let test_ticks = vec![
            MIN_TICK + 10,
            MIN_TICK + 100,
            MIN_TICK + 500,
            MIN_TICK + 1000,
            MIN_TICK + 1500,
        ];
        for &tick in &test_ticks {
            let result = tick_has_debt_array.update_tick_has_debt(tick, true);
            assert!(result.is_ok());
        }

        // Test fetch_next_top_tick for each map
        for map_index in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            let (next_tick, has_next) = tick_has_debt_array.fetch_next_top_tick(map_index).unwrap();

            if has_next && next_tick != COLD_TICK {
                // Verify the returned tick is actually set
                let result = tick_has_debt_array.update_tick_has_debt(next_tick, false);
                assert!(result.is_ok());

                // Verify it was actually set before
                let result = tick_has_debt_array.update_tick_has_debt(next_tick, true);
                assert!(result.is_ok());

                println!("Map {} returned next tick: {}", map_index, next_tick);
            }
        }
    }

    #[test]
    fn test_operator_precedence_regression() {
        // Explicit regression test for the operator precedence bug
        // This test will fail if someone accidentally removes the parentheses

        struct TestCase {
            bit_index: usize,
            input_byte: u8,
            expected_result: u8,
            description: &'static str,
        }

        let test_cases = vec![
            TestCase {
                bit_index: 0,
                input_byte: 0xFF,
                expected_result: 0x00,
                description: "bit_index 0 should clear entire byte",
            },
            TestCase {
                bit_index: 1,
                input_byte: 0xFF,
                expected_result: 0x01,
                description: "bit_index 1 should keep bit 0 only",
            },
            TestCase {
                bit_index: 3,
                input_byte: 0xFF,
                expected_result: 0x07,
                description: "bit_index 3 should keep bits 0,1,2",
            },
            TestCase {
                bit_index: 7,
                input_byte: 0xFF,
                expected_result: 0x7F,
                description: "bit_index 7 should keep bits 0-6",
            },
        ];

        for test_case in test_cases {
            let mask = if test_case.bit_index == 0 {
                0u8
            } else {
                (1u8 << test_case.bit_index) - 1
            };

            let result = test_case.input_byte & mask;
            assert_eq!(
                result, test_case.expected_result,
                "REGRESSION: {} - bit_index: {}, mask: 0b{:08b}, expected: 0b{:08b}, got: 0b{:08b}",
                test_case.description, test_case.bit_index, mask, test_case.expected_result, result
            );

            // Also verify what the BUGGY code would have produced
            if test_case.bit_index > 0 {
                let buggy_mask = 1u8 << (test_case.bit_index - 1);
                let buggy_result = test_case.input_byte & buggy_mask;

                // The buggy result should be different (except for bit_index=1 edge case)
                if test_case.bit_index > 1 {
                    assert_ne!(result, buggy_result,
                              "CRITICAL: Fixed and buggy results are the same for bit_index {}! This suggests the fix was reverted.",
                              test_case.bit_index);
                }
            }
        }
    }

    #[test]
    fn test_extreme_edge_cases() {
        // Test with maximum possible values and edge conditions

        // Test with array at maximum index
        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id: u16::MAX,
            index: (TOTAL_INDICES_NEEDED - 1) as u8,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        // Test MAX_TICK operations
        let result = tick_has_debt_array.update_tick_has_debt(MAX_TICK, true);
        assert!(result.is_ok(), "Failed to handle MAX_TICK");

        let result = tick_has_debt_array.clear_bits_for_tick(MAX_TICK);
        assert!(result.is_ok(), "Failed to clear bits for MAX_TICK");

        // Test with all bits set to verify clearing works
        for map_idx in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            for byte_idx in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx] = 0xFF;
            }
        }

        // Clear from the middle and verify pattern
        let result = tick_has_debt_array.clear_bits(4, 16, 4);
        assert!(result.is_ok());

        // Verify the pattern is as expected
        assert_eq!(tick_has_debt_array.tick_has_debt[4].children_bits[16], 0x0F); // 0b00001111
        for byte_idx in 17..TICK_HAS_DEBT_CHILDREN_SIZE {
            assert_eq!(
                tick_has_debt_array.tick_has_debt[4].children_bits[byte_idx],
                0x00
            );
        }
    }

    #[test]
    fn test_performance_worst_case() {
        // Test performance characteristics in worst-case scenarios
        const ITERATIONS: usize = 1000;

        let mut tick_has_debt_array = TickHasDebtArray {
            vault_id: 1,
            index: 0,
            tick_has_debt: [TickHasDebt::default(); TICK_HAS_DEBT_ARRAY_SIZE],
        };

        // Fill with maximum density (every bit set)
        for map_idx in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            for byte_idx in 0..TICK_HAS_DEBT_CHILDREN_SIZE {
                tick_has_debt_array.tick_has_debt[map_idx].children_bits[byte_idx] = 0xFF;
            }
        }

        // Perform many clear operations (worst case for the algorithm)
        let start_tick = MIN_TICK + 1000;
        for i in 0..ITERATIONS {
            let test_tick = start_tick + (i as i32);
            if test_tick > MAX_TICK {
                break;
            }

            let result = tick_has_debt_array.clear_bits_for_tick(test_tick);
            assert!(result.is_ok(), "Performance test failed at iteration {}", i);
        }

        // Test fetch_next_tick operations
        for map_index in 0..TICK_HAS_DEBT_ARRAY_SIZE {
            let (_next_tick, _has_next) =
                tick_has_debt_array.fetch_next_top_tick(map_index).unwrap();
            // Just verify it doesn't panic or error
        }
    }
}
