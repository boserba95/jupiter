use anchor_lang::prelude::*;

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika protokol di-pause (dijeda)
pub struct PauseProtocol {}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika protokol diaktifkan kembali
pub struct ActivateProtocol {}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika biaya flashloan diubah
pub struct SetFlashloanFee {
    // Field untuk menyimpan nilai biaya flashloan dalam basis points (u16)
    pub flashloan_fee: u16,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika authority (pemilik) protokol diperbarui
pub struct LogUpdateAuthority {
    // Field untuk menyimpan alamat pubkey authority yang baru
    pub new_authority: Pubkey,
}
