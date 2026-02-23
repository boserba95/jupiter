use anchor_lang::prelude::*;
use std::{
    cell::{Ref, RefMut},
    collections::HashMap,
};

use crate::{
    constants::{FOUR_DECIMALS, X30},
    errors::ErrorCodes,
    state::{VaultState, COLD_TICK},
    structs::BranchState,
};

use library::math::{casting::*, safe_math::*, tick::TickMath};

// Enum untuk menentukan status branch (tidak dilunasi, dilunasi, digabung, ditutup)
pub enum BranchStatus {
    // Status branch belum dilunasi (masih aktif)
    NotLiquidated,
    // Status branch sudah dilunasi (tidak aktif lagi)
    Liquidated,
    // Status branch sudah digabung dengan base branch
    Merged,
    // Status branch sudah ditutup (diserap)
    Closed,
}

/// Struktur data branch untuk mengelola utang dalam tick tertentu
#[account(zero_copy)]
#[repr(C, packed)]
#[derive(InitSpace)]
pub struct Branch {
    // ID vault tempat branch berada
    pub vault_id: u16, // Vault ID

    // ID unik branch dalam vault
    pub branch_id: u32, // Branch ID

    // Status branch (0 = tidak dilunasi, 1 = dilunasi, 2 = digabung, 3 = ditutup)
    pub status: u8,       // 0 = not liquidated, 1 = liquidated, 2 = merged, 3 = closed
    // Tick minimum dari branch (tick sampai mana liquidation terjadi)
    pub minima_tick: i32, // Minima tick of this branch (tick until which liquidation happened)
    // Partials dari minima tick branch yang terhubung
    pub minima_tick_partials: u32, // Partials of minima tick of branch this is connected to
    // Jumlah utang liquidity dalam branch
    pub debt_liquidity: u64,

    // Jika tidak digabung, debt factor
    // jika digabung, connection/adjustment debt factor
    // jika ditutup, debt factor sebagai 0
    // Koefisien debt factor (35 bit koefisien | 15 bit exponent)
    pub debt_factor: u64, // Debt factor coefficient, 35 coefficient | 15 exponent

    // Untuk semua branch
    // ID branch yang terhubung dengan branch ini
    pub connected_branch_id: u32, // Branch's ID with which this branch is connected
    // Minima tick dari branch yang terhubung
    pub connected_minima_tick: i32, // Minima tick of branch this is connected to
}

// Implementasi method untuk struct Branch
impl Branch {
    // Fungsi untuk mengatur koneksi branch dengan branch lain
    pub fn set_connections(&mut self, branch_id: u32, minima_tick: i32) -> Result<()> {
        // Mengatur ID branch yang terhubung
        self.connected_branch_id = branch_id;
        // Mengatur minima tick dari branch yang terhubung
        self.connected_minima_tick = minima_tick;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mereset semua data branch ke nilai default
    pub fn reset_branch_data(&mut self) {
        // Mereset status ke 0 (tidak dilunasi)
        self.status = 0;
        // Mereset minima tick ke COLD_TICK
        self.minima_tick = COLD_TICK;
        // Mereset minima tick partials ke 0
        self.minima_tick_partials = 0;
        // Mereset utang liquidity ke 0
        self.debt_liquidity = 0;
        // Mereset debt factor ke 0
        self.debt_factor = 0;
        // Mereset connected branch id ke 0
        self.connected_branch_id = 0;
        // Mereset connected minima tick ke COLD_TICK
        self.connected_minima_tick = COLD_TICK;
    }

    // Fungsi untuk mengatur status branch sebagai digabung
    pub fn set_status_as_merged(&mut self) {
        // Mengatur status ke Merged (2)
        self.status = BranchStatus::Merged as u8;
    }

    // Fungsi untuk menggabungkan branch dengan base branch
    pub fn merge_with_base_branch(&mut self, connection_factor: u64) -> Result<()> {
        // Mengatur status branch sebagai digabung
        self.set_status_as_merged();

        // Mengatur connection factor atau debt factor baru
        self.debt_factor = connection_factor;

        // Menghapus utang / partials / minima tick dari branch saat ini
        // Mereset minima tick ke COLD_TICK
        self.minima_tick = COLD_TICK;
        // Mereset minima tick partials ke 0
        self.minima_tick_partials = 0;
        // Mereset utang liquidity ke 0
        self.debt_liquidity = 0;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengatur state branch setelah absorb
    pub fn set_state_after_absorb(&mut self, branch_data: &BranchState) {
        // Mengatur status branch sebagai ditutup
        self.set_status_as_closed();

        // Mengatur minima tick dari branch data
        self.minima_tick = branch_data.minima_tick;
        // Mengatur minima tick partials dari branch data
        self.minima_tick_partials = branch_data.minima_tick_partials;
        // Mengatur utang liquidity dari branch data
        self.debt_liquidity = branch_data.debt_liquidity;
        // Mengatur debt factor dari branch data
        self.debt_factor = branch_data.debt_factor;
        // Mengatur connected branch id dari branch data
        self.connected_branch_id = branch_data.connected_branch_id;
        // Mengatur connected minima tick dari branch data
        self.connected_minima_tick = branch_data.connected_minima_tick;
    }

    // Fungsi untuk mengatur status branch sebagai ditutup
    pub fn set_status_as_closed(&mut self) {
        // Mengatur status ke Closed (3)
        self.status = BranchStatus::Closed as u8;
    }

    // Fungsi untuk mengatur status branch sebagai dilunasi
    pub fn set_status_as_liquidated(&mut self) {
        // Mengatur status ke Liquidated (1)
        self.status = BranchStatus::Liquidated as u8;
    }

    // Fungsi untuk memeriksa apakah branch ditutup
    pub fn is_closed(&self) -> bool {
        // Mengembalikan true jika status adalah Closed
        self.status == BranchStatus::Closed as u8
    }

    // Fungsi untuk memeriksa apakah branch digabung
    pub fn is_merged(&self) -> bool {
        // Mengembalikan true jika status adalah Merged
        self.status == BranchStatus::Merged as u8
    }

    // Fungsi untuk mengupdate state branch di akhir liquidation
    pub fn update_state_at_liq_end(
        &mut self,
        // Tick di akhir liquidation
        tick: i32,
        // Partials di akhir liquidation
        partials: u128,
        // Utang yang tersisa di akhir liquidation
        debt: u128,
        // Debt factor di akhir liquidation
        debt_factor: u128,
    ) -> Result<()> {
        // Mengatur status branch sebagai dilunasi
        self.set_status_as_liquidated();
        // Mengatur minima tick dengan tick akhir
        self.minima_tick = tick;
        // Mengatur minima tick partials dengan partials akhir
        self.minima_tick_partials = partials.cast()?;
        // Mengatur utang branch dengan utang akhir
        self.set_branch_debt(debt)?;
        // Mengatur debt factor dengan debt factor akhir
        self.debt_factor = debt_factor.cast()?;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengambil utang branch
    pub fn get_branch_debt(&self) -> Result<u128> {
        // Mengkonversi debt liquidity dari u64 ke u128
        let branch_debt: u128 = self.debt_liquidity.cast()?;
        // Mengembalikan utang branch
        Ok(branch_debt)
    }

    // Fungsi untuk mengatur utang branch
    pub fn set_branch_debt(&mut self, new_debt_liquidity_raw: u128) -> Result<()> {
        // Mengkonversi dan mengatur debt liquidity baru
        self.debt_liquidity = new_debt_liquidity_raw.cast()?;
        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengambil debt factor branch
    pub fn get_branch_debt_factor(&self) -> Result<u128> {
        // Mengkonversi debt factor dari u64 ke u128
        let branch_debt_factor: u128 = self.debt_factor.cast()?;
        // Mengembalikan debt factor branch
        Ok(branch_debt_factor)
    }

    // Fungsi untuk mengupdate utang liquidity branch
    pub fn update_debt_liquidity(
        &mut self,
        // Utang liquidity baru yang akan dikurangi
        new_debt_liquidity_raw: u128,
        // Utang branch minimum yang diizinkan
        minimum_branch_debt: u128,
    ) -> Result<()> {
        // Menghitung utang branch yang tersisa
        // Mengambil utang branch saat ini
        let mut branch_debt: u128 = self.get_branch_debt()?;

        // Memeriksa apakah utang baru + minimum melebihi utang saat ini
        if new_debt_liquidity_raw + minimum_branch_debt > branch_debt {
            // Secara eksplisit memastikan utang branch tidak terlalu rendah
            // Mengatur utang branch ke minimum
            branch_debt = minimum_branch_debt;
        } else {
            // Memastikan utang branch > utang user (seharusnya, karena margin di fetchLatestPosition)
            // Mengurangi utang branch dengan utang baru
            branch_debt = branch_debt.safe_sub(new_debt_liquidity_raw)?;
        }

        // Mengupdate utang branch
        // Mengatur utang branch yang baru
        self.set_branch_debt(branch_debt)?;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }

    // Fungsi untuk mengatur state branch baru
    pub fn set_new_branch_state(&mut self, vault_state: &VaultState) -> Result<()> {
        // Mereset data jika ada
        // Mereset semua data branch
        self.reset_branch_data();

        // Menghubungkan branch aktif baru dengan branch aktif saat ini yang sekarang menjadi base branch
        // Mengatur connected branch id dengan current branch id dari vault state
        self.connected_branch_id = vault_state.current_branch_id;

        // Tick teratas saat ini sekarang menjadi minima tick dari base branch
        // Mengatur connected minima tick dengan topmost tick dari vault state
        self.connected_minima_tick = vault_state.topmost_tick;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }
}

// Struct untuk menyimpan akun-akun branch dengan mapping index
pub struct BranchAccounts<'info> {
    // Vector yang berisi akun-akun branch yang di-load
    pub accounts: Vec<AccountLoader<'info, Branch>>,
    // HashMap untuk mapping branch_id ke index dalam vector
    pub indices: HashMap<u32, usize>,
}

// Implementasi method untuk struct BranchAccounts
impl<'info> BranchAccounts<'info> {
    // Fungsi private untuk mengambil index dari branch_id
    fn get_index(&self, branch_id: u32) -> Result<&usize> {
        // Melakukan pattern matching pada HashMap untuk mencari index
        match self.indices.get(&branch_id) {
            // Jika ditemukan, mengembalikan referensi index
            Some(index) => Ok(index),
            // Jika tidak ditemukan, menampilkan pesan error dan mengembalikan error
            None => {
                // Menampilkan pesan error ke log program
                msg!("Branch not found: branch_id = {}", branch_id);
                // Mengembalikan error VaultBranchNotFound
                Err(error!(ErrorCodes::VaultBranchNotFound))
            }
        }
    }

    // Fungsi untuk mengambil AccountLoader dari branch_id
    pub fn get(&self, branch_id: u32) -> Result<AccountLoader<'info, Branch>> {
        // Mengambil index dari branch_id
        let index = self.get_index(branch_id)?;
        // Mengambil akun dari vector menggunakan index
        let account = self.accounts[*index].clone();

        // Mengembalikan akun yang di-clone
        Ok(account)
    }

    // Fungsi untuk memuat branch dalam mode read-only
    pub fn load(&self, branch_id: u32) -> Result<Ref<Branch>> {
        // Mengambil index dari branch_id
        let index = self.get_index(branch_id)?;
        // Memuat akun dalam mode read-only
        let loaded = self.accounts[*index].load()?;

        // Mengembalikan referensi read-only ke branch
        Ok(loaded)
    }

    // Fungsi untuk memuat branch dalam mode mutable
    pub fn load_mut(&self, branch_id: u32) -> Result<RefMut<Branch>> {
        // Mengambil index dari branch_id
        let index = self.get_index(branch_id)?;
        // Memuat akun dalam mode mutable
        let loaded = self.accounts[*index].load_mut()?;

        // Mengembalikan referensi mutable ke branch
        Ok(loaded)
    }
}

// Fungsi untuk mengambil branch accounts dari remaining accounts
pub fn get_branches_from_remaining_accounts<'info>(
    // Referensi ke remaining accounts yang berisi branch accounts
    remaining_accounts: &&'info [AccountInfo<'info>],
    // Vector yang berisi indeks untuk mengakses remaining accounts
    remaining_accounts_indices: &Vec<u8>,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<Box<BranchAccounts<'info>>> {
    // remaining_accounts_indices[0] adalah panjang oracle sources
    // remaining_accounts_indices[1] adalah panjang branch accounts

    // Mengambil panjang branch accounts dari indeks
    let branches_length: usize = remaining_accounts_indices[1].cast::<usize>()?;
    // Mengambil start index dari oracle sources length
    let start_index: usize = remaining_accounts_indices[0].cast()?;
    // Menghitung end index dengan menambahkan start index dan branches length
    let end_index: usize = start_index + branches_length;

    // Memeriksa apakah remaining accounts cukup untuk branch accounts
    if remaining_accounts.len() < end_index {
        // Mengembalikan error jika remaining accounts terlalu pendek
        return Err(error!(ErrorCodes::VaultLiquidateRemainingAccountsTooShort));
    }

    // Membuat struct BranchAccounts dengan kapasitas yang sesuai
    let mut branch_accounts = Box::new(BranchAccounts {
        // Membuat vector dengan kapasitas branches_length
        accounts: Vec::with_capacity(branches_length),
        // Membuat HashMap dengan kapasitas branches_length
        indices: HashMap::with_capacity(branches_length),
    });

    // Mengisi vector dengan akun-akun yang sebenarnya
    // Melakukan iterasi pada remaining accounts dari start_index hingga end_index
    for account in remaining_accounts.iter().take(end_index).skip(start_index) {
        // Memeriksa apakah owner akun adalah program vault
        if *account.owner != crate::ID {
            // Mengembalikan error jika owner tidak valid
            return Err(error!(ErrorCodes::VaultBranchOwnerNotValid));
        }

        // Memuat akun sebagai lazy loaded account
        // Mengkonversi AccountInfo menjadi AccountLoader<Branch>
        let branch = AccountLoader::<Branch>::try_from(account)?;
        // Menambahkan branch ke vector
        branch_accounts.accounts.push(branch);
    }

    // Membuat mapping branch_id ke index
    // Memanggil fungsi get_branch_indices untuk membuat HashMap
    branch_accounts.indices = get_branch_indices(&branch_accounts.accounts, vault_id)?;

    // Mengembalikan BranchAccounts yang sudah diisi
    Ok(branch_accounts)
}

// Fungsi untuk membuat mapping branch_id ke index
pub fn get_branch_indices<'info>(
    // Vector yang berisi akun-akun branch
    branch_accounts: &Vec<AccountLoader<'info, Branch>>,
    // ID vault untuk validasi
    vault_id: u16,
) -> Result<HashMap<u32, usize>> {
    // Melakukan iterasi pada branch accounts dengan index
    Ok(branch_accounts
        // Mengkonversi vector menjadi iterator dengan enumerate
        .iter()
        .enumerate()
        // Melakukan mapping pada setiap (index, branch) tuple
        .map(|(idx, b)| {
            // Memuat branch untuk mengambil branch_id dan vault_id
            let loaded = b.load()?;
            // Memeriksa apakah vault_id sesuai
            if loaded.vault_id != vault_id {
                // Mengembalikan error jika vault_id tidak sesuai
                return Err(error!(ErrorCodes::VaultBranchVaultIdMismatch));
            }
            // Mengembalikan tuple (branch_id, index)
            Ok((loaded.branch_id, idx))
        })
        // Mengumpulkan hasil ke dalam HashMap
        .collect::<Result<_>>()?)
}

// Fungsi untuk mengambil current partials ratio dari minima tick partials
pub fn get_current_partials_ratio(minima_tick_partials: u32, ratio: u128) -> Result<(u128, u128)> {
    // Tick yang sudah dilunasi - memiliki partials
    // Menghitung ratio satu tick lebih rendah
    let ratio_one_less = ratio
        // Mengalikan ratio dengan FOUR_DECIMALS (10000)
        .safe_mul(FOUR_DECIMALS)?
        // Membagi dengan TICK_SPACING
        .safe_div(TickMath::TICK_SPACING)?;

    // Menghitung panjang dari ratio saat ini ke ratio satu tick lebih rendah
    let length = ratio.safe_sub(ratio_one_less)?;

    // Mengambil partials dari branch data
    // Mengkonversi minima_tick_partials dari u32 ke u128
    let partials = minima_tick_partials.cast()?;

    // Menghitung current ratio dengan partials
    // Menambahkan ratio_one_less dengan (length * partials) / X30
    let current_ratio = ratio_one_less.safe_add((length.safe_mul(partials)?).safe_div(X30)?)?;

    // Mengembalikan tuple (current_ratio, partials)
    Ok((current_ratio, partials))
}

// Fungsi untuk mengambil tick partials dari ratio
pub fn get_tick_partials(ratio_one_less: u128, final_ratio: u128) -> Result<u128> {
    // Menghitung ratio dari ratio_one_less
    let ratio = ratio_one_less
        // Mengalikan ratio_one_less dengan TICK_SPACING
        .safe_mul(TickMath::TICK_SPACING)?
        // Membagi dengan FOUR_DECIMALS (10000)
        .safe_div(FOUR_DECIMALS)?;

    // Menghitung panjang dari ratio ke ratio_one_less
    let length = ratio.safe_sub(ratio_one_less)?;
    // Menghitung partials dari final_ratio
    let partials = (final_ratio.safe_sub(ratio_one_less)?)
        // Mengalikan dengan X30
        .safe_mul(X30)?
        // Membagi dengan length
        .safe_div(length)?;

    // Mengembalikan partials
    Ok(partials)
}
