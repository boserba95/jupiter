use anchor_lang::prelude::*;

use library::structs::AddressBool;

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika daftar auth diupdate
pub struct LogUpdateAuths {
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap auth yang diupdate
    pub auth_status: Vec<AddressBool>,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika authority diupdate
pub struct LogUpdateAuthority {
    // Alamat pubkey dari authority yang baru setelah diupdate
    pub new_authority: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk menyimpan data event ketika fee stake pool terlalu tinggi terdeteksi
pub struct LogStakePoolHighFeeDetected {
    // Alamat pubkey dari stake pool yang memiliki fee terlalu tinggi
    pub stake_pool: Pubkey,
    // Nomor epoch saat fee tinggi terdeteksi
    pub epoch: u64,
}
