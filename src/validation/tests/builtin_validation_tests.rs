use crate::test_utils::tests::parse_and_validate_buffered;
use insta::assert_snapshot;

#[test]
fn arithmetic_builtins_allow_mixing_of_fp_and_int_params() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : LINT
        VAR
            i1, i2 : DINT;
            f1, f2 : LREAL;
            res_i : DINT;
            res_fp: LREAL;
        END_VAR
            res_i := ADD(i1, i2, f1, f2);
            res_fp := MUL(i1, i2, f1, f2);
            res_i := SUB(i1, f2);
            res_fp := DIV(i1, f2);
        END_FUNCTION
       ",
    );
    assert_snapshot!(diagnostics);
}

#[test]
fn arithmetic_builtins_accept_bit_strings_but_not_bool() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            b : BYTE;
            dw : DWORD;
            flag : BOOL;
        END_VAR
            b := ADD(b, 1);
            dw := SUB(dw, dw);
            dw := MUL(dw, 2);
            dw := DIV(IN1 := dw, IN2 := 2);
            flag := ADD(flag, TRUE);
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @"
    error[E156]: Operator `+` is not defined for `BOOL` and `BOOL`
       ┌─ <internal>:12:25
       │
    12 │             flag := ADD(flag, TRUE);
       │                         ^^^^^^^^^^ Operator `+` is not defined for `BOOL` and `BOOL`
    ");
}

#[test]
fn add_and_mul_reject_a_named_argument() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            a, b : DINT;
        END_VAR
            main := ADD(IN1 := a, b);
            main := MUL(IN1 := a, b);
        END_FUNCTION
       ",
    );
    assert_snapshot!(diagnostics, @r"
    error[E089]: Invalid call parameters
      ┌─ <internal>:6:25
      │
    6 │             main := ADD(IN1 := a, b);
      │                         ^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to IN1
      ┌─ <internal>:6:25
      │
    6 │             main := ADD(IN1 := a, b);
      │                         ^^^ Could not resolve reference to IN1

    error[E089]: Invalid call parameters
      ┌─ <internal>:7:25
      │
    7 │             main := MUL(IN1 := a, b);
      │                         ^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to IN1
      ┌─ <internal>:7:25
      │
    7 │             main := MUL(IN1 := a, b);
      │                         ^^^ Could not resolve reference to IN1
    ");
}

#[test]
#[ignore = "FIXME: no validation for incompatible types for arithmetic operations"]
fn arithmetic_builtins_called_with_incompatible_types() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            x1 : ARRAY[0..2] OF TOD;
            x2 : STRING;
        END_VAR
            x1 + x2; // will currently also validate without errors
            ADD(x1, x1);
            DIV(x1, x2);
            SUB(x2, x2);
        END_FUNCTION
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn arithmetic_builtins_called_with_invalid_param_count() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            x1 : DINT;
            x2 : REAL;
        END_VAR
            ADD();
            MUL(x1);
            DIV(x2, x2, x1, x2); // DIV and SUB are not extensible
            SUB(x2, x2, x1, x2);
        END_FUNCTION
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
#[ignore = "FIXME: no validation for incompatible type comparisons"]
fn comparison_builtins_called_with_incompatible_types() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            x1 : ARRAY[0..2] OF TOD;
            x2 : STRING;
        END_VAR
            x1 > x2;
            EQ(x1, x1);
            GT(x1, x2);
            NE(x2, x2);
        END_FUNCTION
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn comparison_builtins_called_with_invalid_param_count() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            x1 : DINT;
            x2 : REAL;
        END_VAR
            EQ();
            GT(x1);
            LE(x2, x2, x1, x2); // OK
            NE(x2, x2, x1, x2); // NE is not extensible
        END_FUNCTION
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn shl_must_validate_types() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
        VAR
        END_VAR
            SHL('foo',2);
        END_FUNCTION
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn shr_must_validate_types() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
        VAR
        END_VAR
            SHR('foo',2);
        END_FUNCTION
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn abs_on_unsigned_arguments_reports_a_warning() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            a : USINT;
            b : UINT;
            c : UDINT;
            d : ULINT;
        END_VAR
            ABS(a);
            ABS(b);
            ABS(c);
            ABS(d);
            ABS(b - UINT#10);
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E150]: ABS on a value of unsigned type 'USINT' has no effect
      ┌─ <internal>:9:13
      │
    9 │             ABS(a);
      │             ^^^ ABS on a value of unsigned type 'USINT' has no effect

    warning[E150]: ABS on a value of unsigned type 'UINT' has no effect
       ┌─ <internal>:10:13
       │
    10 │             ABS(b);
       │             ^^^ ABS on a value of unsigned type 'UINT' has no effect

    warning[E150]: ABS on a value of unsigned type 'UDINT' has no effect
       ┌─ <internal>:11:13
       │
    11 │             ABS(c);
       │             ^^^ ABS on a value of unsigned type 'UDINT' has no effect

    warning[E150]: ABS on a value of unsigned type 'ULINT' has no effect
       ┌─ <internal>:12:13
       │
    12 │             ABS(d);
       │             ^^^ ABS on a value of unsigned type 'ULINT' has no effect

    warning[E150]: ABS on a value of unsigned type 'UDINT' has no effect
       ┌─ <internal>:13:13
       │
    13 │             ABS(b - UINT#10);
       │             ^^^ ABS on a value of unsigned type 'UDINT' has no effect
    ");
}

#[test]
fn abs_on_signed_or_float_arguments_reports_nothing() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            a : SINT;
            b : INT;
            c : DINT;
            d : LINT;
            e : REAL;
            f : LREAL;
            u : UINT;
        END_VAR
            ABS(a);
            ABS(b);
            ABS(c);
            ABS(d);
            ABS(e);
            ABS(f);
            // mixing an unsigned with a signed argument derives a signed type
            ABS(u + b);
        END_FUNCTION
       ",
    );

    assert!(diagnostics.is_empty(), "expected no diagnostics but got:\n{diagnostics}");
}

#[test]
fn abs_on_a_bit_type_reports_no_unsigned_warning() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            a : BYTE;
        END_VAR
            ABS(a);
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @"
    error[E062]: Invalid type nature for generic argument. BYTE is no ANY_NUMBER
      ┌─ <internal>:6:17
      │
    6 │             ABS(a);
      │                 ^ Invalid type nature for generic argument. BYTE is no ANY_NUMBER
    ");
}

#[test]
fn abs_with_invalid_argument_count() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            a : DINT;
        END_VAR
            ABS();
            ABS(a, a);
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @"
    error[E032]: this POU takes 1 argument but 0 arguments were supplied
      ┌─ <internal>:6:13
      │
    6 │             ABS();
      │             ^^^ this POU takes 1 argument but 0 arguments were supplied

    error[E064]: Could not resolve generic type T with ANY_NUMBER
      ┌─ <internal>:6:13
      │
    6 │             ABS();
      │             ^^^^^^ Could not resolve generic type T with ANY_NUMBER

    error[E032]: this POU takes 1 argument but 2 arguments were supplied
      ┌─ <internal>:7:13
      │
    7 │             ABS(a, a);
      │             ^^^ this POU takes 1 argument but 2 arguments were supplied
    ");
}

#[test]
fn mod_with_a_zero_divisor_reports_an_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            x : DINT;
            t : TIME;
            lt : LTIME;
        END_VAR
        VAR CONSTANT
            zero : DINT := 0;
        END_VAR
            x := MOD(x, 0);
            x := MOD(IN1 := x, IN2 := 0);
            x := MOD(IN2 := 0, IN1 := x);
            x := MOD(x, zero);
            x := MOD(0, x); // a zero dividend is valid
            t := MOD(t, T#0s);
            lt := MOD(IN2 := LTIME#0s, IN1 := lt);
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E123]: Division by Zero
       ┌─ <internal>:11:22
       │
    11 │             x := MOD(x, 0);
       │                      ^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:12:22
       │
    12 │             x := MOD(IN1 := x, IN2 := 0);
       │                      ^^^^^^^^^^^^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:13:22
       │
    13 │             x := MOD(IN2 := 0, IN1 := x);
       │                      ^^^^^^^^^^^^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:14:22
       │
    14 │             x := MOD(x, zero);
       │                      ^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:16:22
       │
    16 │             t := MOD(t, T#0s);
       │                      ^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:17:23
       │
    17 │             lt := MOD(IN2 := LTIME#0s, IN1 := lt);
       │                       ^^^^^^^^^^^^^^^^^^^^^^^^^^ Division by Zero
    ");
}

#[test]
fn operator_builtins_called_with_invalid_argument_count() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            a : BOOL;
            x : DINT;
        END_VAR
            a := AND(a);
            a := OR(a);
            a := XOR(a);
            x := MOD(x, x, x); // MOD is not extensible
            a := NOT(a, a);
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E032]: this POU takes 2 arguments but 1 argument was supplied
      ┌─ <internal>:7:18
      │
    7 │             a := AND(a);
      │                  ^^^ this POU takes 2 arguments but 1 argument was supplied

    error[E032]: this POU takes 2 arguments but 1 argument was supplied
      ┌─ <internal>:8:18
      │
    8 │             a := OR(a);
      │                  ^^ this POU takes 2 arguments but 1 argument was supplied

    error[E032]: this POU takes 2 arguments but 1 argument was supplied
      ┌─ <internal>:9:18
      │
    9 │             a := XOR(a);
      │                  ^^^ this POU takes 2 arguments but 1 argument was supplied

    error[E032]: this POU takes 2 arguments but 3 arguments were supplied
       ┌─ <internal>:10:18
       │
    10 │             x := MOD(x, x, x); // MOD is not extensible
       │                  ^^^ this POU takes 2 arguments but 3 arguments were supplied

    error[E032]: this POU takes 1 argument but 2 arguments were supplied
       ┌─ <internal>:11:18
       │
    11 │             a := NOT(a, a);
       │                  ^^^ this POU takes 1 argument but 2 arguments were supplied
    ");
}

#[test]
fn mod_rejects_arguments_other_than_numbers_and_equal_durations() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            i : DINT;
            s : STRING;
            t : TIME;
            lt : LTIME;
            d : DATE;
        END_VAR
            s := MOD(s, s);
            d := MOD(IN1 := d, IN2 := d);
            t := MOD(t, lt);
            i := MOD(IN2 := t, IN1 := i);
            t := MOD(t, t); // OK
            lt := MOD(IN2 := lt, IN1 := lt); // OK
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @"
    error[E062]: Invalid type nature for generic argument. STRING is no ANY_NUMBER or ANY_DURATION
       ┌─ <internal>:10:22
       │
    10 │             s := MOD(s, s);
       │                      ^ Invalid type nature for generic argument. STRING is no ANY_NUMBER or ANY_DURATION

    error[E062]: Invalid type nature for generic argument. STRING is no ANY_NUMBER or ANY_DURATION
       ┌─ <internal>:10:25
       │
    10 │             s := MOD(s, s);
       │                         ^ Invalid type nature for generic argument. STRING is no ANY_NUMBER or ANY_DURATION

    error[E062]: Invalid type nature for generic argument. DATE is no ANY_NUMBER or ANY_DURATION
       ┌─ <internal>:11:29
       │
    11 │             d := MOD(IN1 := d, IN2 := d);
       │                             ^ Invalid type nature for generic argument. DATE is no ANY_NUMBER or ANY_DURATION

    error[E062]: Invalid type nature for generic argument. DATE is no ANY_NUMBER or ANY_DURATION
       ┌─ <internal>:11:39
       │
    11 │             d := MOD(IN1 := d, IN2 := d);
       │                                       ^ Invalid type nature for generic argument. DATE is no ANY_NUMBER or ANY_DURATION

    error[E156]: Operator `MOD` is not defined for `TIME` and `LTIME`
       ┌─ <internal>:12:22
       │
    12 │             t := MOD(t, lt);
       │                      ^^^^^ Operator `MOD` is not defined for `TIME` and `LTIME`

    warning[E164]: Operand of type 'LTIME' is used with 'TIME', which mixes time or date types with other types.
       ┌─ <internal>:12:25
       │
    12 │             t := MOD(t, lt);
       │                         ^^ Operand of type 'LTIME' is used with 'TIME', which mixes time or date types with other types.

    error[E156]: Operator `MOD` is not defined for `DINT` and `TIME`
       ┌─ <internal>:13:29
       │
    13 │             i := MOD(IN2 := t, IN1 := i);
       │                             ^^^^^^^^^^^ Operator `MOD` is not defined for `DINT` and `TIME`

    warning[E164]: Operand of type 'DINT' is used with 'TIME', which mixes time or date types with other types.
       ┌─ <internal>:13:39
       │
    13 │             i := MOD(IN2 := t, IN1 := i);
       │                                       ^ Operand of type 'DINT' is used with 'TIME', which mixes time or date types with other types.
    ");
}

#[test]
fn bitwise_builtins_reject_arguments_other_than_bits_and_integers() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            b : BOOL;
            i : DINT;
            r : REAL;
            s : STRING;
            t : TIME;
        END_VAR
            r := AND(r, r);
            s := OR(s, s);
            t := XOR(t, t);
            r := NOT(IN := r);
            s := NOT(s, s);
            b := AND(b, r); // only the REAL is reported
            i := XOR(i, i, r); // only the REAL is reported
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E062]: Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT
       ┌─ <internal>:10:22
       │
    10 │             r := AND(r, r);
       │                      ^ Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT
       ┌─ <internal>:10:25
       │
    10 │             r := AND(r, r);
       │                         ^ Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT
       ┌─ <internal>:11:21
       │
    11 │             s := OR(s, s);
       │                     ^ Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT
       ┌─ <internal>:11:24
       │
    11 │             s := OR(s, s);
       │                        ^ Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. TIME is no ANY_BIT or ANY_INT
       ┌─ <internal>:12:22
       │
    12 │             t := XOR(t, t);
       │                      ^ Invalid type nature for generic argument. TIME is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. TIME is no ANY_BIT or ANY_INT
       ┌─ <internal>:12:25
       │
    12 │             t := XOR(t, t);
       │                         ^ Invalid type nature for generic argument. TIME is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT
       ┌─ <internal>:13:28
       │
    13 │             r := NOT(IN := r);
       │                            ^ Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT

    error[E032]: this POU takes 1 argument but 2 arguments were supplied
       ┌─ <internal>:14:18
       │
    14 │             s := NOT(s, s);
       │                  ^^^ this POU takes 1 argument but 2 arguments were supplied

    error[E062]: Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT
       ┌─ <internal>:14:22
       │
    14 │             s := NOT(s, s);
       │                      ^ Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT
       ┌─ <internal>:14:25
       │
    14 │             s := NOT(s, s);
       │                         ^ Invalid type nature for generic argument. STRING is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT
       ┌─ <internal>:15:25
       │
    15 │             b := AND(b, r); // only the REAL is reported
       │                         ^ Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT
       ┌─ <internal>:16:28
       │
    16 │             i := XOR(i, i, r); // only the REAL is reported
       │                            ^ Invalid type nature for generic argument. REAL is no ANY_BIT or ANY_INT
    ");
}

#[test]
fn operator_builtins_report_missing_and_unresolved_arguments() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            a : BOOL;
            x : DINT;
        END_VAR
            AND(0(TRUE));
            MOD(0(1));
            NOT(IN := );
            MOD(IN1 := x, IN2 := );
            NOT(IN => a);
            NOT(IN := missing);
            MOD(missing, x);
            MOD(IN1 := x, IN2 := missing);
            XOR(missing, a);
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E032]: this POU takes 2 arguments but 0 arguments were supplied
      ┌─ <internal>:7:13
      │
    7 │             AND(0(TRUE));
      │             ^^^ this POU takes 2 arguments but 0 arguments were supplied

    error[E064]: Could not resolve generic type T with ANY
      ┌─ <internal>:7:13
      │
    7 │             AND(0(TRUE));
      │             ^^^^^^^^^^^^ Could not resolve generic type T with ANY

    error[E032]: this POU takes 2 arguments but 0 arguments were supplied
      ┌─ <internal>:8:13
      │
    8 │             MOD(0(1));
      │             ^^^ this POU takes 2 arguments but 0 arguments were supplied

    error[E064]: Could not resolve generic type T1 with ANY
      ┌─ <internal>:8:13
      │
    8 │             MOD(0(1));
      │             ^^^^^^^^^ Could not resolve generic type T1 with ANY

    error[E062]: Invalid type nature for generic argument. VOID is no ANY_BIT or ANY_INT
      ┌─ <internal>:9:23
      │
    9 │             NOT(IN := );
      │                       ^ Invalid type nature for generic argument. VOID is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. VOID is no ANY_NUMBER or ANY_DURATION
       ┌─ <internal>:10:34
       │
    10 │             MOD(IN1 := x, IN2 := );
       │                                  ^ Invalid type nature for generic argument. VOID is no ANY_NUMBER or ANY_DURATION

    error[E062]: Invalid type nature for generic argument. VOID is no ANY_BIT or ANY_INT
       ┌─ <internal>:11:17
       │
    11 │             NOT(IN => a);
       │                 ^^^^^^^ Invalid type nature for generic argument. VOID is no ANY_BIT or ANY_INT

    warning[E135]: 'IN' is an input parameter; use ':=' instead of '=>'
       ┌─ <internal>:11:17
       │
    11 │             NOT(IN => a);
       │                 ^^^^^^^ 'IN' is an input parameter; use ':=' instead of '=>'

    warning[E067]: Implicit downcast from 'BOOL' to 'T'.
       ┌─ <internal>:11:23
       │
    11 │             NOT(IN => a);
       │                       ^ Implicit downcast from 'BOOL' to 'T'.

    error[E048]: Could not resolve reference to missing
       ┌─ <internal>:12:23
       │
    12 │             NOT(IN := missing);
       │                       ^^^^^^^ Could not resolve reference to missing

    error[E048]: Could not resolve reference to missing
       ┌─ <internal>:13:17
       │
    13 │             MOD(missing, x);
       │                 ^^^^^^^ Could not resolve reference to missing

    error[E048]: Could not resolve reference to missing
       ┌─ <internal>:14:34
       │
    14 │             MOD(IN1 := x, IN2 := missing);
       │                                  ^^^^^^^ Could not resolve reference to missing

    error[E048]: Could not resolve reference to missing
       ┌─ <internal>:15:17
       │
    15 │             XOR(missing, a);
       │                 ^^^^^^^ Could not resolve reference to missing
    ");
}

#[test]
fn arithmetic_builtins_reject_string_literals() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            s : STRING;
            ws : WSTRING;
            i : DINT;
            c : CHAR;
            t : TIME;
        END_VAR
            s := ADD('foo', 'baz');
            s := ADD('a', 'b', 'c');
            ws := ADD("foo", "baz");
            s := SUB('foo', 'baz');
            s := SUB(IN1 := 'a', IN2 := 'b');
            s := MUL('foo', 2);
            s := DIV('foo', 2);
            s := ADD(s, 'baz');
            s := ADD('baz', s);
            i := ADD(1, 'baz');
            i := ADD('baz', i);
            c := ADD(c, 'a');
            t := ADD(t, 'foo');
        END_FUNCTION
       "#,
    );

    assert_snapshot!(diagnostics, @r#"
    error[E156]: Operator `+` is not defined for `STRING` and `STRING`
       ┌─ <internal>:10:22
       │
    10 │             s := ADD('foo', 'baz');
       │                      ^^^^^^^^^^^^ Operator `+` is not defined for `STRING` and `STRING`

    error[E156]: Operator `+` is not defined for `STRING` and `STRING`
       ┌─ <internal>:11:22
       │
    11 │             s := ADD('a', 'b', 'c');
       │                      ^^^^^^^^ Operator `+` is not defined for `STRING` and `STRING`

    error[E156]: Operator `+` is not defined for `WSTRING` and `WSTRING`
       ┌─ <internal>:12:23
       │
    12 │             ws := ADD("foo", "baz");
       │                       ^^^^^^^^^^^^ Operator `+` is not defined for `WSTRING` and `WSTRING`

    error[E156]: Operator `-` is not defined for `STRING` and `STRING`
       ┌─ <internal>:13:22
       │
    13 │             s := SUB('foo', 'baz');
       │                      ^^^^^^^^^^^^ Operator `-` is not defined for `STRING` and `STRING`

    error[E156]: Operator `-` is not defined for `STRING` and `STRING`
       ┌─ <internal>:14:29
       │
    14 │             s := SUB(IN1 := 'a', IN2 := 'b');
       │                             ^^^^^^^^^^^^^^^ Operator `-` is not defined for `STRING` and `STRING`

    error[E156]: Operator `*` is not defined for `STRING` and `DINT`
       ┌─ <internal>:15:22
       │
    15 │             s := MUL('foo', 2);
       │                      ^^^^^^^^ Operator `*` is not defined for `STRING` and `DINT`

    error[E156]: Operator `/` is not defined for `STRING` and `DINT`
       ┌─ <internal>:16:22
       │
    16 │             s := DIV('foo', 2);
       │                      ^^^^^^^^ Operator `/` is not defined for `STRING` and `DINT`

    error[E156]: Operator `+` is not defined for `STRING` and `STRING`
       ┌─ <internal>:17:22
       │
    17 │             s := ADD(s, 'baz');
       │                      ^^^^^^^^ Operator `+` is not defined for `STRING` and `STRING`

    error[E156]: Operator `+` is not defined for `STRING` and `STRING`
       ┌─ <internal>:18:22
       │
    18 │             s := ADD('baz', s);
       │                      ^^^^^^^^ Operator `+` is not defined for `STRING` and `STRING`

    error[E156]: Operator `+` is not defined for `DINT` and `STRING`
       ┌─ <internal>:19:22
       │
    19 │             i := ADD(1, 'baz');
       │                      ^^^^^^^^ Operator `+` is not defined for `DINT` and `STRING`

    error[E156]: Operator `+` is not defined for `STRING` and `DINT`
       ┌─ <internal>:20:22
       │
    20 │             i := ADD('baz', i);
       │                      ^^^^^^^^ Operator `+` is not defined for `STRING` and `DINT`

    error[E037]: Invalid assignment: cannot assign 'STRING' to 'DINT'
       ┌─ <internal>:20:13
       │
    20 │             i := ADD('baz', i);
       │             ^^^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'STRING' to 'DINT'

    error[E156]: Operator `+` is not defined for `CHAR` and `STRING`
       ┌─ <internal>:21:22
       │
    21 │             c := ADD(c, 'a');
       │                      ^^^^^^ Operator `+` is not defined for `CHAR` and `STRING`

    error[E156]: Operator `+` is not defined for `TIME` and `STRING`
       ┌─ <internal>:22:22
       │
    22 │             t := ADD(t, 'foo');
       │                      ^^^^^^^^ Operator `+` is not defined for `TIME` and `STRING`
    "#);
}

#[test]
fn modulo_and_bitwise_builtins_reject_string_literals() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            s : STRING;
            ws : WSTRING;
            i : DINT;
        END_VAR
            s := MOD('foo', 'baz');
            s := MOD(IN1 := 'foo', IN2 := 2);
            s := AND('foo', 'baz');
            ws := OR("foo", "baz");
            s := XOR('foo', 1);
            i := AND(i, 'foo');
            i := NOT(IN := 'foo');
        END_FUNCTION
       "#,
    );

    assert_snapshot!(diagnostics, @r#"
    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_NUMBER or ANY_DURATION
      ┌─ <internal>:8:22
      │
    8 │             s := MOD('foo', 'baz');
      │                      ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_NUMBER or ANY_DURATION

    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_NUMBER or ANY_DURATION
      ┌─ <internal>:8:29
      │
    8 │             s := MOD('foo', 'baz');
      │                             ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_NUMBER or ANY_DURATION

    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_NUMBER or ANY_DURATION
      ┌─ <internal>:9:29
      │
    9 │             s := MOD(IN1 := 'foo', IN2 := 2);
      │                             ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_NUMBER or ANY_DURATION

    error[E031]: Invalid expression, types STRING and DINT are incompatible in the given context
      ┌─ <internal>:9:29
      │
    9 │             s := MOD(IN1 := 'foo', IN2 := 2);
      │                             ^^^^^^^^^^^^^^^ Invalid expression, types STRING and DINT are incompatible in the given context

    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT
       ┌─ <internal>:10:22
       │
    10 │             s := AND('foo', 'baz');
       │                      ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT
       ┌─ <internal>:10:29
       │
    10 │             s := AND('foo', 'baz');
       │                             ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. __WSTRING_3 is no ANY_BIT or ANY_INT
       ┌─ <internal>:11:22
       │
    11 │             ws := OR("foo", "baz");
       │                      ^^^^^ Invalid type nature for generic argument. __WSTRING_3 is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. __WSTRING_3 is no ANY_BIT or ANY_INT
       ┌─ <internal>:11:29
       │
    11 │             ws := OR("foo", "baz");
       │                             ^^^^^ Invalid type nature for generic argument. __WSTRING_3 is no ANY_BIT or ANY_INT

    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT
       ┌─ <internal>:12:22
       │
    12 │             s := XOR('foo', 1);
       │                      ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT

    error[E031]: Invalid expression, types STRING and DINT are incompatible in the given context
       ┌─ <internal>:12:22
       │
    12 │             s := XOR('foo', 1);
       │                      ^^^^^^^^ Invalid expression, types STRING and DINT are incompatible in the given context

    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT
       ┌─ <internal>:13:25
       │
    13 │             i := AND(i, 'foo');
       │                         ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT

    error[E031]: Invalid expression, types DINT and STRING are incompatible in the given context
       ┌─ <internal>:13:22
       │
    13 │             i := AND(i, 'foo');
       │                      ^^^^^^^^ Invalid expression, types DINT and STRING are incompatible in the given context

    error[E062]: Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT
       ┌─ <internal>:14:28
       │
    14 │             i := NOT(IN := 'foo');
       │                            ^^^^^ Invalid type nature for generic argument. __STRING_3 is no ANY_BIT or ANY_INT

    error[E037]: Invalid assignment: cannot assign 'STRING' to 'DINT'
       ┌─ <internal>:14:13
       │
    14 │             i := NOT(IN := 'foo');
       │             ^^^^^^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'STRING' to 'DINT'
    "#);
}

#[test]
fn operator_builtins_called_with_a_reference() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            i : DINT;
            p : REF_TO DINT;
        END_VAR
            p := ADD(REF(i), 1);
            p := SUB(REF(i), 1);
            i := MUL(REF(i), REF(i));
            i := MOD(REF(i), 2);
            i := AND(REF(i), 1);
            i := NOT(IN := REF(i));
            i := ADD(REF(i), 'foo');
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @"
    error[E065]: The type DINT 32 is too small to hold a Pointer
      ┌─ <internal>:9:13
      │
    9 │             i := MUL(REF(i), REF(i));
      │             ^^^^^^^^^^^^^^^^^^^^^^^^ The type DINT 32 is too small to hold a Pointer

    error[E156]: Operator `MOD` is not defined for `__POINTER_TO_DINT` and `DINT`
       ┌─ <internal>:10:22
       │
    10 │             i := MOD(REF(i), 2);
       │                      ^^^^^^^^^ Operator `MOD` is not defined for `__POINTER_TO_DINT` and `DINT`

    error[E065]: The type DINT 32 is too small to hold a Pointer
       ┌─ <internal>:10:13
       │
    10 │             i := MOD(REF(i), 2);
       │             ^^^^^^^^^^^^^^^^^^^ The type DINT 32 is too small to hold a Pointer

    error[E065]: The type DINT 32 is too small to hold a Pointer
       ┌─ <internal>:11:13
       │
    11 │             i := AND(REF(i), 1);
       │             ^^^^^^^^^^^^^^^^^^^ The type DINT 32 is too small to hold a Pointer

    error[E065]: The type DINT 32 is too small to hold a Pointer
       ┌─ <internal>:12:13
       │
    12 │             i := NOT(IN := REF(i));
       │             ^^^^^^^^^^^^^^^^^^^^^^ The type DINT 32 is too small to hold a Pointer

    error[E156]: Operator `+` is not defined for `DINT` and `STRING`
       ┌─ <internal>:13:22
       │
    13 │             i := ADD(REF(i), 'foo');
       │                      ^^^^^^^^^^^^^ Operator `+` is not defined for `DINT` and `STRING`

    error[E065]: The type DINT 32 is too small to hold a Pointer
       ┌─ <internal>:13:13
       │
    13 │             i := ADD(REF(i), 'foo');
       │             ^^^^^^^^^^^^^^^^^^^^^^^ The type DINT 32 is too small to hold a Pointer
    ");
}

#[test]
fn operator_builtins_called_with_an_instance_or_a_date_and_a_string_literal() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK fb
        VAR
            i : DINT;
        END_VAR
            i := ADD(THIS, 1);
        END_FUNCTION_BLOCK

        FUNCTION main : DINT
        VAR
            left, right : fb;
            d : DATE;
            i : DINT;
        END_VAR
            i := ADD(left, right);
            i := MUL(left, 2);
            i := AND(left, right);
            i := MOD(left, 2);
            d := ADD(d, 'a');
            d := SUB(d, 'a');
        END_FUNCTION
       ",
    );

    assert_snapshot!(diagnostics, @"
    error[E065]: The type DINT 32 is too small to hold a Pointer
      ┌─ <internal>:6:13
      │
    6 │             i := ADD(THIS, 1);
      │             ^^^^^^^^^^^^^^^^^ The type DINT 32 is too small to hold a Pointer

    error[E037]: Invalid assignment: cannot assign 'fb' to 'DINT'
      ┌─ <internal>:6:13
      │
    6 │             i := ADD(THIS, 1);
      │             ^^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'fb' to 'DINT'

    error[E037]: Invalid assignment: cannot assign 'fb' to 'DINT'
       ┌─ <internal>:15:13
       │
    15 │             i := ADD(left, right);
       │             ^^^^^^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'fb' to 'DINT'

    error[E037]: Invalid assignment: cannot assign 'fb' to 'DINT'
       ┌─ <internal>:17:13
       │
    17 │             i := AND(left, right);
       │             ^^^^^^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'fb' to 'DINT'

    error[E156]: Operator `MOD` is not defined for `fb` and `DINT`
       ┌─ <internal>:18:22
       │
    18 │             i := MOD(left, 2);
       │                      ^^^^^^^ Operator `MOD` is not defined for `fb` and `DINT`

    error[E156]: Operator `+` is not defined for `DATE` and `STRING`
       ┌─ <internal>:19:22
       │
    19 │             d := ADD(d, 'a');
       │                      ^^^^^^ Operator `+` is not defined for `DATE` and `STRING`

    error[E156]: Operator `-` is not defined for `DATE` and `STRING`
       ┌─ <internal>:20:22
       │
    20 │             d := SUB(d, 'a');
       │                      ^^^^^^ Operator `-` is not defined for `DATE` and `STRING`
    ");
}
