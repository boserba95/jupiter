use anchor_lang::prelude::*;

use crate::errors::ErrorCodes;

/// @title Extended version of BigMathMinified. Implements functions for normal operators (*, /, etc) modified to interact with big numbers.
/// @notice this is an optimized version mainly created by taking Fluid vault's codebase into consideration so it's use is limited for other cases.

// Ukuran koefisien untuk debt factor adalah 35 bit
const COEFFICIENT_SIZE_DEBT_FACTOR: u8 = 35;
// Ukuran eksponen untuk debt factor adalah 15 bit
const EXPONENT_SIZE_DEBT_FACTOR: u8 = 15;
// Nilai maksimal eksponen debt factor adalah 2^15 - 1 = 32767
const EXPONENT_MAX_DEBT_FACTOR: u64 = (1 << EXPONENT_SIZE_DEBT_FACTOR) - 1;
// Konstanta desimal debt factor adalah 2^14 = 16384
const DECIMALS_DEBT_FACTOR: u64 = 16384;
// Nilai maksimal mask debt factor adalah 2^50 - 1 (35 + 15 bit)
pub const MAX_MASK_DEBT_FACTOR: u64 =
    (1 << (COEFFICIENT_SIZE_DEBT_FACTOR + EXPONENT_SIZE_DEBT_FACTOR)) - 1;

// Koefisien maksimal adalah 2^35 - 1
#[allow(dead_code)]
const COEFFICIENT_MAX: u64 = (1 << COEFFICIENT_SIZE_DEBT_FACTOR) - 1;
// Koefisien minimal adalah 2^34 (bit ke-35 selalu 1)
#[allow(dead_code)]
const COEFFICIENT_MIN: u64 = 1 << (COEFFICIENT_SIZE_DEBT_FACTOR - 1);

// Presisi standar adalah 64 bit
pub const PRECISION: u8 = 64;
// Nilai 2^64 dalam tipe u128
pub const TWO_POWER_64: u128 = 1 << PRECISION;
// Nilai 2^69 - 1 untuk pengecekan overflow
const TWO_POWER_69_MINUS_1: u128 = (1 << 69) - 1;

// Jumlah koefisien dan presisi adalah 35 + 64 = 99 bit
const COEFFICIENT_PLUS_PRECISION: u8 = COEFFICIENT_SIZE_DEBT_FACTOR + PRECISION; // 99
// Jumlah koefisien dan presisi dikurangi 1 adalah 98 bit
const COEFFICIENT_PLUS_PRECISION_MINUS_1: u8 = COEFFICIENT_PLUS_PRECISION - 1; // 98
// Nilai 2^98 - 1 untuk pengecekan MSB
const TWO_POWER_COEFFICIENT_PLUS_PRECISION_MINUS_1: u128 =
    (1 << COEFFICIENT_PLUS_PRECISION_MINUS_1) - 1; // (1 << 98) - 1
// Nilai 2^97 - 1 untuk pengecekan MSB alternatif
const TWO_POWER_COEFFICIENT_PLUS_PRECISION_MINUS_1_MINUS_1: u128 =
    (1 << (COEFFICIENT_PLUS_PRECISION_MINUS_1 - 1)) - 1; // (1 << 97) - 1

/// Multiplies a `normal` number with a `big_number1` and then divides by `big_number2`.
///
/// For vault's use case MUST always:
/// - bigNumbers have exponent size 15 bits
/// - bigNumbers have coefficient size 35 bits and have 35th bit always 1
/// - big_number1 (debt factor) always have exponent >= 1 & <= 16384
/// - big_number2 (connection factor) always have exponent >= 1 & <= 32767
/// - big_number2 always >= big_number1
/// - normal is positionRawDebt and is always within 10000 and u64::MAX
///
/// # Returns
/// normal * big_number1 / big_number2
// Fungsi untuk mengalikan bilangan normal dengan big_number1 kemudian dibagi big_number2
pub fn mul_div_normal(normal: u64, big_number1: u64, big_number2: u64) -> Result<u64> {
    // Jika salah satu big_number adalah 0, kembalikan 0
    if big_number1 == 0 || big_number2 == 0 {
        return Ok(0);
    }

    // Ekstrak eksponen dari big_number1 dengan masking 15 bit terakhir
    let exponent1 = big_number1 & EXPONENT_MAX_DEBT_FACTOR;
    // Ekstrak eksponen dari big_number2 dengan masking 15 bit terakhir
    let exponent2 = big_number2 & EXPONENT_MAX_DEBT_FACTOR;

    // Jika eksponen2 lebih kecil dari eksponen1, kembalikan error (seharusnya tidak terjadi)
    if exponent2 < exponent1 {
        return Err(error!(ErrorCodes::LibraryBnError)); // Should never happen per requirements
    }

    // Hitung selisih eksponen (eksponen2 - eksponen1)
    let net_exponent = exponent2 - exponent1;

    // Jika selisih eksponen kurang dari 129, lakukan perhitungan normal
    if net_exponent < 129 {
        // Ekstrak koefisien dari big_number1 dengan shift 15 bit ke kanan
        let coefficient1 = big_number1 >> EXPONENT_SIZE_DEBT_FACTOR;
        // Ekstrak koefisien dari big_number2 dengan shift 15 bit ke kanan
        let coefficient2 = big_number2 >> EXPONENT_SIZE_DEBT_FACTOR;

        // Hitung pembilang: normal * koefisien1 menggunakan u128 untuk mencegah overflow
        // Calculate (normal * coefficient1) / (coefficient2 << net_exponent)
        // Use u128 for intermediate calculations to prevent overflow
        let numerator: u128 = (normal as u128) * (coefficient1 as u128);
        // Hitung penyebut: koefisien2 << selisih_eksponen dengan pengecekan overflow
        let denominator: u128 = match (coefficient2 as u128).checked_shl(net_exponent as u32) {
            Some(val) => val,
            None => return Ok(0),
        };

        // Jika penyebut adalah 0, kembalikan error pembagian dengan nol
        if denominator == 0 {
            return Err(error!(ErrorCodes::LibraryDivisionByZero));
        }

        // Hitung hasil pembagian dan periksa apakah melebihi u64::MAX
        let result = numerator / denominator;
        // Jika hasil melebihi u64::MAX, kembalikan error overflow
        if result > u64::MAX as u128 {
            return Err(error!(ErrorCodes::LibraryBnError));
        }

        // Kembalikan hasil sebagai u64
        Ok(result as u64)
    } else {
        // Jika selisih eksponen >= 129, hasil akan selalu 0
        Ok(0)
    }
}

/// Multiplies a `big_number` with normal `number1` and then divides by `TWO_POWER_64`.
///
/// For vault's use case (calculating new branch debt factor after liquidation):
/// - number1 is debtFactor, initialized as TWO_POWER_64 and reduced from there
/// - big_number is branch debt factor, which starts with specific values and reduces
/// - big_number must have exponent size 15 bits and be >= 1 & <= 16384
/// - big_number must have coefficient size 35 bits and have 35th bit always 1
///
/// # Returns
/// big_number * number1 / TWO_POWER_64
// Fungsi untuk mengalikan big_number dengan number1 kemudian dibagi TWO_POWER_64
pub fn mul_div_big_number(big_number: u64, number1: u128) -> Result<u64> {
    // Jika salah satu input adalah 0, kembalikan 0
    if big_number == 0 || number1 == 0 {
        return Ok(0);
    }

    // Ekstrak koefisien dari big_number dengan shift 15 bit ke kanan
    let coefficient = big_number >> EXPONENT_SIZE_DEBT_FACTOR;
    // Ekstrak eksponen dari big_number dengan masking 15 bit terakhir
    let exponent = big_number & EXPONENT_MAX_DEBT_FACTOR;

    // Hitung pembilang hasil: koefisien * number1 menggunakan u128
    let result_numerator: u128 = (coefficient as u128) * number1;

    // Cari posisi bit paling signifikan dari hasil pembilang
    let mut diff: u8;
    // Jika hasil pembilang lebih besar dari 2^98 - 1, set diff ke 99
    if result_numerator > TWO_POWER_COEFFICIENT_PLUS_PRECISION_MINUS_1 {
        diff = COEFFICIENT_PLUS_PRECISION;
    // Jika hasil pembilang lebih besar dari 2^97 - 1, set diff ke 98
    } else if result_numerator > TWO_POWER_COEFFICIENT_PLUS_PRECISION_MINUS_1_MINUS_1 {
        diff = COEFFICIENT_PLUS_PRECISION_MINUS_1;
    // Jika tidak, hitung MSB secara manual
    } else {
        diff = most_significant_bit(result_numerator);
    }

    // Hitung selisih bit untuk membuat hasil pembilang menjadi 35 bit lagi
    diff = diff.saturating_sub(COEFFICIENT_SIZE_DEBT_FACTOR);

    // Shift hasil pembilang ke kanan sebesar diff untuk mendapatkan koefisien yang disesuaikan
    let adjusted_coefficient = (result_numerator >> diff) as u64;

    // Hitung eksponen baru dengan menambahkan diff ke eksponen lama
    let result_exponent = exponent.saturating_add(diff as u64);

    // Bagi dengan TWO_POWER_64 dengan mengurangi eksponen sebesar 64
    // Jika eksponen hasil lebih besar dari PRECISION (64), lakukan pembagian
    if result_exponent > PRECISION as u64 {
        // Hitung eksponen akhir dengan mengurangi PRECISION dari eksponen hasil
        let final_exponent = result_exponent - PRECISION as u64;

        // Periksa apakah eksponen akhir tidak melebihi maksimal eksponen
        if final_exponent > EXPONENT_MAX_DEBT_FACTOR {
            return Err(error!(ErrorCodes::LibraryBnError));
        }

        // Gabungkan koefisien dan eksponen: (koefisien << 15) | eksponen
        Ok((adjusted_coefficient << EXPONENT_SIZE_DEBT_FACTOR) | final_exponent)
    } else {
        // Jika eksponen akan underflow, kembalikan error
        // Debt factor should never become a BigNumber with exponent <= 0
        Err(error!(ErrorCodes::LibraryBnError))
    }
}

/// Multiplies a `big_number1` with another `big_number2`.
///
/// For vault's use case (calculating connection factor of merged branches):
/// - bigNumbers must have exponent size 15 bits and be >= 1 & <= 32767
/// - bigNumber must have coefficient size 35 bits and have 35th bit always 1
/// - Sum of exponents should be > 16384
///
/// # Returns
/// BigNumber format with coefficient and exponent
// Fungsi untuk mengalikan dua big_number
pub fn mul_big_number(big_number1: u64, big_number2: u64) -> Result<u64> {
    // Ekstrak koefisien dari big_number1 dengan shift 15 bit ke kanan
    let coefficient1: u64 = big_number1 >> EXPONENT_SIZE_DEBT_FACTOR;
    // Ekstrak koefisien dari big_number2 dengan shift 15 bit ke kanan
    let coefficient2: u64 = big_number2 >> EXPONENT_SIZE_DEBT_FACTOR;
    // Ekstrak eksponen dari big_number1 dengan masking 15 bit terakhir
    let exponent1: u64 = big_number1 & EXPONENT_MAX_DEBT_FACTOR;
    // Ekstrak eksponen dari big_number2 dengan masking 15 bit terakhir
    let exponent2: u64 = big_number2 & EXPONENT_MAX_DEBT_FACTOR;

    // Hitung koefisien hasil: koefisien1 * koefisien2 menggunakan u128
    // res coefficient at max can be 34359738367 * 34359738367 = 1180591620648691826689 (X35 * X35 fits in 70 bits)
    let res_coefficient: u128 = (coefficient1 as u128) * (coefficient2 as u128);

    // Tentukan panjang overflow berdasarkan ukuran hasil koefisien
    // Jika hasil koefisien lebih besar dari 2^69 - 1, overflow_len adalah 35
    let overflow_len = if res_coefficient > TWO_POWER_69_MINUS_1 {
        COEFFICIENT_SIZE_DEBT_FACTOR as u64
    // Jika tidak, overflow_len adalah 34
    } else {
        (COEFFICIENT_SIZE_DEBT_FACTOR - 1) as u64
    };

    // Sesuaikan koefisien agar muat dalam 35 bit dengan shift ke kanan sebesar overflow_len
    let adjusted_coefficient = (res_coefficient >> overflow_len) as u64;

    // Hitung eksponen hasil: eksponen1 + eksponen2 + overflow_len
    let res_exponent = exponent1 + exponent2 + overflow_len;

    // Periksa apakah eksponen hasil kurang dari DECIMALS_DEBT_FACTOR (16384)
    if res_exponent < DECIMALS_DEBT_FACTOR {
        return Err(error!(ErrorCodes::LibraryBnError));
    }

    // Sesuaikan eksponen dengan mengurangi DECIMALS_DEBT_FACTOR
    let final_exponent = res_exponent - DECIMALS_DEBT_FACTOR;

    // Periksa apakah eksponen akhir melebihi maksimal eksponen
    if final_exponent > EXPONENT_MAX_DEBT_FACTOR {
        // Jika eksponen melebihi maksimal, pengguna ~100% liquidated, kembalikan MAX_MASK
        return Ok(MAX_MASK_DEBT_FACTOR);
    }

    // Gabungkan koefisien dan eksponen: (koefisien << 15) | eksponen
    Ok((adjusted_coefficient << EXPONENT_SIZE_DEBT_FACTOR) | final_exponent)
}

/// Divides a `big_number1` by `big_number2`.
///
/// For vault's use case (calculating connectionFactor):
/// - Numbers must have exponent size 15 bits and be >= 1 & <= 16384
/// - Numbers must have coefficient size 35 bits and have 35th bit always 1
/// - Numbers must never be 0
///
/// # Returns
/// BigNumber format with coefficient and exponent
// Fungsi untuk membagi big_number1 dengan big_number2
pub fn div_big_number(big_number1: u64, big_number2: u64) -> Result<u64> {
    // Jika big_number1 adalah 0, kembalikan 0
    if big_number1 == 0 {
        return Ok(0);
    }
    // Jika big_number2 adalah 0, kembalikan error pembagian dengan nol
    if big_number2 == 0 {
        return Err(error!(ErrorCodes::LibraryDivisionByZero));
    }

    // Ekstrak koefisien dari big_number1 dengan shift 15 bit ke kanan
    let coefficient1 = big_number1 >> EXPONENT_SIZE_DEBT_FACTOR;
    // Ekstrak koefisien dari big_number2 dengan shift 15 bit ke kanan
    let coefficient2 = big_number2 >> EXPONENT_SIZE_DEBT_FACTOR;
    // Ekstrak eksponen dari big_number1 dengan masking 15 bit terakhir
    let exponent1 = big_number1 & EXPONENT_MAX_DEBT_FACTOR;
    // Ekstrak eksponen dari big_number2 dengan masking 15 bit terakhir
    let exponent2 = big_number2 & EXPONENT_MAX_DEBT_FACTOR;

    // Periksa apakah koefisien2 adalah 0 untuk mencegah pembagian dengan nol
    if coefficient2 == 0 {
        return Err(error!(ErrorCodes::LibraryDivisionByZero));
    }

    // Hitung koefisien hasil: (koefisien1 << 64) / koefisien2 menggunakan u128
    // Calculate result coefficient: (coefficient1 << PRECISION) / coefficient2
    let res_coefficient: u128 =
        ((coefficient1 as u128) << PRECISION as u128) / (coefficient2 as u128);

    // Tentukan panjang overflow berdasarkan hasil koefisien
    // Jika (res_coefficient >> 64) == 1, overflow_len adalah 65
    let overflow_len = if (res_coefficient >> PRECISION as u128) == 1 {
        (PRECISION + 1) as u64
    // Jika tidak, overflow_len adalah 64
    } else {
        PRECISION as u64
    };

    // Sesuaikan panjang overflow dengan mengurangi COEFFICIENT_SIZE_DEBT_FACTOR (35)
    let adjusted_overflow_len = overflow_len - COEFFICIENT_SIZE_DEBT_FACTOR as u64;

    // Sesuaikan koefisien agar muat dalam 35 bit dengan shift ke kanan sebesar adjusted_overflow_len
    let adjusted_coefficient = (res_coefficient >> adjusted_overflow_len) as u64;

    // Hitung bagian penambahan eksponen: eksponen1 + DECIMALS_DEBT_FACTOR + adjusted_overflow_len
    let addition_part = exponent1 + DECIMALS_DEBT_FACTOR + adjusted_overflow_len;
    // Hitung bagian pengurangan eksponen: eksponen2 + PRECISION (64)
    let subtraction_part = exponent2 + PRECISION as u64;

    // Periksa apakah bagian penambahan lebih besar dari bagian pengurangan
    if addition_part > subtraction_part {
        // Hitung eksponen akhir dengan mengurangi bagian pengurangan dari bagian penambahan
        let final_exponent = addition_part - subtraction_part;

        // Periksa apakah eksponen akhir tidak melebihi maksimal eksponen
        if final_exponent > EXPONENT_MAX_DEBT_FACTOR {
            return Err(error!(ErrorCodes::LibraryBnError));
        }

        // Gabungkan koefisien dan eksponen: (koefisien << 15) | eksponen
        Ok((adjusted_coefficient << EXPONENT_SIZE_DEBT_FACTOR) | final_exponent)
    } else {
        // Jika eksponen akan underflow, kembalikan error
        // Connection factor should never become a BigNumber with exponent <= 0
        Err(error!(ErrorCodes::LibraryBnError))
    }
}

/// Gets the most significant bit position of a number (1-indexed)
/// Returns 0 for input 0, otherwise returns the position of the highest set bit
// Fungsi untuk mendapatkan posisi bit paling signifikan dari suatu bilangan (1-indexed)
pub fn most_significant_bit(normal: u128) -> u8 {
    // Jika input adalah 0, kembalikan 0
    if normal == 0 {
        return 0;
    }

    // Gunakan built-in leading_zeros untuk akurasi dan performa
    // Use built-in leading_zeros for accuracy and performance
    // leading_zeros counts from the left, so MSB position is 128 - leading_zeros
    // But we want 1-indexed position, so it's 128 - leading_zeros
    // Hitung posisi MSB: 128 - jumlah leading zeros
    128 - (normal.leading_zeros() as u8)
}

#[allow(dead_code)]
/// Helper function to create a big number from coefficient and exponent
// Fungsi helper untuk membuat big_number dari koefisien dan eksponen
fn create_big_number(coefficient: u64, exponent: u64) -> u64 {
    // Gabungkan koefisien dan eksponen: (koefisien << 15) | eksponen
    (coefficient << EXPONENT_SIZE_DEBT_FACTOR) | exponent
}

#[allow(dead_code)]
/// Helper function to extract coefficient from big number
// Fungsi helper untuk mengekstrak koefisien dari big_number
fn extract_coefficient(big_number: u64) -> u64 {
    // Shift big_number ke kanan sebesar 15 bit untuk mendapatkan koefisien
    big_number >> EXPONENT_SIZE_DEBT_FACTOR
}

#[allow(dead_code)]
/// Helper function to extract exponent from big number
// Fungsi helper untuk mengekstrak eksponen dari big_number
fn extract_exponent(big_number: u64) -> u64 {
    // Mask big_number dengan EXPONENT_MAX_DEBT_FACTOR untuk mendapatkan 15 bit terakhir
    big_number & EXPONENT_MAX_DEBT_FACTOR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_most_significant_bit() {
        assert_eq!(most_significant_bit(0), 0);
        assert_eq!(most_significant_bit(1), 1);
        assert_eq!(most_significant_bit(2), 2);
        assert_eq!(most_significant_bit(3), 2);
        assert_eq!(most_significant_bit(4), 3);
        assert_eq!(most_significant_bit(7), 3);
        assert_eq!(most_significant_bit(8), 4);
        assert_eq!(most_significant_bit(15), 4);
        assert_eq!(most_significant_bit(16), 5);
        assert_eq!(most_significant_bit(255), 8);
        assert_eq!(most_significant_bit(256), 9);
        assert_eq!(most_significant_bit(u128::MAX), 128);
    }

    #[test]
    fn test_big_number_format() {
        // Test that we can create and extract BigNumbers correctly
        let coefficient = COEFFICIENT_MAX; // 35 bits all set
        let exponent = 100u64;
        let big_number = create_big_number(coefficient, exponent);

        let extracted_coeff = extract_coefficient(big_number);
        let extracted_exp = extract_exponent(big_number);

        assert_eq!(extracted_coeff, coefficient);
        assert_eq!(extracted_exp, exponent);
    }

    // ===== mul_div_normal tests =====

    #[test]
    fn test_mul_div_normal_normal_is_zero() {
        let normal1 = 0;
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16384);
        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result = mul_div_normal(normal1, big_number1, big_number2).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_mul_div_normal_big_number1_is_zero() {
        let normal1 = 17179869184;
        let big_number1 = 0;
        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result = mul_div_normal(normal1, big_number1, big_number2).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_mul_div_normal_all_same_numbers() {
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16384);
        let normal1 = 17179869184;

        let result = mul_div_normal(normal1, big_number1, big_number1).unwrap();
        assert_eq!(result, 17179869184);

        let normal2 = 34359738367;
        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result2 = mul_div_normal(normal2, big_number2, big_number2).unwrap();
        // Allowing for 1 unit precision loss
        assert!((result2 as i64 - COEFFICIENT_MAX as i64).abs() <= 1);
    }

    #[test]
    fn test_mul_div_normal_with_smallest_value_for_first_number() {
        let normal1 = 17179869184;
        let big_number1 = create_big_number(25769803775, 16384);
        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result = mul_div_normal(normal1, big_number1, big_number2).unwrap();
        assert_eq!(result, 12884901887);
    }

    #[test]
    fn test_mul_div_normal_with_smallest_value_for_second_number() {
        let normal1 = 25769803775;
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16384);
        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result = mul_div_normal(normal1, big_number1, big_number2).unwrap();
        assert_eq!(result, 12884901887);
    }

    // ===== mul_div_big_number tests =====

    #[test]
    fn test_mul_div_big_number_multiplication_of_same_big_number() {
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16384);
        let normal1 = 17179869184;

        let result = mul_div_big_number(big_number1, normal1).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, COEFFICIENT_MIN);
        assert_eq!(exponent, 16354);

        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);
        let normal2 = 34359738367;

        let result2 = mul_div_big_number(big_number2, normal2).unwrap();
        let coefficient2 = extract_coefficient(result2);
        let exponent2 = extract_exponent(result2);

        assert_eq!(coefficient2, 34359738366);
        assert_eq!(exponent2, 16355);
    }

    #[test]
    fn test_mul_div_big_number_multiplication_of_doubled_big_number() {
        let big_number1 = create_big_number(COEFFICIENT_MAX, 16384);
        let normal1 = 34359738367 * 2; // multiplication by 2

        let result = mul_div_big_number(big_number1, normal1).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, 34359738366);
        assert_eq!(exponent, 16356);
    }

    // ===== mul_big_number tests =====

    #[test]
    fn test_mul_big_number_return_max_mask() {
        // Make resExponent equals EXPONENT_MAX_DEBT_FACTOR which will lead to return MAX_MASK_DEBT_FACTOR
        let exponent1 = 24559;
        let exponent2 = 24559;
        let coefficient1 = COEFFICIENT_MIN;
        let coefficient2 = COEFFICIENT_MIN;

        let big_number1 = create_big_number(coefficient1, exponent1);
        let big_number2 = create_big_number(coefficient2, exponent2);

        let result = mul_big_number(big_number1, big_number2).unwrap();
        assert_eq!(result, MAX_MASK_DEBT_FACTOR);
    }

    #[test]
    fn test_mul_big_number_right_below_max_debt_factor() {
        // Make resExponent right BELOW EXPONENT_MAX_DEBT_FACTOR
        let coefficient1 = COEFFICIENT_MIN;
        let exponent1 = 24558;
        let coefficient2 = COEFFICIENT_MIN;
        let exponent2 = 24558;

        let big_number1 = create_big_number(coefficient1, exponent1);
        let big_number2 = create_big_number(coefficient2, exponent2);

        let result = mul_big_number(big_number1, big_number2).unwrap();
        assert_ne!(result, MAX_MASK_DEBT_FACTOR);
    }

    #[test]
    fn test_mul_big_number_multiplication_of_same_big_number() {
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16384);

        let result = mul_big_number(big_number1, big_number1).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, COEFFICIENT_MIN);
        assert_eq!(exponent, 16418);

        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result2 = mul_big_number(big_number2, big_number2).unwrap();
        let coefficient2 = extract_coefficient(result2);
        let exponent2 = extract_exponent(result2);

        // Allow for 1 unit precision loss
        assert!((coefficient2 as i64 - COEFFICIENT_MAX as i64).abs() <= 1);
        assert_eq!(exponent2, 16419);
    }

    // ===== div_big_number tests =====

    #[test]
    fn test_div_big_number_zero_value() {
        let big_number1 = 0;
        let big_number2 = create_big_number(COEFFICIENT_MIN, 1);

        let result = div_big_number(big_number1, big_number2).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_div_big_number_divide_by_zero() {
        let big_number1 = create_big_number(COEFFICIENT_MIN, 1);
        let big_number2 = 0;

        let result = div_big_number(big_number1, big_number2);
        assert!(result.is_err());
        match result {
            Err(_) => {} // Expected error
            Ok(_) => panic!("Expected division by zero error"),
        }
    }

    #[test]
    fn test_div_big_number_check_with_multiplication() {
        let big_number1 = create_big_number(COEFFICIENT_MAX, 8192);
        let big_number2 = create_big_number(COEFFICIENT_MIN, 8192);

        let mul_result = mul_big_number(big_number1, big_number2).unwrap();
        let div_result = div_big_number(mul_result, big_number2).unwrap();

        assert_eq!(div_result, big_number1);
    }

    #[test]
    fn test_div_big_number_division_of_same_big_number() {
        let big_number1 = create_big_number(COEFFICIENT_MIN, 8192);

        let result = div_big_number(big_number1, big_number1).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, COEFFICIENT_MIN);
        assert_eq!(exponent, 16350);

        let big_number2 = create_big_number(COEFFICIENT_MAX, 8192);

        let result2 = div_big_number(big_number2, big_number2).unwrap();
        let coefficient2 = extract_coefficient(result2);
        let exponent2 = extract_exponent(result2);

        assert_eq!(coefficient2, COEFFICIENT_MIN);
        assert_eq!(exponent2, 16350);
    }

    #[test]
    fn test_div_big_number_with_smaller_coefficient_of_divisor() {
        let big_number1 = create_big_number(COEFFICIENT_MAX, 8192);
        let big_number2 = create_big_number(COEFFICIENT_MIN, 8192);

        let result = div_big_number(big_number1, big_number2).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, COEFFICIENT_MAX);
        assert_eq!(exponent, 16350);
    }

    #[test]
    fn test_div_big_number_with_smaller_exponent_of_divisor() {
        let big_number1 = create_big_number(COEFFICIENT_MAX, 16384);
        let big_number2 = create_big_number(COEFFICIENT_MAX, 8192);

        let result = div_big_number(big_number1, big_number2).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, COEFFICIENT_MIN);
        assert_eq!(exponent, 24542);
    }

    #[test]
    fn test_div_big_number_with_smaller_coefficient_of_first_number() {
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16384);
        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result = div_big_number(big_number1, big_number2).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, COEFFICIENT_MIN);
        assert_eq!(exponent, 16349);
    }

    #[test]
    fn test_div_big_number_with_smaller_exponent_of_first_number() {
        let big_number1 = create_big_number(COEFFICIENT_MAX, 8192);
        let big_number2 = create_big_number(COEFFICIENT_MAX, 16384);

        let result = div_big_number(big_number1, big_number2).unwrap();
        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);

        assert_eq!(coefficient, COEFFICIENT_MIN);
        assert_eq!(exponent, 8158);
    }

    // ===== Integration tests =====

    #[test]
    fn test_roundtrip_mul_div_operations() {
        // Test that mul_big_number followed by div_big_number returns original value
        // Use valid big numbers with proper exponents
        let big_number1 = create_big_number(25769803776, 8192); // Use smaller exponent
        let big_number2 = create_big_number(COEFFICIENT_MIN, 8192);

        let mul_result = mul_big_number(big_number1, big_number2).unwrap();
        let div_result = div_big_number(mul_result, big_number2).unwrap();

        // Should be very close to original (allowing for precision loss)
        let orig_coeff = extract_coefficient(big_number1);
        let result_coeff = extract_coefficient(div_result);
        let orig_exp = extract_exponent(big_number1);
        let result_exp = extract_exponent(div_result);

        assert!((orig_coeff as i64 - result_coeff as i64).abs() <= 2);
        assert_eq!(orig_exp, result_exp);
    }

    #[test]
    fn test_edge_case_large_exponents() {
        // Test with large exponents that approach the limits
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16383); // Close to max for debt factor
        let big_number2 = create_big_number(COEFFICIENT_MIN, 16383);

        let result = mul_big_number(big_number1, big_number2).unwrap();
        assert_ne!(result, MAX_MASK_DEBT_FACTOR); // Should not overflow

        let coefficient = extract_coefficient(result);
        let exponent = extract_exponent(result);
        assert!(coefficient >= COEFFICIENT_MIN);
        assert!(exponent <= EXPONENT_MAX_DEBT_FACTOR);
    }

    #[test]
    fn test_precision_consistency() {
        // Test that operations maintain reasonable precision
        let big_number = create_big_number(COEFFICIENT_MAX, 16384);
        let normal = TWO_POWER_64;

        let result = mul_div_big_number(big_number, normal).unwrap();
        let result_coefficient = extract_coefficient(result);
        let result_exponent = extract_exponent(result);

        // The result should have maintained precision
        assert!(result_coefficient >= COEFFICIENT_MIN);
        assert!(result_coefficient <= COEFFICIENT_MAX);
        assert!(result_exponent <= EXPONENT_MAX_DEBT_FACTOR);
    }

    #[test]
    fn test_net_exponent_overflow_returns_zero() {
        // Test the edge case where net_exponent >= 129 returns 0
        let normal = 1000u64;
        let big_number1 = create_big_number(COEFFICIENT_MIN, 1); // Small exponent
        let big_number2 = create_big_number(COEFFICIENT_MIN, 130); // Large exponent difference

        let result = mul_div_normal(normal, big_number1, big_number2).unwrap();
        assert_eq!(result, 0);
    }

    #[test]
    fn test_coefficient_extraction_accuracy() {
        // Test that coefficient extraction is accurate for various values
        let test_coefficients = [
            COEFFICIENT_MIN,
            COEFFICIENT_MIN + 1,
            (COEFFICIENT_MIN + COEFFICIENT_MAX) / 2,
            COEFFICIENT_MAX - 1,
            COEFFICIENT_MAX,
        ];

        let test_exponent = 16384u64;

        for &coeff in &test_coefficients {
            let big_number = create_big_number(coeff, test_exponent);
            assert_eq!(extract_coefficient(big_number), coeff);
            assert_eq!(extract_exponent(big_number), test_exponent);
        }
    }

    #[test]
    fn test_boundary_values() {
        // Test with boundary coefficient values
        let min_big_number = create_big_number(COEFFICIENT_MIN, 16384);
        let max_big_number = create_big_number(COEFFICIENT_MAX, 16384);

        // Test division with boundary values
        let result1 = div_big_number(max_big_number, min_big_number).unwrap();
        let result2 = div_big_number(min_big_number, max_big_number).unwrap();

        // Max / Min should give a result close to 2
        let coeff1 = extract_coefficient(result1);
        let exp1 = extract_exponent(result1);
        assert_eq!(coeff1, COEFFICIENT_MAX);
        assert_eq!(exp1, 16350);

        // Min / Max should give a result close to 0.5
        let coeff2 = extract_coefficient(result2);
        let exp2 = extract_exponent(result2);
        assert_eq!(coeff2, COEFFICIENT_MIN);
        assert_eq!(exp2, 16349);
    }

    #[test]
    fn test_mul_div_normal_consistency() {
        // Test that mul_div_normal produces consistent results
        let normal = 50000u64;
        let big_number1 = create_big_number(20000000000, 16384);
        let big_number2 = create_big_number(30000000000, 16384);

        let result = mul_div_normal(normal, big_number1, big_number2).unwrap();

        // Manual calculation for verification
        // (50000 * 20000000000) / 30000000000 = 33333
        let expected = (normal as u128 * 20000000000u128) / 30000000000u128;
        assert!((result as i64 - expected as i64).abs() <= 1);
    }

    #[test]
    fn test_error_conditions() {
        // Test division by zero
        let big_number1 = create_big_number(COEFFICIENT_MIN, 16384);
        let big_number_zero = 0;

        let result = div_big_number(big_number1, big_number_zero);
        assert!(result.is_err());

        // Test with valid large exponent values
        let big_number_large_exp = create_big_number(COEFFICIENT_MAX, 16384); // Use valid range
        let large_number = TWO_POWER_64 / 2; // Use smaller number to avoid overflow

        let result2 = mul_div_big_number(big_number_large_exp, large_number);
        // This should succeed with valid inputs
        assert!(result2.is_ok());
    }

    #[test]
    fn test_symmetric_operations() {
        // Test that mul and div are symmetric operations
        // Use valid big numbers with proper exponents in the allowed range
        let big_number1 = create_big_number(25000000000, 8192); // Use smaller exponent
        let big_number2 = create_big_number(20000000000, 8192);

        // Test: (a * b) / b = a (approximately)
        let mul_result = mul_big_number(big_number1, big_number2).unwrap();
        let div_result = div_big_number(mul_result, big_number2).unwrap();

        let orig_coeff = extract_coefficient(big_number1);
        let result_coeff = extract_coefficient(div_result);
        let orig_exp = extract_exponent(big_number1);
        let result_exp = extract_exponent(div_result);

        // Allow for small precision differences
        assert!((orig_coeff as i64 - result_coeff as i64).abs() <= 2);
        assert_eq!(orig_exp, result_exp);
    }

    #[test]
    fn test_special_decimal_factor_cases() {
        // Test cases around the DECIMALS_DEBT_FACTOR (16384)
        let big_number1 = create_big_number(COEFFICIENT_MIN, DECIMALS_DEBT_FACTOR);
        let big_number2 = create_big_number(COEFFICIENT_MIN, DECIMALS_DEBT_FACTOR);

        let mul_result = mul_big_number(big_number1, big_number2).unwrap();
        let coeff = extract_coefficient(mul_result);
        let exp = extract_exponent(mul_result);

        // When both exponents equal DECIMALS_DEBT_FACTOR, the result should have specific properties
        assert!(coeff >= COEFFICIENT_MIN);
        assert!(exp >= 0); // Should not underflow
    }
}
