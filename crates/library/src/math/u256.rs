use anchor_lang::prelude::*;
use std::{
    cmp::Ordering,
    fmt::{Display, Formatter, Result as FmtResult},
    str::from_utf8_unchecked,
};

use crate::errors::ErrorCodes;

const NUM_WORDS: usize = 4;

// Copyright 2022 Orca Foundation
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

// Portions of this code are derived from a 2024 version of Orca Whirlpools
// Original source: https://github.com/orca-so/whirlpools/blob/810f504e323f814c7b9fc3f59af53428b9cc92b1/programs/whirlpool/src/math/u256_math.rs
// Modified by INSTADAPP LABS INC

// Derive trait Copy, Clone, dan Debug untuk struct U256Muldiv
#[derive(Copy, Clone, Debug)]
// Struct untuk merepresentasikan bilangan 256-bit menggunakan array 4 u64
pub struct U256Muldiv {
    // Array berisi 4 kata 64-bit untuk menyimpan bilangan 256-bit
    pub items: [u64; NUM_WORDS],
}

// Implementasi method untuk struct U256Muldiv
impl U256Muldiv {
    // Fungsi untuk membuat U256Muldiv baru dari dua u128 (high dan low)
    pub fn new(h: u128, l: u128) -> Self {
        // Membuat struct dengan mengekstrak low dan high dari l dan h
        U256Muldiv {
            // items[0] = low 64-bit dari l, items[1] = high 64-bit dari l
            // items[2] = low 64-bit dari h, items[3] = high 64-bit dari h
            items: [l.lo(), l.hi(), h.lo(), h.hi()],
        }
    }

    // Fungsi untuk membuat copy dari struct U256Muldiv
    fn copy(&self) -> Self {
        // Menginisialisasi array items dengan nilai 0
        let mut items: [u64; NUM_WORDS] = [0; NUM_WORDS];
        // Menyalin semua elemen dari self.items ke array items baru
        items.copy_from_slice(&self.items);
        // Mengembalikan struct U256Muldiv baru dengan items yang sudah dicopy
        U256Muldiv { items }
    }

    // Fungsi untuk mengupdate nilai pada index tertentu dalam array items
    fn update_word(&mut self, index: usize, value: u64) {
        // Mengubah nilai pada index dengan value yang diberikan
        self.items[index] = value;
    }

    // Fungsi untuk menghitung jumlah kata (u64) yang tidak nol
    fn num_words(&self) -> usize {
        // Melakukan iterasi dari belakang ke depan untuk mencari kata terakhir yang tidak nol
        for i in (0..self.items.len()).rev() {
            // Jika kata pada index i tidak nol, kembalikan i + 1
            if self.items[i] != 0 {
                return i + 1;
            }
        }
        // Jika semua kata adalah nol, kembalikan 0
        0
    }

    // Fungsi untuk mendapatkan nilai u64 pada index tertentu
    pub fn get_word(&self, index: usize) -> u64 {
        // Mengembalikan nilai pada index dari array items
        self.items[index]
    }

    // Fungsi untuk mendapatkan nilai u128 pada index tertentu (cast dari u64)
    pub fn get_word_u128(&self, index: usize) -> u128 {
        // Mengkonversi u64 pada index menjadi u128
        self.items[index] as u128
    }

    // Logical-left shift, does not trigger overflow
    // Fungsi untuk shift kiri sebesar satu kata (64-bit)
    pub fn shift_word_left(&self) -> Self {
        // Membuat hasil baru dengan nilai 0
        let mut result = U256Muldiv::new(0, 0);

        // Melakukan iterasi dari belakang ke depan untuk shift setiap kata
        for i in (0..NUM_WORDS - 1).rev() {
            // Menggeser kata dari posisi i ke posisi i+1
            result.items[i + 1] = self.items[i];
        }

        // Mengembalikan hasil shift
        result
    }

    // Fungsi untuk shift kiri sebesar satu kata dengan pengecekan overflow
    pub fn checked_shift_word_left(&self) -> Option<Self> {
        // Mendapatkan elemen terakhir dari array items
        let last_element = self.items.last();

        // Melakukan match pada last_element
        match last_element {
            // Jika tidak ada elemen (tidak mungkin terjadi), lakukan shift
            None => Some(self.shift_word_left()),
            // Jika ada elemen
            Some(element) => {
                // Jika elemen terakhir lebih besar dari 0, shift akan overflow, kembalikan None
                if *element > 0 {
                    None
                } else {
                    // Jika elemen terakhir adalah 0, shift aman, lakukan shift
                    Some(self.shift_word_left())
                }
            }
        }
    }

    // Logical-left shift, does not trigger overflow
    // Fungsi untuk shift kiri sebesar shift_amount bit
    pub fn shift_left(&self, mut shift_amount: u32) -> Self {
        // Return 0 if shift is greater than number of bits
        // Jika shift_amount lebih besar atau sama dengan total bit (256), kembalikan 0
        if shift_amount >= U64_RESOLUTION * (NUM_WORDS as u32) {
            return U256Muldiv::new(0, 0);
        }

        // Membuat copy dari self untuk dimodifikasi
        let mut result = self.copy();

        // Melakukan shift kata demi kata selama shift_amount >= 64
        while shift_amount >= U64_RESOLUTION {
            // Shift kiri sebesar satu kata (64-bit)
            result = result.shift_word_left();
            // Kurangi shift_amount sebesar 64
            shift_amount -= U64_RESOLUTION;
        }

        // Jika shift_amount sudah 0, kembalikan hasil
        if shift_amount == 0 {
            return result;
        }

        // Melakukan shift bit demi bit untuk sisa shift_amount
        for i in (1..NUM_WORDS).rev() {
            // Shift kiri kata saat ini dan tambahkan bit overflow dari kata sebelumnya
            result.items[i] = result.items[i] << shift_amount
                | result.items[i - 1] >> (U64_RESOLUTION - shift_amount);
        }

        // Shift kiri kata pertama sebesar shift_amount
        result.items[0] <<= shift_amount;

        // Mengembalikan hasil shift
        result
    }

    // Logical-right shift, does not trigger overflow
    // Fungsi untuk shift kanan sebesar satu kata (64-bit)
    pub fn shift_word_right(&self) -> Self {
        // Membuat hasil baru dengan nilai 0
        let mut result = U256Muldiv::new(0, 0);

        // Melakukan iterasi dari depan ke belakang untuk shift setiap kata
        for i in 0..NUM_WORDS - 1 {
            // Menggeser kata dari posisi i+1 ke posisi i
            result.items[i] = self.items[i + 1]
        }

        // Mengembalikan hasil shift
        result
    }

    // Logical-right shift, does not trigger overflow
    // Fungsi untuk shift kanan sebesar shift_amount bit
    pub fn shift_right(&self, mut shift_amount: u32) -> Self {
        // Return 0 if shift is greater than number of bits
        // Jika shift_amount lebih besar atau sama dengan total bit (256), kembalikan 0
        if shift_amount >= U64_RESOLUTION * (NUM_WORDS as u32) {
            return U256Muldiv::new(0, 0);
        }

        // Membuat copy dari self untuk dimodifikasi
        let mut result = self.copy();

        // Melakukan shift kata demi kata selama shift_amount >= 64
        while shift_amount >= U64_RESOLUTION {
            // Shift kanan sebesar satu kata (64-bit)
            result = result.shift_word_right();
            // Kurangi shift_amount sebesar 64
            shift_amount -= U64_RESOLUTION;
        }

        // Jika shift_amount sudah 0, kembalikan hasil
        if shift_amount == 0 {
            return result;
        }

        // Melakukan shift bit demi bit untuk sisa shift_amount
        for i in 0..NUM_WORDS - 1 {
            // Shift kanan kata saat ini dan tambahkan bit overflow dari kata berikutnya
            result.items[i] = (result.items[i] >> shift_amount)
                | (result.items[i + 1] << (U64_RESOLUTION - shift_amount));
        }

        // Shift kanan kata terakhir sebesar shift_amount
        result.items[3] >>= shift_amount;

        // Mengembalikan hasil shift
        result
    }

    // Atribut untuk menonaktifkan warning clippy tentang implementasi trait
    #[allow(clippy::should_implement_trait)]
    // Fungsi untuk membandingkan kesamaan dua U256Muldiv
    pub fn eq(&self, other: U256Muldiv) -> bool {
        // Melakukan iterasi untuk membandingkan setiap kata
        for i in 0..self.items.len() {
            // Jika ada kata yang berbeda, kembalikan false
            if self.items[i] != other.items[i] {
                return false;
            }
        }

        // Jika semua kata sama, kembalikan true
        true
    }

    // Fungsi untuk membandingkan apakah self lebih kecil dari other
    pub fn lt(&self, other: U256Muldiv) -> bool {
        // Melakukan iterasi dari belakang ke depan untuk membandingkan kata
        for i in (0..self.items.len()).rev() {
            // Membandingkan kata pada index i
            match self.items[i].cmp(&other.items[i]) {
                // Jika self lebih kecil, kembalikan true
                Ordering::Less => return true,
                // Jika self lebih besar, kembalikan false
                Ordering::Greater => return false,
                // Jika sama, lanjut ke kata berikutnya
                Ordering::Equal => {}
            }
        }

        // Jika semua kata sama, kembalikan false
        false
    }

    // Fungsi untuk membandingkan apakah self lebih besar dari other
    pub fn gt(&self, other: U256Muldiv) -> bool {
        // Melakukan iterasi dari belakang ke depan untuk membandingkan kata
        for i in (0..self.items.len()).rev() {
            // Membandingkan kata pada index i
            match self.items[i].cmp(&other.items[i]) {
                // Jika self lebih kecil, kembalikan false
                Ordering::Less => return false,
                // Jika self lebih besar, kembalikan true
                Ordering::Greater => return true,
                // Jika sama, lanjut ke kata berikutnya
                Ordering::Equal => {}
            }
        }

        // Jika semua kata sama, kembalikan false
        false
    }

    // Fungsi untuk membandingkan apakah self lebih kecil atau sama dengan other
    pub fn lte(&self, other: U256Muldiv) -> bool {
        // Melakukan iterasi dari belakang ke depan untuk membandingkan kata
        for i in (0..self.items.len()).rev() {
            // Membandingkan kata pada index i
            match self.items[i].cmp(&other.items[i]) {
                // Jika self lebih kecil, kembalikan true
                Ordering::Less => return true,
                // Jika self lebih besar, kembalikan false
                Ordering::Greater => return false,
                // Jika sama, lanjut ke kata berikutnya
                Ordering::Equal => {}
            }
        }

        // Jika semua kata sama, kembalikan true
        true
    }

    // Fungsi untuk membandingkan apakah self lebih besar atau sama dengan other
    pub fn gte(&self, other: U256Muldiv) -> bool {
        // Melakukan iterasi dari belakang ke depan untuk membandingkan kata
        for i in (0..self.items.len()).rev() {
            // Membandingkan kata pada index i
            match self.items[i].cmp(&other.items[i]) {
                // Jika self lebih kecil, kembalikan false
                Ordering::Less => return false,
                // Jika self lebih besar, kembalikan true
                Ordering::Greater => return true,
                // Jika sama, lanjut ke kata berikutnya
                Ordering::Equal => {}
            }
        }

        // Jika semua kata sama, kembalikan true
        true
    }

    // Fungsi untuk mengkonversi U256Muldiv ke u128 dengan pengecekan
    pub fn try_into_u128(&self) -> Result<u128> {
        // Jika jumlah kata lebih dari 2, nilai terlalu besar untuk u128
        if self.num_words() > 2 {
            // Kembalikan error LibraryU256NumberDownCastError
            return Err(ErrorCodes::LibraryU256NumberDownCastError.into());
        }

        // Menggabungkan items[1] (high) dan items[0] (low) menjadi u128
        Ok((self.items[1] as u128) << U64_RESOLUTION | (self.items[0] as u128))
    }

    // Fungsi untuk memeriksa apakah U256Muldiv adalah nol
    pub fn is_zero(self) -> bool {
        // Melakukan iterasi untuk memeriksa setiap kata
        for i in 0..NUM_WORDS {
            // Jika ada kata yang tidak nol, kembalikan false
            if self.items[i] != 0 {
                return false;
            }
        }

        // Jika semua kata adalah nol, kembalikan true
        true
    }

    // Input:
    //  m = U256::MAX + 1 (which is the amount used for overflow)
    //  n = input value
    // Output:
    //  r = smallest positive additive inverse of n mod m
    //
    // We wish to find r, s.t., r + n ≡ 0 mod m;
    // We generally wish to find this r since r ≡ -n mod m
    // and can make operations with n with large number of bits
    // fit into u256 space without overflow
    // Fungsi untuk mendapatkan invers aditif dari U256Muldiv
    pub fn get_add_inverse(&self) -> Self {
        // Additive inverse of 0 is 0
        // Jika self adalah 0, kembalikan 0
        if self.eq(U256Muldiv::new(0, 0)) {
            return U256Muldiv::new(0, 0);
        }
        // To ensure we don't overflow, we begin with max and do a subtraction
        // Menghitung invers aditif dengan mengurangi self dari MAX dan menambah 1
        U256Muldiv::new(u128::MAX, u128::MAX)
            .sub(*self)
            .add(U256Muldiv::new(0, 1))
    }

    // Result overflows if the result is greater than 2^256-1
    // Fungsi untuk menambahkan dua U256Muldiv
    pub fn add(&self, other: U256Muldiv) -> Self {
        // Membuat hasil baru dengan nilai 0
        let mut result = U256Muldiv::new(0, 0);

        // Menginisialisasi carry dengan 0
        let mut carry = 0;
        // Melakukan iterasi untuk menambahkan setiap kata
        for i in 0..NUM_WORDS {
            // Mendapatkan nilai u128 dari self dan other pada index i
            let x = self.get_word_u128(i);
            let y = other.get_word_u128(i);
            // Menambahkan x, y, dan carry
            let t = x + y + carry;
            // Menyimpan low 64-bit dari hasil
            result.update_word(i, t.lo());

            // Menyimpan high 64-bit sebagai carry untuk iterasi berikutnya
            carry = t.hi_u128();
        }

        // Mengembalikan hasil penjumlahan
        result
    }

    // Result underflows if the result is greater than 2^256-1
    // Fungsi untuk mengurangi dua U256Muldiv
    pub fn sub(&self, other: U256Muldiv) -> Self {
        // Membuat hasil baru dengan nilai 0
        let mut result = U256Muldiv::new(0, 0);

        // Menginisialisasi carry dengan 0
        let mut carry = 0;
        // Melakukan iterasi untuk mengurangi setiap kata
        for i in 0..NUM_WORDS {
            // Mendapatkan nilai u64 dari self dan other pada index i
            let x = self.get_word(i);
            let y = other.get_word(i);
            // Mengurangi x dengan y
            let (t0, overflowing0) = x.overflowing_sub(y);
            // Mengurangi hasil dengan carry
            let (t1, overflowing1) = t0.overflowing_sub(carry);
            // Menyimpan hasil pengurangan
            result.update_word(i, t1);

            // Jika ada overflow, set carry ke 1, jika tidak set ke 0
            carry = if overflowing0 || overflowing1 { 1 } else { 0 };
        }

        // Mengembalikan hasil pengurangan
        result
    }

    // Result overflows if great than 2^256-1
    // Fungsi untuk mengalikan dua U256Muldiv
    pub fn mul(&self, other: U256Muldiv) -> Self {
        // Membuat hasil baru dengan nilai 0
        let mut result = U256Muldiv::new(0, 0);

        // Mendapatkan jumlah kata yang tidak nol dari self
        let m = self.num_words();
        // Mendapatkan jumlah kata yang tidak nol dari other
        let n = other.num_words();

        // Melakukan iterasi untuk setiap kata dalam other
        for j in 0..n {
            // Menginisialisasi carry dengan 0
            let mut k = 0;
            // Melakukan iterasi untuk setiap kata dalam self
            for i in 0..m {
                // Mendapatkan nilai u128 dari self pada index i
                let x = self.get_word_u128(i);
                // Mendapatkan nilai u128 dari other pada index j
                let y = other.get_word_u128(j);
                // Memeriksa apakah posisi i + j masih dalam batas NUM_WORDS
                if i + j < NUM_WORDS {
                    // Mendapatkan nilai u128 dari result pada index i + j
                    let z = result.get_word_u128(i + j);
                    // Mengalikan x dengan y, menambahkan z dan carry
                    let t = x.wrapping_mul(y).wrapping_add(z).wrapping_add(k);
                    // Menyimpan low 64-bit dari hasil
                    result.update_word(i + j, t.lo());
                    // Menyimpan high 64-bit sebagai carry untuk iterasi berikutnya
                    k = t.hi_u128();
                }
            }

            // Don't update the carry word
            // Jika posisi j + m masih dalam batas NUM_WORDS, simpan carry
            if j + m < NUM_WORDS {
                // Menyimpan carry pada posisi j + m
                result.update_word(j + m, k as u64);
            }
        }

        // Mengembalikan hasil perkalian
        result
    }

// Result returns 0 if divide by zero
    // Fungsi untuk membagi dua U256Muldiv dengan opsi mengembalikan sisa
    pub fn div(&self, mut divisor: U256Muldiv, return_remainder: bool) -> (Self, Self) {
        // Membuat copy dari self untuk digunakan sebagai dividend
        let mut dividend = self.copy();
        // Menginisialisasi quotient dengan nilai 0
        let mut quotient = U256Muldiv::new(0, 0);

        // Menghitung jumlah kata yang tidak nol dari dividend
        let num_dividend_words = dividend.num_words();
        // Menghitung jumlah kata yang tidak nol dari divisor
        let num_divisor_words = divisor.num_words();

        // Jika divisor adalah 0, panic karena pembagian dengan nol
        if num_divisor_words == 0 {
            panic!("divide by zero");
        }

        // Case 0. If either the dividend or divisor is 0, return 0
        // Jika dividend adalah 0, kembalikan (0, 0)
        if num_dividend_words == 0 {
            return (U256Muldiv::new(0, 0), U256Muldiv::new(0, 0));
        }

        // Case 1. Dividend is smaller than divisor, quotient = 0, remainder = dividend
        // Jika dividend lebih kecil dari divisor, quotient adalah 0
        if num_dividend_words < num_divisor_words {
            // Jika diminta mengembalikan sisa, kembalikan dividend sebagai sisa
            if return_remainder {
                return (U256Muldiv::new(0, 0), dividend);
            } else {
                // Jika tidak diminta sisa, kembalikan (0, 0)
                return (U256Muldiv::new(0, 0), U256Muldiv::new(0, 0));
            }
        }

        // Case 2. Dividend is smaller than u128, divisor <= dividend, perform math in u128 space
        // Jika dividend lebih kecil dari 3 kata (dapat dikonversi ke u128)
        if num_dividend_words < 3 {
            // Konversi dividend ke u128
            let dividend = dividend.try_into_u128().unwrap();
            // Konversi divisor ke u128
            let divisor = divisor.try_into_u128().unwrap();
            // Hitung quotient dengan pembagian u128
            let quotient = dividend / divisor;
            // Jika diminta mengembalikan sisa
            if return_remainder {
                // Hitung sisa dengan modulo u128
                let remainder = dividend % divisor;
                // Kembalikan quotient dan remainder
                return (U256Muldiv::new(0, quotient), U256Muldiv::new(0, remainder));
            } else {
                // Jika tidak diminta sisa, kembalikan quotient dan 0
                return (U256Muldiv::new(0, quotient), U256Muldiv::new(0, 0));
            }
        }

        // Case 3. Divisor is single-word, we must isolate this case for correctness
        // Jika divisor hanya memiliki satu kata (64-bit)
        if num_divisor_words == 1 {
            // Menginisialisasi k dengan 0 untuk menyimpan sisa
            let mut k = 0;
            // Melakukan iterasi dari belakang ke depan untuk setiap kata dividend
            for j in (0..num_dividend_words).rev() {
                // Menggabungkan k (high) dan dividend[j] (low) menjadi u128
                let d1 = hi_lo(k.lo(), dividend.get_word(j));
                // Mendapatkan divisor sebagai u128
                let d2 = divisor.get_word_u128(0);
                // Hitung quotient dari d1 / d2
                let q = d1 / d2;
                // Hitung sisa dari d1 - d2 * q
                k = d1 - d2 * q;
                // Simpan quotient pada posisi j
                quotient.update_word(j, q.lo());
            }

            // Jika diminta mengembalikan sisa
            if return_remainder {
                // Kembalikan quotient dan sisa k
                return (quotient, U256Muldiv::new(0, k));
            } else {
                // Jika tidak diminta sisa, kembalikan quotient dan 0
                return (quotient, U256Muldiv::new(0, 0));
            }
        }

        // Normalize the division by shifting left
        // Hitung jumlah leading zeros dari kata terakhir divisor
        let s = divisor.get_word(num_divisor_words - 1).leading_zeros();
        // Hitung jumlah leading zeros dari kata terakhir dividend
        let b = dividend.get_word(num_dividend_words - 1).leading_zeros();

        // Conditional carry space for normalized division
        // Menginisialisasi carry space untuk dividend dengan 0
        let mut dividend_carry_space: u64 = 0;
        // Jika dividend memiliki NUM_WORDS kata dan b < s, simpan overflow
        if num_dividend_words == NUM_WORDS && b < s {
            // Simpan bit yang akan overflow dari dividend
            dividend_carry_space = dividend.items[num_dividend_words - 1] >> (U64_RESOLUTION - s);
        }
        // Shift dividend ke kiri sebesar s bit untuk normalisasi
        dividend = dividend.shift_left(s);
        // Shift divisor ke kiri sebesar s bit untuk normalisasi
        divisor = divisor.shift_left(s);

        // Melakukan iterasi untuk setiap posisi quotient dari belakang ke depan
        for j in (0..num_dividend_words - num_divisor_words + 1).rev() {
            // Panggil div_loop untuk menghitung quotient dan dividend pada posisi j
            let result = div_loop(
                j,
                num_divisor_words,
                dividend,
                &mut dividend_carry_space,
                divisor,
                quotient,
            );
            // Perbarui quotient dengan hasil dari div_loop
            quotient = result.0;
            // Perbarui dividend dengan hasil dari div_loop
            dividend = result.1;
        }

        // Jika diminta mengembalikan sisa
        if return_remainder {
            // Shift dividend ke kanan sebesar s bit untuk denormalisasi
            dividend = dividend.shift_right(s);
            // Kembalikan quotient dan dividend (sisa)
            (quotient, dividend)
        } else {
            // Jika tidak diminta sisa, kembalikan quotient dan 0
            (quotient, U256Muldiv::new(0, 0))
        }
    }
}

// Mengimplementasikan trait Display untuk struct U256Muldiv
impl Display for U256Muldiv {
    // Fungsi untuk mengkonversi U256Muldiv ke string representation
    fn fmt(&self, f: &mut Formatter) -> FmtResult {
        // Membuat buffer untuk menyimpan digit-digit hasil konversi
        let mut buf = [0_u8; NUM_WORDS * 20];
        // Menginisialisasi index ke akhir buffer
        let mut i = buf.len() - 1;

        // Membuat konstanta 10 sebagai U256Muldiv
        let ten = U256Muldiv::new(0, 10);
        // Membuat copy dari self untuk diproses
        let mut current = *self;

        // Loop untuk mengkonversi setiap digit
        loop {
            // Bagi current dengan 10 dan dapatkan quotient dan remainder
            let (quotient, remainder) = current.div(ten, true);
            // Dapatkan digit dari remainder (low word)
            let digit = remainder.get_word(0) as u8;
            // Simpan digit sebagai karakter ASCII ('0' + digit)
            buf[i] = digit + b'0';
            // Perbarui current dengan quotient untuk iterasi berikutnya
            current = quotient;

            // Jika current adalah 0, semua digit sudah diproses
            if current.is_zero() {
                break;
            }

            // Pindahkan index ke belakang untuk digit berikutnya
            i -= 1;
        }

        // Konversi buffer ke string dari index i ke akhir buffer
        let s = unsafe { from_utf8_unchecked(&buf[i..]) };

        // Tulis string ke formatter
        f.write_str(s)
    }
}

// Konstanta untuk nilai maksimal u64 sebagai u128
const U64_MAX: u128 = u64::MAX as u128;
// Konstanta untuk resolusi u64 (64 bit)
const U64_RESOLUTION: u32 = 64;

// Mendefinisikan trait LoHi untuk ekstraksi low dan high dari u128
pub trait LoHi {
    // Fungsi untuk mendapatkan low 64-bit sebagai u64
    fn lo(self) -> u64;
    // Fungsi untuk mendapatkan high 64-bit sebagai u64
    fn hi(self) -> u64;
    // Fungsi untuk mendapatkan low 64-bit sebagai u128
    fn lo_u128(self) -> u128;
    // Fungsi untuk mendapatkan high 64-bit sebagai u128
    fn hi_u128(self) -> u128;
}

// Mengimplementasikan trait LoHi untuk tipe u128
impl LoHi for u128 {
    // Fungsi untuk mendapatkan low 64-bit dari u128 sebagai u64
    fn lo(self) -> u64 {
        // Mask dengan U64_MAX dan cast ke u64
        (self & U64_MAX) as u64
    }
    // Fungsi untuk mendapatkan low 64-bit dari u128 sebagai u128
    fn lo_u128(self) -> u128 {
        // Mask dengan U64_MAX untuk mendapatkan 64-bit terakhir
        self & U64_MAX
    }
    // Fungsi untuk mendapatkan high 64-bit dari u128 sebagai u64
    fn hi(self) -> u64 {
        // Shift kanan 64 bit dan cast ke u64
        (self >> U64_RESOLUTION) as u64
    }
    // Fungsi untuk mendapatkan high 64-bit dari u128 sebagai u128
    fn hi_u128(self) -> u128 {
        // Shift kanan 64 bit untuk mendapatkan 64-bit pertama
        self >> U64_RESOLUTION
    }
}

// Fungsi untuk menggabungkan high dan low u64 menjadi u128
pub fn hi_lo(hi: u64, lo: u64) -> u128 {
    // Shift hi ke kiri 64 bit dan OR dengan lo
    (hi as u128) << U64_RESOLUTION | (lo as u128)
}

// Fungsi untuk mengalikan dua u128 dan mengembalikan U256Muldiv
pub fn mul_u256(v: u128, n: u128) -> U256Muldiv {
    // do 128 bits multiply
    //                   nh   nl
    //                *  vh   vl
    //                ----------
    // a0 =              vl * nl
    // a1 =         vl * nh
    // b0 =         vh * nl
    // b1 =  + vh * nh
    //       -------------------
    //        c1h  c1l  c0h  c0l
    //
    // "a0" is optimized away, result is stored directly in c0.  "b1" is
    // optimized away, result is stored directly in c1.
    //

    // Hitung c0 dengan mengalikan low parts dari v dan n
    let mut c0 = v.lo_u128() * n.lo_u128();
    // Hitung a1 dengan mengalikan low v dengan high n
    let a1 = v.lo_u128() * n.hi_u128();
    // Hitung b0 dengan mengalikan high v dengan low n
    let b0 = v.hi_u128() * n.lo_u128();

    // add the high word of a0 to the low words of a1 and b0 using c1 as
    // scrach space to capture the carry.  the low word of the result becomes
    // the final high word of c0
    // Hitung c1 dengan menambahkan high c0, low a1, dan low b0
    let mut c1 = c0.hi_u128() + a1.lo_u128() + b0.lo_u128();

    // Gabungkan high c1 dan low c0 menjadi c0 baru
    c0 = hi_lo(c1.lo(), c0.lo());

    // add the carry from the result above (found in the high word of c1) and
    // the high words of a1 and b0 to b1, the result is c1.
    // Hitung c1 dengan mengalikan high parts dan menambahkan carries
    c1 = v.hi_u128() * n.hi_u128() + c1.hi_u128() + a1.hi_u128() + b0.hi_u128();

    // Kembalikan hasil sebagai U256Muldiv dengan c1 sebagai high dan c0 sebagai low
    U256Muldiv::new(c1, c0)
}

/// Multiply-divide operation with remainder tracking
// Struct untuk menyimpan hasil operasi multiply-divide dengan tracking sisa
#[derive(Debug, Clone, Copy)]
pub struct MulDivResult {
    // Nilai quotient dari operasi pembagian
    quotient: u128,
    // Nilai remainder dari operasi pembagian
    remainder: u128,
}

// Mengimplementasikan method untuk struct MulDivResult
impl MulDivResult {
    // Fungsi untuk membuat MulDivResult baru dari quotient dan remainder
    pub fn new(quotient: u128, remainder: u128) -> Self {
        // Mengembalikan struct dengan quotient dan remainder yang diberikan
        Self { quotient, remainder }
    }

    /// Get the floor value
    // Fungsi untuk mendapatkan nilai floor (quotient)
    pub fn get(&self) -> u128 {
        // Mengembalikan quotient
        self.quotient
    }

    /// Get the ceiling value
    // Fungsi untuk mendapatkan nilai ceiling (quotient + 1 jika ada remainder)
    pub fn get_ceil(&self) -> Result<u128> {
        // Jika ada remainder, tambahkan 1 ke quotient
        if self.remainder != 0 {
            // Mencoba menambahkan 1 dengan pengecekan overflow
            self.quotient
                .checked_add(1)
                .ok_or(error!(ErrorCodes::LibraryMathError))
        } else {
            // Jika tidak ada remainder, kembalikan quotient
            Ok(self.quotient)
        }
    }

    /// Check if there is a remainder
    // Fungsi untuk memeriksa apakah ada remainder
    pub fn has_remainder(&self) -> bool {
        // Mengembalikan true jika remainder tidak nol
        self.remainder != 0
    }

    /// Get the raw quotient and remainder
    // Fungsi untuk mendapatkan quotient dan remainder sebagai tuple
    pub fn into_parts(self) -> (u128, u128) {
        // Mengembalikan tuple (quotient, remainder)
        (self.quotient, self.remainder)
    }
}

/// Helper function: safe multiply-divide with remainder (a * b) / c
/// Returns a MulDivResult that allows caller to control rounding direction
// Fungsi helper untuk operasi multiply-divide yang aman dengan tracking sisa
pub fn safe_multiply_divide_result(a: u128, b: u128, c: u128) -> Result<MulDivResult> {
    // Memverifikasi bahwa c (divisor) tidak nol
    require!(c != 0, ErrorCodes::LibraryDivisionByZero);
    // Mengalikan a dan b menggunakan mul_u256
    let product = mul_u256(a, b);
    // Membuat divisor sebagai U256Muldiv dari c
    let divisor = U256Muldiv::new(0, c);
    // Membagi product dengan divisor dan dapatkan quotient dan remainder
    let (quotient, remainder) = product.div(divisor, true);
    
    // Mengembalikan MulDivResult dengan quotient dan remainder yang dikonversi ke u128
    Ok(MulDivResult::new(
        quotient.try_into_u128()?,
        remainder.try_into_u128()?
    ))
}

/// Helper function: safe multiply-divide-ceil operation (a * b) / c
// Fungsi helper untuk operasi multiply-divide dengan pembulatan ke atas
pub fn safe_multiply_divide_up(a: u128, b: u128, c: u128) -> Result<u128> {
    // Menghitung hasil multiply-divide dengan tracking sisa
    let result = safe_multiply_divide_result(a, b, c)?;
    // Mengembalikan nilai ceiling dari hasil
    result.get_ceil()
}

/// Helper function: safe multiply-divide operation (a * b) / c
// Fungsi helper untuk operasi multiply-divide yang aman
pub fn safe_multiply_divide(a: u128, b: u128, c: u128) -> Result<u128> {
    // Menghitung hasil multiply-divide dengan tracking sisa
    let result = safe_multiply_divide_result(a, b, c)?;
    // Mengembalikan nilai floor dari hasil
    Ok(result.get())
}

// Fungsi helper untuk melakukan satu iterasi pembagian dalam algoritma long division
fn div_loop(
    // Index posisi quotient yang sedang dihitung
    index: usize,
    // Jumlah kata dalam divisor
    num_divisor_words: usize,
    // Dividend yang sedang diproses
    mut dividend: U256Muldiv,
    // Pointer ke carry space untuk dividend
    dividend_carry_space: &mut u64,
    // Divisor yang digunakan
    divisor: U256Muldiv,
    // Quotient yang sedang dibangun
    mut quotient: U256Muldiv,
) -> (U256Muldiv, U256Muldiv) {
    // Memeriksa apakah menggunakan carry space (posisi di akhir array)
    let use_carry = (index + num_divisor_words) == NUM_WORDS;
    // Mendapatkan high word dari dividend (dari carry space atau array)
    let div_hi = if use_carry {
        // Jika menggunakan carry, ambil dari dividend_carry_space
        *dividend_carry_space
    } else {
        // Jika tidak, ambil dari array dividend
        dividend.get_word(index + num_divisor_words)
    };
    // Menggabungkan div_hi dan dividend word sebelumnya menjadi u128
    let d0 = hi_lo(div_hi, dividend.get_word(index + num_divisor_words - 1));
    // Mendapatkan high word dari divisor sebagai u128
    let d1 = divisor.get_word_u128(num_divisor_words - 1);

    // Hitung quotient estimate dengan membagi d0 dengan d1
    let mut qhat = d0 / d1;
    // Hitung remainder estimate
    let mut rhat = d0 - d1 * qhat;

    // Mendapatkan word kedua dari belakang dividend
    let d0_2 = dividend.get_word(index + num_divisor_words - 2);
    // Mendapatkan word kedua dari belakang divisor sebagai u128
    let d1_2 = divisor.get_word_u128(num_divisor_words - 2);

    // Menggabungkan rhat dan d0_2 untuk perbandingan
    let mut cmp1 = hi_lo(rhat.lo(), d0_2);
    // Hitung perkalian qhat dengan d1_2 untuk perbandingan
    let mut cmp2 = qhat.wrapping_mul(d1_2);

    // Melakukan adjustment pada qhat jika diperlukan
    while qhat.hi() != 0 || cmp2 > cmp1 {
        // Kurangi qhat sebesar 1
        qhat -= 1;
        // Tambahkan d1 ke rhat
        rhat += d1;
        // Jika rhat overflow, break dari loop
        if rhat.hi() != 0 {
            break;
        }

        // Perbarui cmp1 dengan rhat baru
        cmp1 = hi_lo(rhat.lo(), cmp1.lo());
        // Kurangi cmp2 dengan d1_2
        cmp2 -= d1_2;
    }

    // Menginisialisasi k untuk menyimpan borrow
    let mut k = 0;
    // Variabel untuk menyimpan hasil intermediate
    let mut t;
    // Melakukan perkalian dan pengurangan untuk setiap kata divisor
    for i in 0..num_divisor_words {
        // Hitung perkalian qhat dengan divisor word
        let p = qhat * (divisor.get_word_u128(i));
        // Hitung t dengan mengurangi dividend word dengan k dan p.lo
        t = (dividend.get_word_u128(index + i))
            .wrapping_sub(k)
            .wrapping_sub(p.lo_u128());
        // Simpan low word dari t ke dividend
        dividend.update_word(index + i, t.lo());
        // Hitung borrow untuk iterasi berikutnya
        k = ((p >> U64_RESOLUTION) as u64).wrapping_sub((t >> U64_RESOLUTION) as u64) as u128;
    }

    // Mendapatkan high word dari dividend (dari carry space atau array)
    let d_head = if use_carry {
        // Jika menggunakan carry, ambil dari dividend_carry_space
        *dividend_carry_space as u128
    } else {
        // Jika tidak, ambil dari array dividend
        dividend.get_word_u128(index + num_divisor_words)
    };

    // Hitung t dengan mengurangi d_head dengan k
    t = d_head.wrapping_sub(k);
    // Simpan hasil ke carry space atau array
    if use_carry {
        // Jika menggunakan carry, simpan ke dividend_carry_space
        *dividend_carry_space = t.lo();
    } else {
        // Jika tidak, simpan ke array dividend
        dividend.update_word(index + num_divisor_words, t.lo());
    }

    // Jika k lebih besar dari d_head, perlu melakukan correction
    if k > d_head {
        // Kurangi qhat sebesar 1
        qhat -= 1;
        // Reset k ke 0
        k = 0;
        // Melakukan penambahan kembali untuk setiap kata divisor
        for i in 0..num_divisor_words {
            // Hitung t dengan menambahkan dividend word, divisor word, dan k
            t = dividend
                .get_word_u128(index + i)
                .wrapping_add(divisor.get_word_u128(i))
                .wrapping_add(k);
            // Simpan low word dari t ke dividend
            dividend.update_word(index + i, t.lo());
            // Hitung carry untuk iterasi berikutnya
            k = t >> U64_RESOLUTION;
        }

        // Hitung new carry dengan menambahkan k ke high word
        let new_carry = dividend
            .get_word_u128(index + num_divisor_words)
            .wrapping_add(k)
            .lo();
        // Simpan new carry ke carry space atau array
        if use_carry {
            // Jika menggunakan carry, simpan ke dividend_carry_space
            *dividend_carry_space = new_carry
        } else {
            // Jika tidak, simpan ke array dividend
            dividend.update_word(
                index + num_divisor_words,
                dividend
                    .get_word_u128(index + num_divisor_words)
                    .wrapping_add(k)
                    .lo(),
            );
        }
    }

    // Simpan qhat ke quotient pada posisi index
    quotient.update_word(index, qhat.lo());

    // Mengembalikan tuple (quotient, dividend) yang sudah diupdate
    (quotient, dividend)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_multiply_divide_up_exact_division() {
        // 10 * 6 / 3 = 20 (no remainder, no ceiling needed)
        assert_eq!(safe_multiply_divide_up(10, 6, 3).unwrap(), 20);
    }

    #[test]
    fn test_safe_multiply_divide_up_with_remainder() {
        // 10 * 7 / 3 = 23.33... -> ceiling = 24
        assert_eq!(safe_multiply_divide_up(10, 7, 3).unwrap(), 24);
        
        // 5 * 3 / 2 = 7.5 -> ceiling = 8
        assert_eq!(safe_multiply_divide_up(5, 3, 2).unwrap(), 8);
    }

    #[test]
    fn test_safe_multiply_divide_up_division_by_zero() {
        assert!(safe_multiply_divide_up(10, 5, 0).is_err());
    }
}