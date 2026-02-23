use anchor_lang::prelude::*;

use crate::{errors::ErrorCodes, math::u256::*};

/// Library that calculates number "tick" and "ratioX48" from this: ratioX48 = (1.0015^tick) * 2^48
/// This library is optimized for u128 calculations in Solana programs.
/// "tick" supports between -16383 and 16383.
/// "ratioX48" supports between 6093 and 13002088133096036565414295
// Mendefinisikan struct TickMath untuk operasi perhitungan tick
pub struct TickMath;

// Mengimplementasikan method dan konstanta untuk struct TickMath
impl TickMath {
    /// The minimum tick that can be passed in get_ratio_at_tick. 1.0015**-16383
    // Konstanta tick minimum yang dapat digunakan
    pub const MIN_TICK: i32 = -16383;
    /// The maximum tick that can be passed in get_ratio_at_tick. 1.0015**16383
    // Konstanta tick maksimum yang dapat digunakan
    pub const MAX_TICK: i32 = 16383;

    /// The spacing between two consecutive ticks. 1.0015
    // Konstanta jarak antar tick berturut-turut
    pub const TICK_SPACING: u128 = 10015;

    /// The cold tick is used to represent that tick is not set
    // Konstanta tick dingin untuk merepresentasikan tick yang tidak diatur
    pub const COLD_TICK: i32 = i32::MIN;

    // script to verify values - https://play.instadapp.io/ioH-QHu1qaJ4pvQEh_OZB
    // Konstanta faktor 0 adalah 2^64
    const FACTOR00: u128 = 0x10000000000000000; // 2^64
    // Konstanta faktor 1 adalah 2^64/1.0015**1
    const FACTOR01: u128 = 0xff9dd7de423466c2; // 2^64/1.0015**1 = 18419115400608638658
    // Konstanta faktor 2 adalah 2^64/1.0015**2
    const FACTOR02: u128 = 0xff3bd55f4488ad27; // 2^64/1.0015**2 = 18391528108445969703
    // Konstanta faktor 3 adalah 2^64/1.0015**4
    const FACTOR03: u128 = 0xfe78410fd6498b74; // 2^64/1.0015**4 = 18336477419114433396
    // Konstanta faktor 4 adalah 2^64/1.0015**8
    const FACTOR04: u128 = 0xfcf2d9987c9be179; // 2^64/1.0015**8 = 18226869890870665593
    // Konstanta faktor 5 adalah 2^64/1.0015**16
    const FACTOR05: u128 = 0xf9ef02c4529258b0; // 2^64/1.0015**16 = 18009616477100071088
    // Konstanta faktor 6 adalah 2^64/1.0015**32
    const FACTOR06: u128 = 0xf402d288133a85a1; // 2^64/1.0015**32 = 17582847377087825313
    // Konstanta faktor 7 adalah 2^64/1.0015**64
    const FACTOR07: u128 = 0xe895615b5beb6386; // 2^64/1.0015**64 = 16759408633341240198
    // Konstanta faktor 8 adalah 2^64/1.0015**128
    const FACTOR08: u128 = 0xd34f17a00ffa00a8; // 2^64/1.0015**128 = 15226414841393184936
    // Konstanta faktor 9 adalah 2^64/1.0015**256
    const FACTOR09: u128 = 0xae6b7961714e2055; // 2^64/1.0015**256 = 12568272644527235157
    // Konstanta faktor 10 adalah 2^64/1.0015**512
    const FACTOR10: u128 = 0x76d6461f27082d75; // 2^64/1.0015**512 = 8563108841104354677
    // Konstanta faktor 11 adalah 2^64/1.0015**1024
    const FACTOR11: u128 = 0x372a3bfe0745d8b7; // 2^64/1.0015**1024 = 3975055583337633975
    // Konstanta faktor 12 adalah 2^64/1.0015**2048
    const FACTOR12: u128 = 0xbe32cbee4897976; // 2^64/1.0015**2048 = 856577552520149366
    // Konstanta faktor 13 adalah 2^64/1.0015**4096
    const FACTOR13: u128 = 0x8d4f70c9ff4925; // 2^64/1.0015**4096 = 39775317560084773
    // Konstanta faktor 14 adalah 2^64/1.0015**8192
    const FACTOR14: u128 = 0x4e009ae55194; // 2^64/1.0015**8192 = 85764505686420

    /// The minimum value that can be returned from get_ratio_at_tick.
    /// Equivalent to get_ratio_at_tick(MIN_TICK). ~ Equivalent to `(1 << 48) * (1.0015**-16383)`   
    // Konstanta rasio X48 minimum yang dapat dikembalikan
    pub const MIN_RATIOX48: u128 = 6093;
    /// The maximum value that can be returned from get_ratio_at_tick.
    /// Equivalent to get_ratio_at_tick(MAX_TICK). ~ Equivalent to `(1 << 48) * (1.0015**16383)`
    // Konstanta rasio X48 maksimum yang dapat dikembalikan
    pub const MAX_RATIOX48: u128 = 13002088133096036565414295;

    // Konstanta rasio skala zero tick adalah 1 << 48
    pub const ZERO_TICK_SCALED_RATIO: u128 = 0x1000000000000; // 1 << 48
    // Konstanta 1e13 untuk perhitungan presisi
    const _1E13: u128 = 10000000000000; // 1e13

    // Konstanta shift adalah 48 bit
    pub const SHIFT: u128 = 48;

    /// Calculate ratioX48 = (1.0015^tick) * 2^48
    ///
    /// # Arguments
    /// * `tick` - The input tick for the above formula
    ///
    /// # Returns
    /// * `Result<u128, ProgramError>` - The ratio or an error if tick is out of bounds
    ///
    /// # Errors
    /// * Returns error if |tick| > MAX_TICK
    // Fungsi untuk menghitung rasio X48 dari tick
    pub fn get_ratio_at_tick(tick: i32) -> Result<u128> {
        // Memverifikasi bahwa tick berada dalam batas MIN_TICK dan MAX_TICK
        require!(
            tick >= Self::MIN_TICK && tick <= Self::MAX_TICK,
            ErrorCodes::LibraryTickOutOfBounds
        );

        // Mengkonversi tick ke nilai absolut dan menyimpannya sebagai u32
        let abs_tick = tick.abs() as u32;
        // Menginisialisasi faktor dengan FACTOR00 (2^64)
        let mut factor = Self::FACTOR00;

        // Memeriksa bit 0 dari abs_tick (2^0 = 1)
        if abs_tick & 0x1 != 0 {
            // Jika bit 0 set, gunakan FACTOR01
            factor = Self::FACTOR01;
        }
        // Memeriksa bit 1 dari abs_tick (2^1 = 2)
        if abs_tick & 0x2 != 0 {
            // Jika bit 1 set, kalikan faktor dengan FACTOR02 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR02)?;
        }
        // Memeriksa bit 2 dari abs_tick (2^2 = 4)
        if abs_tick & 0x4 != 0 {
            // Jika bit 2 set, kalikan faktor dengan FACTOR03 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR03)?;
        }
        // Memeriksa bit 3 dari abs_tick (2^3 = 8)
        if abs_tick & 0x8 != 0 {
            // Jika bit 3 set, kalikan faktor dengan FACTOR04 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR04)?;
        }
        // Memeriksa bit 4 dari abs_tick (2^4 = 16)
        if abs_tick & 0x10 != 0 {
            // Jika bit 4 set, kalikan faktor dengan FACTOR05 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR05)?;
        }
        // Memeriksa bit 5 dari abs_tick (2^5 = 32)
        if abs_tick & 0x20 != 0 {
            // Jika bit 5 set, kalikan faktor dengan FACTOR06 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR06)?;
        }
        // Memeriksa bit 6 dari abs_tick (2^6 = 64)
        if abs_tick & 0x40 != 0 {
            // Jika bit 6 set, kalikan faktor dengan FACTOR07 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR07)?;
        }
        // Memeriksa bit 7 dari abs_tick (2^7 = 128)
        if abs_tick & 0x80 != 0 {
            // Jika bit 7 set, kalikan faktor dengan FACTOR08 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR08)?;
        }
        // Memeriksa bit 8 dari abs_tick (2^8 = 256)
        if abs_tick & 0x100 != 0 {
            // Jika bit 8 set, kalikan faktor dengan FACTOR09 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR09)?;
        }
        // Memeriksa bit 9 dari abs_tick (2^9 = 512)
        if abs_tick & 0x200 != 0 {
            // Jika bit 9 set, kalikan faktor dengan FACTOR10 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR10)?;
        }
        // Memeriksa bit 10 dari abs_tick (2^10 = 1024)
        if abs_tick & 0x400 != 0 {
            // Jika bit 10 set, kalikan faktor dengan FACTOR11 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR11)?;
        }
        // Memeriksa bit 11 dari abs_tick (2^11 = 2048)
        if abs_tick & 0x800 != 0 {
            // Jika bit 11 set, kalikan faktor dengan FACTOR12 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR12)?;
        }
        // Memeriksa bit 12 dari abs_tick (2^12 = 4096)
        if abs_tick & 0x1000 != 0 {
            // Jika bit 12 set, kalikan faktor dengan FACTOR13 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR13)?;
        }
        // Memeriksa bit 13 dari abs_tick (2^13 = 8192)
        if abs_tick & 0x2000 != 0 {
            // Jika bit 13 set, kalikan faktor dengan FACTOR14 dan shift kanan 64 bit
            factor = Self::mul_shift_64(factor, Self::FACTOR14)?;
        }

        // Menginisialisasi presisi dengan 0
        let mut precision = 0u128;

        // Memeriksa apakah tick adalah positif
        if tick >= 0 {
            // For positive ticks, take reciprocal to get 1.0015^|tick|
            // Menghitung kebalikan dari faktor untuk tick positif
            factor = u128::MAX / factor;
            // Round up for precision
            // Memeriksa apakah ada sisa pembagian untuk pembulatan ke atas
            if factor % 0x10000 != 0 {
                // Jika ada sisa, set presisi ke 1 untuk pembulatan ke atas
                precision = 1;
            }
        }

        // Menghitung rasio X48 dengan shift kanan 16 bit dan menambahkan presisi
        let ratio_x48 = (factor >> 16) + precision;

        // Mengembalikan rasio X48 dalam Ok
        Ok(ratio_x48)
    }

    /// Calculate tick from ratioX48 where ratioX48 = (1.0015^tick) * 2^48
    ///
    /// # Arguments
    /// * `ratio_x48` - The input ratio
    ///
    /// # Returns
    /// * `Result<(i32, u128), ProgramError>` - (tick, perfect_ratio_x48) or error
    ///
    /// # Errors
    /// * Returns error if ratio_x48 is out of valid bounds
    // Fungsi untuk menghitung tick dari rasio X48
    pub fn get_tick_at_ratio(ratio_x48: u128) -> Result<(i32, u128)> {
        // Memverifikasi bahwa rasio X48 berada dalam batas MIN_RATIOX48 dan MAX_RATIOX48
        require!(
            ratio_x48 >= Self::MIN_RATIOX48 && ratio_x48 <= Self::MAX_RATIOX48,
            ErrorCodes::LibraryTickRatioOutOfBounds
        );

        // Memeriksa apakah rasio X48 lebih kecil dari ZERO_TICK_SCALED_RATIO (tick negatif)
        let is_negative = ratio_x48 < Self::ZERO_TICK_SCALED_RATIO;
        // Menghitung faktor awal berdasarkan apakah tick negatif atau positif
        let mut factor = if is_negative {
            // For ratios < 1 (negative ticks)
            // Untuk rasio < 1, hitung faktor dengan membagi ZERO_TICK_SCALED_RATIO * _1E13 dengan rasio X48
            safe_multiply_divide(Self::ZERO_TICK_SCALED_RATIO, Self::_1E13, ratio_x48)?
        } else {
            // For ratios >= 1 (positive ticks)
            // Untuk rasio >= 1, hitung faktor dengan membagi rasio X48 * _1E13 dengan ZERO_TICK_SCALED_RATIO
            safe_multiply_divide(ratio_x48, Self::_1E13, Self::ZERO_TICK_SCALED_RATIO)?
        };

        // Menginisialisasi tick dengan 0
        let mut tick = 0i32;

        // Binary search through powers of 2
        // Thresholds are (1.0015^(2^n)) * 1E13
        // https://play.instadapp.io/Z_QfIaO0h8kUQ2A-GwkP9
        // Memeriksa apakah faktor >= threshold untuk 2^13 = 8192
        if factor >= 2150859953785115391 {
            // 2^13 = 8192
            // Set bit 13 pada tick
            tick |= 0x2000;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 2150859953785115391)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^12 = 4096
        if factor >= 4637736467054931 {
            // 2^12 = 4096
            // Set bit 12 pada tick
            tick |= 0x1000;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 4637736467054931)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^11 = 2048
        if factor >= 215354044936586 {
            // 2^11 = 2048
            // Set bit 11 pada tick
            tick |= 0x800;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 215354044936586)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^10 = 1024
        if factor >= 46406254420777 {
            // 2^10 = 1024
            // Set bit 10 pada tick
            tick |= 0x400;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 46406254420777)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^9 = 512
        if factor >= 21542110950596 {
            // 2^9 = 512
            // Set bit 9 pada tick
            tick |= 0x200;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 21542110950596)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^8 = 256
        if factor >= 14677230989051 {
            // 2^8 = 256
            // Set bit 8 pada tick
            tick |= 0x100;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 14677230989051)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^7 = 128
        if factor >= 12114962232319 {
            // 2^7 = 128
            // Set bit 7 pada tick
            tick |= 0x80;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 12114962232319)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^6 = 64
        if factor >= 11006798913544 {
            // 2^6 = 64
            // Set bit 6 pada tick
            tick |= 0x40;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 11006798913544)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^5 = 32
        if factor >= 10491329235871 {
            // 2^5 = 32
            // Set bit 5 pada tick
            tick |= 0x20;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 10491329235871)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^4 = 16
        if factor >= 10242718992470 {
            // 2^4 = 16
            // Set bit 4 pada tick
            tick |= 0x10;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 10242718992470)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^3 = 8
        if factor >= 10120631893548 {
            // 2^3 = 8
            // Set bit 3 pada tick
            tick |= 0x8;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 10120631893548)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^2 = 4
        if factor >= 10060135135051 {
            // 2^2 = 4
            // Set bit 2 pada tick
            tick |= 0x4;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 10060135135051)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^1 = 2
        if factor >= 10030022500000 {
            // 2^1 = 2
            // Set bit 1 pada tick
            tick |= 0x2;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 10030022500000)?;
        }
        // Memeriksa apakah faktor >= threshold untuk 2^0 = 1
        if factor >= 10015000000000 {
            // 2^0 = 1
            // Set bit 0 pada tick
            tick |= 0x1;
            // Perbarui faktor dengan membagi dengan threshold
            factor = safe_multiply_divide(factor, Self::_1E13, 10015000000000)?;
        }

        // Menghitung rasio X48 yang sempurna berdasarkan apakah tick negatif atau positif
        let perfect_ratio_x48 = if is_negative {
            // For negative ticks
            // Menggunakan bitwise NOT untuk membuat tick negatif
            tick = !tick; // Bitwise NOT to make negative
            // Menghitung rasio X48 sempurna dengan membagi rasio X48 * faktor dengan konstanta
            safe_multiply_divide(ratio_x48, factor, 10015000000000)?
        } else {
            // For positive ticks
            // Menghitung rasio X48 sempurna dengan membagi rasio X48 * _1E13 dengan faktor
            safe_multiply_divide(ratio_x48, Self::_1E13, factor)?
        };

        // Verify perfect ratio is not greater than input ratio
        // Memverifikasi bahwa rasio X48 sempurna tidak lebih besar dari rasio X48 input
        require!(
            perfect_ratio_x48 <= ratio_x48,
            ErrorCodes::LibraryTickInvalidPerfectRatio
        );

        // Mengembalikan tuple (tick, perfect_ratio_x48) dalam Ok
        Ok((tick, perfect_ratio_x48))
    }

    // Fungsi helper untuk mengalikan dua u128 dan shift kanan 64 bit
    fn mul_shift_64(n0: u128, n1: u128) -> Result<u128> {
        // Mengalikan n0 dan n1 menggunakan mul_u256, shift kanan 64 bit, dan konversi ke u128
        Ok(mul_u256(n0, n1).shift_right(64).try_into_u128()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_ratio_at_tick_zero() {
        let ratio = TickMath::get_ratio_at_tick(0).unwrap();
        assert_eq!(ratio, TickMath::ZERO_TICK_SCALED_RATIO);
    }

    #[test]
    fn test_get_ratio_at_tick_positive() {
        let ratio = TickMath::get_ratio_at_tick(1).unwrap();
        assert!(ratio > TickMath::ZERO_TICK_SCALED_RATIO);
    }

    #[test]
    fn test_get_ratio_at_tick_negative() {
        let ratio = TickMath::get_ratio_at_tick(-1).unwrap();
        assert!(ratio < TickMath::ZERO_TICK_SCALED_RATIO);
    }

    #[test]
    fn test_get_tick_at_ratio_round_trip() {
        let original_tick = -462;
        let ratio = TickMath::get_ratio_at_tick(original_tick).unwrap();
        let (recovered_tick, _) = TickMath::get_tick_at_ratio(ratio).unwrap();
        assert_eq!(recovered_tick, original_tick);
    }

    #[test]
    fn test_bounds() {
        // Test max tick
        let max_ratio = TickMath::get_ratio_at_tick(TickMath::MAX_TICK).unwrap();
        assert!(max_ratio <= TickMath::MAX_RATIOX48);

        // Test min tick
        let min_ratio = TickMath::get_ratio_at_tick(TickMath::MIN_TICK).unwrap();
        assert!(min_ratio >= TickMath::MIN_RATIOX48);
    }
}
