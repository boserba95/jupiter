use anchor_lang::prelude::*;
use std::convert::TryInto;
use std::panic::Location;

// Copyright 2021 Drift Labs
// Copyright 2025 INSTADAPP LABS INC
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

// Portions of this code are derived from Drift Protocol
// Original source: https://github.com/drift-labs/protocol-v2/blob/master/programs/drift/src/math/casting.rs
// Modified by INSTADAPP LABS INC

use crate::errors::{ErrorCodes, FluidResult};

// Mendefinisikan trait Cast yang dapat diimplementasikan oleh tipe yang berukuran tetap (Sized)
pub trait Cast: Sized {
    // Atribut untuk melacak lokasi pemanggilan fungsi (file dan baris)
    #[track_caller]
    // Atribut untuk inline fungsi selalu (optimasi performa)
    #[inline(always)]
    // Fungsi generic untuk mengkonversi tipe Self ke tipe T dengan error handling
    fn cast<T: std::convert::TryFrom<Self>>(self) -> FluidResult<T> {
        // Mencoba mengkonversi self ke tipe T menggunakan TryFrom trait
        match self.try_into() {
            // Jika konversi berhasil, kembalikan hasil dalam Ok
            Ok(result) => Ok(result),
            // Jika konversi gagal, tangani error
            Err(_) => {
                // Dapatkan informasi lokasi pemanggilan fungsi (file dan baris)
                let caller = Location::caller();
                // Cetak pesan error dengan informasi file dan baris tempat error terjadi
                msg!(
                    "Casting error thrown at {}:{}",
                    caller.file(),
                    caller.line()
                );
                // Kembalikan error LibraryCastingFailure
                Err(ErrorCodes::LibraryCastingFailure)
            }
        }
    }
}

// Implementasi trait Cast untuk tipe u128
impl Cast for u128 {}
// Implementasi trait Cast untuk tipe u64
impl Cast for u64 {}
// Implementasi trait Cast untuk tipe u32
impl Cast for u32 {}
// Implementasi trait Cast untuk tipe u16
impl Cast for u16 {}
// Implementasi trait Cast untuk tipe u8
impl Cast for u8 {}
// Implementasi trait Cast untuk tipe usize
impl Cast for usize {}
// Implementasi trait Cast untuk tipe i128
impl Cast for i128 {}
// Implementasi trait Cast untuk tipe i64
impl Cast for i64 {}
// Implementasi trait Cast untuk tipe i32
impl Cast for i32 {}
// Implementasi trait Cast untuk tipe i16
impl Cast for i16 {}
// Implementasi trait Cast untuk tipe i8
impl Cast for i8 {}
// Implementasi trait Cast untuk tipe bool
impl Cast for bool {}
