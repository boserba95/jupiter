use anchor_lang::prelude::*;

use crate::errors::ErrorCodes;
use crate::state::structs::Sources;
use crate::state::{Oracle, OracleAdmin, ORACLE_ADMIN_SEED, ORACLE_SEED};

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk init oracle config
#[instruction(_sources: Vec<Sources>, nonce: u16)]
// Struct context untuk init oracle config instruction
pub struct InitOracleConfig<'info> {
    // Signer yang harus terdaftar dalam daftar auths dari oracle admin
    #[account(mut, constraint = oracle_admin.auths.contains(&signer.key()) @ ErrorCodes::OracleAdminOnlyAuth)]
    // Signer yang melakukan inisialisasi oracle config
    pub signer: Signer<'info>,

    // Oracle admin account yang berisi daftar auths dan authority
    pub oracle_admin: Account<'info, OracleAdmin>,

    // Oracle account yang akan diinisialisasi dengan PDA derivation
    #[account(
        // Inisialisasi account baru
        init,
        // Signer yang akan membayar biaya inisialisasi
        payer = signer,
        // Ukuran account yang dialokasikan (8 bytes discriminator + Oracle::INIT_SPACE)
        space = 8 + Oracle::INIT_SPACE,
        // Seeds untuk derivasi PDA (ORACLE_SEED + nonce dalam little-endian bytes)
        seeds = [ORACLE_SEED, nonce.to_le_bytes().as_slice()],
        // Bump seed untuk PDA derivation
        bump
    )]
    // Oracle account yang menyimpan konfigurasi sumber harga
    pub oracle: Account<'info, Oracle>,

    // System program untuk membuat account baru
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk get exchange rate
#[instruction(nonce: u16)]
// Struct context untuk get exchange rate instruction
pub struct GetExchangeRate<'info> {
    // Oracle account yang harus memiliki nonce yang sesuai dengan parameter
    #[account(constraint = oracle.nonce == nonce @ ErrorCodes::OracleNonceMismatch)]
    // Oracle account yang berisi konfigurasi sumber harga
    pub oracle: Account<'info, Oracle>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk init admin instruction
pub struct InitAdmin<'info> {
    // Signer yang akan menjadi authority awal dari oracle admin
    #[account(mut)]
    // Signer yang melakukan inisialisasi oracle admin
    pub signer: Signer<'info>,

    // Oracle admin account yang akan diinisialisasi dengan PDA derivation
    #[account(
        // Inisialisasi account baru
        init,
        // Signer yang akan membayar biaya inisialisasi
        payer = signer,
        // Ukuran account yang dialokasikan (8 bytes discriminator + OracleAdmin::INIT_SPACE)
        space = 8 + OracleAdmin::INIT_SPACE,
        // Seeds untuk derivasi PDA (ORACLE_ADMIN_SEED)
        seeds = [ORACLE_ADMIN_SEED],
        // Bump seed untuk PDA derivation
        bump
    )]
    // Oracle admin account yang menyimpan authority dan daftar auths
    pub oracle_admin: Account<'info, OracleAdmin>,

    // System program untuk membuat account baru
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update auths instruction
pub struct UpdateAuths<'info> {
    // Signer yang harus merupakan authority saat ini dari oracle admin
    #[account(address = oracle_admin.authority @ ErrorCodes::OracleAdminOnlyAuthority)]
    // Authority yang melakukan update auths
    pub authority: Signer<'info>,

    // Oracle admin account yang mutable dan akan diupdate daftar auths-nya
    #[account(mut)]
    // Oracle admin account yang berisi authority dan daftar auths
    pub oracle_admin: Account<'info, OracleAdmin>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update authority instruction
pub struct UpdateAuthority<'info> {
    // Signer yang harus merupakan authority saat ini dari oracle admin
    #[account(address = oracle_admin.authority @ ErrorCodes::OracleAdminOnlyAuthority)]
    // Authority yang melakukan update authority
    pub authority: Signer<'info>,

    // Oracle admin account yang mutable dan akan diupdate authority-nya
    #[account(mut)]
    // Oracle admin account yang berisi authority dan daftar auths
    pub oracle_admin: Account<'info, OracleAdmin>,
}
