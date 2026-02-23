use anchor_lang::prelude::*;

use library::structs::AddressBool;

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rewards dihentikan
pub struct LogStopRewards {
    // Alamat pubkey dari mint token yang rewards-nya dihentikan
    pub mint: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rewards dalam antrian dibatalkan
pub struct LogCancelQueuedRewards {
    // Alamat pubkey dari mint token yang rewards dalam antrian-nya dibatalkan
    pub mint: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika melakukan transisi ke rewards berikutnya
pub struct LogTransitionedToNextRewards {
    // Timestamp Unix ketika rewards berikutnya dimulai
    pub start_time: u64,
    // Timestamp Unix ketika rewards berikutnya berakhir
    pub end_time: u64,
    // Alamat pubkey dari mint token yang melakukan transisi rewards
    pub mint: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rewards dimulai
pub struct LogStartRewards {
    // Jumlah total reward yang akan didistribusikan selama periode rewards
    pub reward_amount: u64,
    // Durasi periode rewards dalam detik
    pub duration: u64,
    // Timestamp Unix ketika rewards dimulai
    pub start_time: u64,
    // Alamat pubkey dari mint token yang rewards-nya dimulai
    pub mint: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rewards berikutnya dimasukkan ke dalam antrian
pub struct LogQueueNextRewards {
    // Jumlah total reward yang akan didistribusikan selama periode rewards berikutnya
    pub reward_amount: u64,
    // Durasi periode rewards berikutnya dalam detik
    pub duration: u64,
    // Alamat pubkey dari mint token yang rewards berikutnya-nya dimasukkan ke antrian
    pub mint: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika status authority diperbarui
pub struct LogUpdateAuths {
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap authority
    pub auth_status: Vec<AddressBool>,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika authority utama (pemilik) reward rate model diperbarui
pub struct LogUpdateAuthority {
    // Alamat pubkey dari authority yang baru
    pub new_authority: Pubkey,
}
