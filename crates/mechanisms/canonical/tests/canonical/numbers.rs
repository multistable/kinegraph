// SPDX-License-Identifier: Apache-2.0
//! A number is written as ECMAScript writes the double nearest to it, however it was written.

use kinegraph_canonical::canonical;
use serde_json::Value;

use crate::written::written;

/// Each finite double of RFC 8785's appendix B is written as the appendix writes it.
///
/// Scenario: each of the appendix's 24 finite doubles, given by its bits, is written alone: the zeros, the least and greatest of each sign, the greatest whole numbers, the neighbours of `1e+23`, of `1e+21` and of `0.000001`, and a value exactly halfway between two of the fewest digits.
///
/// Expected behavior:
/// - each is written as the appendix's row says, minus zero as `0` and the halfway value with its last digit even.
#[test]
fn each_double_of_appendix_b_is_written_as_its_row_says() {
    let rows: [(u64, &str); 24] = [
        (0x0000_0000_0000_0000, "0"),
        (0x8000_0000_0000_0000, "0"),
        (0x0000_0000_0000_0001, "5e-324"),
        (0x8000_0000_0000_0001, "-5e-324"),
        (0x7fef_ffff_ffff_ffff, "1.7976931348623157e+308"),
        (0xffef_ffff_ffff_ffff, "-1.7976931348623157e+308"),
        (0x4340_0000_0000_0000, "9007199254740992"),
        (0xc340_0000_0000_0000, "-9007199254740992"),
        (0x4430_0000_0000_0000, "295147905179352830000"),
        (0x44b5_2d02_c7e1_4af5, "9.999999999999997e+22"),
        (0x44b5_2d02_c7e1_4af6, "1e+23"),
        (0x44b5_2d02_c7e1_4af7, "1.0000000000000001e+23"),
        (0x444b_1ae4_d6e2_ef4e, "999999999999999700000"),
        (0x444b_1ae4_d6e2_ef4f, "999999999999999900000"),
        (0x444b_1ae4_d6e2_ef50, "1e+21"),
        (0x3eb0_c6f7_a0b5_ed8c, "9.999999999999997e-7"),
        (0x3eb0_c6f7_a0b5_ed8d, "0.000001"),
        (0x41b3_de43_5555_5553, "333333333.3333332"),
        (0x41b3_de43_5555_5554, "333333333.33333325"),
        (0x41b3_de43_5555_5555, "333333333.3333333"),
        (0x41b3_de43_5555_5556, "333333333.3333334"),
        (0x41b3_de43_5555_5557, "333333333.33333343"),
        (0xbecb_f647_612f_3696, "-0.0000033333333333333333"),
        (0x4314_3ff3_c1cb_0959, "1424953923781206.2"),
    ];
    for (bits, row) in rows {
        let value = Value::from(f64::from_bits(bits));
        let got = String::from_utf8(canonical(&value).unwrap()).unwrap();
        assert_eq!(got, row, "the double {bits:016x}");
    }
}

/// A whole number is written alike as an integer and as a fraction, and minus zero as zero.
///
/// Scenario: `1` and `1.0` are written, then `-0` and `-0.0`.
///
/// Expected behavior:
/// - `1` and `1.0` are both written `1`;
/// - `-0` and `-0.0` are both written `0`.
#[test]
fn a_whole_number_is_written_alike_however_it_was_written() {
    assert_eq!(written("1"), "1");
    assert_eq!(written("1.0"), "1");
    assert_eq!(written("-0"), "0");
    assert_eq!(written("-0.0"), "0");
}

/// A number is written with an exponent where ECMAScript writes one, in lower case and with its sign.
///
/// Scenario: `1e21` and `1E-7` are written: `1e21` is the least number of 1 or more that ECMAScript writes with an exponent, and `1E-7` the greatest power of ten below 1 that it writes with one.
///
/// Expected behavior:
/// - `1e21` is written `1e+21`;
/// - `1E-7` is written `1e-7`.
#[test]
fn an_exponent_is_written_where_ecmascript_writes_one() {
    assert_eq!(written("1e21"), "1e+21");
    assert_eq!(written("1E-7"), "1e-7");
}

/// A whole number is written exactly up to 2^53, and past it as the double nearest to it.
///
/// Scenario: 2^53, 2^53 + 1 and its negative, 2^53 + 2, 2^60, the greatest signed and unsigned 64-bit integers (the first as RFC 8785's appendix D writes it) are written.
///
/// Expected behavior:
/// - 2^53 and 2^53 + 2 are written as they are, since a double holds each;
/// - 2^53 + 1 is written as 2^53, and its negative as -2^53;
/// - 2^60 is written `1152921504606847000`, as ECMAScript writes that double;
/// - the greatest signed 64-bit integer is written `9223372036854776000`, and the greatest unsigned one `18446744073709552000`.
#[test]
fn a_whole_number_past_2_53_is_written_as_the_nearest_double() {
    assert_eq!(written("9007199254740992"), "9007199254740992");
    assert_eq!(written("9007199254740993"), "9007199254740992");
    assert_eq!(written("-9007199254740993"), "-9007199254740992");
    assert_eq!(written("9007199254740994"), "9007199254740994");
    assert_eq!(written("1152921504606846976"), "1152921504606847000");
    assert_eq!(written("9223372036854775807"), "9223372036854776000");
    assert_eq!(written("18446744073709551615"), "18446744073709552000");
}
