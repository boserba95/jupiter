use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;

// Derive trait untuk serialisasi, deserialisasi, dan cloning struct
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
// Struct yang menggabungkan alamat pubkey dengan nilai boolean
pub struct AddressBool {
    // Alamat pubkey
    pub addr: Pubkey,
    // Nilai boolean yang terkait dengan alamat
    pub value: bool,
}

// Struct untuk parameter transfer token dengan lifetime generics
pub struct TokenTransferParams<'a, 'info> {
    /// The source account
    // Akun sumber untuk transfer token
    pub source: AccountInfo<'info>,
    /// The destination account
    // Akun tujuan untuk menerima token
    pub destination: AccountInfo<'info>,
    /// The authority/owner of the source account
    // Akun yang memiliki otoritas/pemilik dari akun sumber
    pub authority: AccountInfo<'info>,
    /// The amount to transfer
    // Jumlah token yang akan ditransfer
    pub amount: u64,
    /// The token program
    // Program token yang digunakan untuk melakukan transfer
    pub token_program: AccountInfo<'info>,
    /// Optional signer seeds for PDA transfers
    // Benih penanda opsional untuk transfer PDA (Program Derived Address)
    pub signer_seeds: Option<&'a [&'a [&'a [u8]]]>,

    /// The mint account
    // Akun mint yang merupakan token interface account
    pub mint: InterfaceAccount<'info, Mint>,
}
