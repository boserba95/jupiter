use anchor_lang::prelude::*;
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
// Original source: https://github.com/drift-labs/protocol-v2/blob/master/programs/drift/src/math/safe_math.rs
// Modified by INSTADAPP LABS INC

use crate::errors::{ErrorCodes, FluidResult};
use crate::math::ceil_div::CheckedCeilDiv;

// Mendefinisikan trait SafeMath yang dapat diimplementasikan oleh tipe berukuran tetap
pub trait SafeMath: Sized {
    // Fungsi untuk penjumlahan yang aman dari overflow
    fn safe_add(self, rhs: Self) -> FluidResult<Self>;
    // Fungsi untuk pengurangan yang aman dari underflow
    fn safe_sub(self, rhs: Self) -> FluidResult<Self>;
    // Fungsi untuk perkalian yang aman dari overflow
    fn safe_mul(self, rhs: Self) -> FluidResult<Self>;
    // Fungsi untuk pembagian yang aman dari pembagian dengan nol
    fn safe_div(self, rhs: Self) -> FluidResult<Self>;
    // Fungsi untuk pembagian dengan pembulatan ke atas yang aman
    fn safe_div_ceil(self, rhs: Self) -> FluidResult<Self>;
    // Fungsi untuk shift kanan yang aman dari overflow
    fn safe_shr(self, rhs: Self) -> FluidResult<Self>;
}

// Mendefinisikan macro untuk mengimplementasikan SafeMath pada berbagai tipe numerik
macro_rules! checked_impl {
    // Parameter macro adalah tipe numerik ($t)
    ($t:ty) => {
        // Mengimplementasikan trait SafeMath untuk tipe $t
        impl SafeMath for $t {
            // Atribut untuk melacak lokasi pemanggilan fungsi (file dan baris)
            #[track_caller]
            // Atribut untuk inline fungsi selalu (optimasi performa)
            #[inline(always)]
            // Fungsi untuk penjumlahan dengan pengecekan overflow
            fn safe_add(self, v: $t) -> FluidResult<$t> {
                // Mencoba melakukan penjumlahan menggunakan checked_add
                match self.checked_add(v) {
                    // Jika penjumlahan berhasil, kembalikan hasil dalam Ok
                    Some(result) => Ok(result),
                    // Jika penjumlahan gagal (overflow), tangani error
                    None => {
                        // Dapatkan informasi lokasi pemanggilan fungsi
                        let caller = Location::caller();
                        // Cetak pesan error dengan file dan baris tempat error terjadi
                        msg!("Math error thrown at {}:{}", caller.file(), caller.line());
                        // Kembalikan error LibraryMathError
                        Err(ErrorCodes::LibraryMathError)
                    }
                }
            }

            // Atribut untuk melacak lokasi pemanggilan fungsi (file dan baris)
            #[track_caller]
            // Atribut untuk inline fungsi selalu (optimasi performa)
            #[inline(always)]
            // Fungsi untuk pengurangan dengan pengecekan underflow
            fn safe_sub(self, v: $t) -> FluidResult<$t> {
                // Mencoba melakukan pengurangan menggunakan checked_sub
                match self.checked_sub(v) {
                    // Jika pengurangan berhasil, kembalikan hasil dalam Ok
                    Some(result) => Ok(result),
                    // Jika pengurangan gagal (underflow), tangani error
                    None => {
                        // Dapatkan informasi lokasi pemanggilan fungsi
                        let caller = Location::caller();
                        // Cetak pesan error dengan file dan baris tempat error terjadi
                        msg!("Math error thrown at {}:{}", caller.file(), caller.line());
                        // Kembalikan error LibraryMathError
                        Err(ErrorCodes::LibraryMathError)
                    }
                }
            }

            // Atribut untuk melacak lokasi pemanggilan fungsi (file dan baris)
            #[track_caller]
            // Atribut untuk inline fungsi selalu (optimasi performa)
            #[inline(always)]
            // Fungsi untuk perkalian dengan pengecekan overflow
            fn safe_mul(self, v: $t) -> FluidResult<$t> {
                // Mencoba melakukan perkalian menggunakan checked_mul
                match self.checked_mul(v) {
                    // Jika perkalian berhasil, kembalikan hasil dalam Ok
                    Some(result) => Ok(result),
                    // Jika perkalian gagal (overflow), tangani error
                    None => {
                        // Dapatkan informasi lokasi pemanggilan fungsi
                        let caller = Location::caller();
                        // Cetak pesan error dengan file dan baris tempat error terjadi
                        msg!("Math error thrown at {}:{}", caller.file(), caller.line());
                        // Kembalikan error LibraryMathError
                        Err(ErrorCodes::LibraryMathError)
                    }
                }
            }

            // Atribut untuk melacak lokasi pemanggilan fungsi (file dan baris)
            #[track_caller]
            // Atribut untuk inline fungsi selalu (optimasi performa)
            #[inline(always)]
            // Fungsi untuk pembagian dengan pengecekan pembagian dengan nol
            fn safe_div(self, v: $t) -> FluidResult<$t> {
                // Mencoba melakukan pembagian menggunakan checked_div
                match self.checked_div(v) {
                    // Jika pembagian berhasil, kembalikan hasil dalam Ok
                    Some(result) => Ok(result),
                    // Jika pembagian gagal (pembagian dengan nol), tangani error
                    None => {
                        // Dapatkan informasi lokasi pemanggilan fungsi
                        let caller = Location::caller();
                        // Cetak pesan error dengan file dan baris tempat error terjadi
                        msg!("Math error thrown at {}:{}", caller.file(), caller.line());
                        // Kembalikan error LibraryMathError
                        Err(ErrorCodes::LibraryMathError)
                    }
                }
            }

            // Atribut untuk melacak lokasi pemanggilan fungsi (file dan baris)
            #[track_caller]
            // Atribut untuk inline fungsi selalu (optimasi performa)
            #[inline(always)]
            // Fungsi untuk pembagian dengan pembulatan ke atas dengan pengecekan error
            fn safe_div_ceil(self, v: $t) -> FluidResult<$t> {
                // Mencoba melakukan ceiling division menggunakan checked_ceil_div
                match self.checked_ceil_div(v) {
                    // Jika ceiling division berhasil, kembalikan hasil dalam Ok
                    Some(result) => Ok(result),
                    // Jika ceiling division gagal, tangani error
                    None => {
                        // Dapatkan informasi lokasi pemanggilan fungsi
                        let caller = Location::caller();
                        // Cetak pesan error dengan file dan baris tempat error terjadi
                        msg!("Math error thrown at {}:{}", caller.file(), caller.line());
                        // Kembalikan error LibraryMathError
                        Err(ErrorCodes::LibraryMathError)
                    }
                }
            }

            // Atribut untuk melacak lokasi pemanggilan fungsi (file dan baris)
            #[track_caller]
            // Atribut untuk inline fungsi selalu (optimasi performa)
            #[inline(always)]
            // Fungsi untuk shift kanan dengan pengecekan overflow
            fn safe_shr(self, v: $t) -> FluidResult<$t> {
                // Mencoba melakukan shift kanan menggunakan checked_shr dengan konversi ke u32
                match self.checked_shr(v as u32) {
                    // Jika shift kanan berhasil, kembalikan hasil dalam Ok
                    Some(result) => Ok(result),
                    // Jika shift kanan gagal (shift amount terlalu besar), tangani error
                    None => {
                        // Dapatkan informasi lokasi pemanggilan fungsi
                        let caller = Location::caller();
                        // Cetak pesan error dengan file dan baris tempat error terjadi
                        msg!("Math error thrown at {}:{}", caller.file(), caller.line());
                        // Kembalikan error LibraryMathError
                        Err(ErrorCodes::LibraryMathError)
                    }
                }
            }
        }
    };
}

// Mengimplementasikan SafeMath untuk tipe u128
checked_impl!(u128);
// Mengimplementasikan SafeMath untuk tipe u64
checked_impl!(u64);
// Mengimplementasikan SafeMath untuk tipe u32
checked_impl!(u32);
// Mengimplementasikan SafeMath untuk tipe u16
checked_impl!(u16);
// Mengimplementasikan SafeMath untuk tipe u8
checked_impl!(u8);
// Mengimplementasikan SafeMath untuk tipe i128
checked_impl!(i128);
// Mengimplementasikan SafeMath untuk tipe i64
checked_impl!(i64);
// Mengimplementasikan SafeMath untuk tipe i32
checked_impl!(i32);
// Mengimplementasikan SafeMath untuk tipe i16
checked_impl!(i16);
// Mengimplementasikan SafeMath untuk tipe i8
checked_impl!(i8);

#[cfg(test)]
mod test {
    use crate::math::safe_math::SafeMath;

    #[test]
    fn safe_add() {
        assert_eq!(1_u128.safe_add(1).unwrap(), 2);
        assert_eq!(1_u128.safe_add(u128::MAX).is_err(), true);
    }

    #[test]
    fn safe_sub() {
        assert_eq!(1_u128.safe_sub(1).unwrap(), 0);
        assert_eq!(0_u128.safe_sub(1).is_err(), true);
    }

    #[test]
    fn safe_mul() {
        assert_eq!(8_u128.safe_mul(80).unwrap(), 640);
        assert_eq!(1_u128.safe_mul(1).unwrap(), 1);
        assert_eq!(2_u128.safe_mul(u128::MAX).is_err(), true);
    }

    #[test]
    fn safe_div() {
        assert_eq!(155_u128.safe_div(8).unwrap(), 19);
        assert_eq!(159_u128.safe_div(8).unwrap(), 19);
        assert_eq!(160_u128.safe_div(8).unwrap(), 20);

        assert_eq!(1_u128.safe_div(1).unwrap(), 1);
        assert_eq!(1_u128.safe_div(100).unwrap(), 0);
        assert_eq!(1_u128.safe_div(0).is_err(), true);
    }
}
