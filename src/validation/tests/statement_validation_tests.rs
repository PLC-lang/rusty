use insta::assert_snapshot;

use crate::test_utils::tests::parse_and_validate_buffered;

#[test]
fn assign_pointer_to_too_small_type_result_in_an_error() {
    //GIVEN assignment statements to DWORD
    //WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM FOO
            VAR
                ptr : REF_TO INT;
                address : DWORD;
            END_VAR

            address := 16#DEAD_BEEF;
            address := ptr;         //should throw error as address is too small to store full pointer
        END_PROGRAM
        ",
    );

    //THEN assignment with different type sizes are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn assign_too_small_type_to_pointer_result_in_an_error() {
    //GIVEN assignment statements to pointer
    //WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM FOO
            VAR
                ptr : REF_TO INT;
                address : DWORD;
            END_VAR

            address := 16#DEAD_BEEF;
            ptr := address;         //should throw error as address is too small to store full pointer
        END_PROGRAM
        ",
    );

    //THEN assignment with different type sizes are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn assign_pointer_to_lword() {
    //GIVEN assignment statements to lword
    //WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM FOO
            VAR
                ptr : REF_TO INT;
                address : LWORD;
            END_VAR

            address := 16#DEAD_BEEF;
            address := ptr;
        END_PROGRAM
        ",
    );

    //THEN every assignment is valid
    assert!(diagnostics.is_empty());
}

#[test]
fn assignment_to_constants_result_in_an_error() {
    // GIVEN assignment statements to constants, some to writable variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            ci: INT := 1;
        END_VAR

        VAR_GLOBAL
            i : INT;
        END_VAR

        PROGRAM prg
            VAR CONSTANT
                cl : INT := 1;
            END_VAR

            VAR
                l : INT := 1;
            END_VAR

            l   := 7;
            cl  := 4;
            i   := 1;
            ci  := 4;
        END_PROGRAM
      ",
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn assignment_to_enum_literals_results_in_error() {
    // GIVEN assignment statements to constants, some to writable variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE Color: (red, yellow, green); END_TYPE

        VAR_GLOBAL
            g_enum: (A, B, C);
        END_VAR

        PROGRAM prg
            VAR
                state: (OPEN, CLOSED);
            END_VAR

            OPEN := 3;
            B := A;
            red := green;
       END_PROGRAM
      ",
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn invalid_char_assignments() {
    // GIVEN invalid assignments to CHAR/WCHAR
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM mainProg
        VAR
            c : CHAR;
            c2 : CHAR;
            wc : WCHAR;
            wc2 : WCHAR;
            i : INT;
            s : STRING;
        END_VAR
            c := 'AJK%&/231'; // invalid
            wc := "898JKAN"; // invalid

            c := wc; // invalid
            wc := c; // invalid

            i := 54;
            c := i; // invalid
            c := 42; // invalid

            s := 'ABC';
            c := s; // invalid
            wc := s; // invalid

            i := c; // invalid
            s := c; // invalid

            c := 'A';
            c2 := 'B';
            c := c2;

            wc := "A";
            wc2 := "B";
            wc := wc2;
        END_PROGRAM"#,
    );

    // THEN every assignment should be reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn missing_string_compare_function_causes_error() {
    // GIVEN assignment statements to constants, some to writable variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM prg
            'a' =  'b'; // missing compare function :-(
            'a' <> 'b'; // missing compare function :-(
            'a' <  'b'; // missing compare function :-(
            'a' >  'b'; // missing compare function :-(
            'a' <= 'b'; // missing compare function :-(
            'a' >= 'b'; // missing compare function :-(
        END_PROGRAM
      ",
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn string_compare_function_cause_no_error_if_functions_exist() {
    // GIVEN assignment statements to constants, some to writable variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION STRING_EQUAL : BOOL VAR_INPUT a,b : STRING; END_VAR END_FUNCTION
        FUNCTION STRING_GREATER : BOOL VAR_INPUT a,b : STRING; END_VAR END_FUNCTION
        FUNCTION STRING_LESS : BOOL VAR_INPUT a,b : STRING; END_VAR END_FUNCTION

        PROGRAM prg
            'a' =  'b'; // missing compare function :-(
            'a' <> 'b'; // missing compare function :-(
            'a' <  'b'; // missing compare function :-(
            'a' >  'b'; // missing compare function :-(
            'a' <= 'b'; // missing compare function :-(
            'a' >= 'b'; // missing compare function :-(
        END_PROGRAM
      ",
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert!(diagnostics.is_empty());
}

#[test]
fn string_compare_function_with_wrong_signature_causes_error() {
    // GIVEN assignment statements to constants, some to writable variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION STRING_EQUAL : BOOL VAR_INPUT a : STRING; END_VAR END_FUNCTION

        PROGRAM prg
            'a' =  'b'; // missing compare function :-(
        END_PROGRAM
      ",
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn missing_wstring_compare_function_causes_error() {
    // GIVEN assignment statements to constants, some to writable variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM prg
            "a" =  "b"; // missing compare function :-(
            "a" <> "b"; // missing compare function :-(
            "a" <  "b"; // missing compare function :-(
            "a" >  "b"; // missing compare function :-(
            "a" <= "b"; // missing compare function :-(
            "a" >= "b"; // missing compare function :-(
        END_PROGRAM
      "#,
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn wstring_compare_function_cause_no_error_if_functions_exist() {
    // GIVEN assignment statements to constants, some to writable variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION WSTRING_EQUAL : BOOL VAR_INPUT a,b : WSTRING; END_VAR END_FUNCTION
        FUNCTION WSTRING_GREATER : BOOL VAR_INPUT a,b : WSTRING; END_VAR END_FUNCTION
        FUNCTION WSTRING_LESS : BOOL VAR_INPUT a,b : WSTRING; END_VAR END_FUNCTION

        PROGRAM prg
            "a" =  "b"; // missing compare function :-(
            "a" <> "b"; // missing compare function :-(
            "a" <  "b"; // missing compare function :-(
            "a" >  "b"; // missing compare function :-(
            "a" <= "b"; // missing compare function :-(
            "a" >= "b"; // missing compare function :-(
        END_PROGRAM
      "#,
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert!(diagnostics.is_empty());
}

#[test]
fn switch_case() {
    // GIVEN switch case statement
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            BASE : DINT := 1;
        END_VAR

        TYPE myType: ( MYTYPE_A := BASE+1 ); END_TYPE

        PROGRAM prog
        VAR
            input, res : DINT;
        END_VAR

            CASE input OF
                BASE:
                    res := 1;
                MYTYPE_A:
                    res := 2;
                MYTYPE_A+1:
                    res := 3;
                4:
                    res := 4;
                2*2+1:
                    res := 5;
        (BASE*6)..(BASE*10):
                    res := 6;
            END_CASE
        END_PROGRAM
      "#,
    );

    // THEN no errors should occure
    assert!(diagnostics.is_empty());
}

#[test]
fn switch_case_duplicate_integer_non_const_var_reference() {
    // GIVEN switch case with non constant variables
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            CONST : DINT := 8;
        END_VAR

        PROGRAM prog
        VAR
            input, res, x, y : DINT;
        END_VAR
            x := 2;
            y := x;

            CASE input OF
                x: // x is no constant => error
                    res := 1;
                y: // y is no constant => error
                    res := 2;
                2+x: // x is no constant => error
                    res := 3;
                CONST:
                    res := 4;
                CONST+x: // x is no constant => error
                    res := 5;
            END_CASE
        END_PROGRAM
      "#,
    );

    // THEN the non constant variables are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn switch_case_duplicate_integer() {
    // GIVEN switch case with duplicate constant conditions
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            BASE : DINT := 2;
            GLOB : DINT := 2;
        END_VAR

        TYPE myType: ( MYTYPE_A := BASE*2 ); END_TYPE

        PROGRAM prog
        VAR
            input, res : DINT;
        END_VAR
            CASE input OF
                4:
                    res := 1;
                BASE*2:
                    res := 2;
                BASE+GLOB:
                    res := 3;
                MYTYPE_A:
                    res := 4;
                2+2:
                    res := 5;
            END_CASE
        END_PROGRAM
      "#,
    );

    // THEN the non constant variables are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn switch_case_direct_access_conditions() {
    // GIVEN switch case with direct accesses as conditions
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            CONST : DWORD := 16#0002_0002;
        END_VAR

        PROGRAM prog
        VAR
            input, res : DINT;
            x : DWORD;
        END_VAR
            CASE input OF
                CONST.%W0:
                    res := 1;
                CONST.%W1: // the same value as CONST.%W0 => error
                    res := 2;
                x.%W0: // x is no constant => error
                    res := 3;
            END_CASE
        END_PROGRAM
      "#,
    );

    // THEN the duplicate value and the non constant variable are reported
    assert_snapshot!(diagnostics, @r"
    error[E078]: Case condition 2 occurs more than once
       ┌─ <internal>:14:17
       │
    14 │                 CONST.%W1: // the same value as CONST.%W0 => error
       │                 ^^^^^^^^^ Case condition 2 occurs more than once

    error[E080]: `x` is no const reference. Non constant variables are not supported in case conditions
       ┌─ <internal>:16:17
       │
    16 │                 x.%W0: // x is no constant => error
       │                 ^^^^^ `x` is no const reference. Non constant variables are not supported in case conditions
    ");
}

#[test]
fn switch_case_invalid_case_conditions() {
    // GIVEN switch case statement
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION foo : DINT
        END_FUNCTION

        PROGRAM main
        VAR
            input, res : DINT;
        END_VAR

            CASE input OF
                foo():
                    res := 1;
                res := 2:
                    res := 2;
            END_CASE
        END_PROGRAM
      "#,
    );

    // THEN
    assert_snapshot!(&diagnostics);
}

#[test]
fn switch_case_overlapping_conditions() {
    // GIVEN case statements whose conditions share a value
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            BASE : DINT := 5;
        END_VAR

        FUNCTION main : DINT
        VAR
            input, res : DINT;
        END_VAR
            // a value after a range that contains it
            CASE input OF
                0:          res := 1;
                1..9:       res := 2;
                5, 10, 20:  res := 3;
            ELSE
                res := 4;
            END_CASE

            // a range after a value that it contains
            CASE input OF
                BASE:       res := 1;
                1..9:       res := 2;
            END_CASE

            // two ranges, also when they share only a bound
            CASE input OF
                1..9:               res := 1;
                BASE..(BASE * 3):   res := 2;
                -3..1:              res := 3;
            END_CASE

            // values of one list
            CASE input OF
                5, 5:       res := 1;
            END_CASE
            CASE input OF
                1..9, BASE: res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN each condition that shares a value with an earlier condition is reported
    assert_snapshot!(&diagnostics, @r"
    error[E078]: Case condition 5 overlaps with case condition 1..9
       ┌─ <internal>:14:17
       │
    14 │                 5, 10, 20:  res := 3;
       │                 ^ Case condition 5 overlaps with case condition 1..9

    error[E078]: Case condition 1..9 overlaps with case condition 5
       ┌─ <internal>:22:17
       │
    22 │                 1..9:       res := 2;
       │                 ^^^^ Case condition 1..9 overlaps with case condition 5

    error[E078]: Case condition 5..15 overlaps with case condition 1..9
       ┌─ <internal>:28:17
       │
    28 │                 BASE..(BASE * 3):   res := 2;
       │                 ^^^^^^^^^^^^^^^^ Case condition 5..15 overlaps with case condition 1..9

    error[E078]: Case condition -3..1 overlaps with case condition 1..9
       ┌─ <internal>:29:17
       │
    29 │                 -3..1:              res := 3;
       │                 ^^^^^ Case condition -3..1 overlaps with case condition 1..9

    error[E078]: Case condition 5 occurs more than once
       ┌─ <internal>:34:20
       │
    34 │                 5, 5:       res := 1;
       │                    ^ Case condition 5 occurs more than once

    error[E078]: Case condition 5 overlaps with case condition 1..9
       ┌─ <internal>:37:23
       │
    37 │                 1..9, BASE: res := 2;
       │                       ^^^^ Case condition 5 overlaps with case condition 1..9
    ");
}

#[test]
fn switch_case_conditions_without_shared_values() {
    // GIVEN case statements whose conditions share no value
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            input, res : DINT;
            flag : BOOL;
        END_VAR
            // adjacent ranges and values
            CASE input OF
                -5..-1:     res := 1;
                0:          res := 2;
                1..4:       res := 3;
                5..9:       res := 4;
                10, 20:     res := 5;
            END_CASE

            // a range of one value
            CASE input OF
                5..5:       res := 1;
                6:          res := 2;
            END_CASE

            // both values of a BOOL
            CASE flag OF
                TRUE:       res := 1;
                FALSE:      res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN no condition is reported
    assert!(diagnostics.is_empty(), "{diagnostics}");
}

#[test]
fn switch_case_conditions_with_a_not_have_the_value_of_the_operand_type() {
    // GIVEN case conditions with a NOT, whose value has the size of its operand
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            zero : BOOL := 0;
        END_VAR

        FUNCTION main : DINT
        VAR
            input, res : DINT;
            small : BYTE;
            flag : BOOL;
        END_VAR
            // NOT BYTE#0 is 255, the conditions share no value
            CASE small OF
                0..1:                   res := 1;
                (NOT BYTE#0)..BYTE#255: res := 2;
            END_CASE
            CASE input OF
                -1:         res := 1;
                NOT BYTE#0: res := 2;
            END_CASE

            // the end of the range is 256
            CASE input OF
                1..((NOT BYTE#0) + 1):  res := 1;
                300:                    res := 2;
            END_CASE

            // a NOT of a BOOL is 0 or 1, also for a number as BOOL
            CASE flag OF
                (NOT BOOL#0)..TRUE:     res := 1;
            END_CASE
            CASE flag OF
                (NOT zero)..TRUE:       res := 1;
            END_CASE

            // a shared value is found
            CASE input OF
                255:        res := 1;
                NOT BYTE#0: res := 2;
            END_CASE
            CASE input OF
                NOT DINT#0: res := 1;
                NOT DINT#0: res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN only the conditions that share a value are reported
    assert_snapshot!(diagnostics, @r"
    error[E078]: Case condition 255 occurs more than once
       ┌─ <internal>:39:17
       │
    39 │                 NOT BYTE#0: res := 2;
       │                 ^^^^^^^^^^ Case condition 255 occurs more than once

    error[E078]: Case condition -1 occurs more than once
       ┌─ <internal>:43:17
       │
    43 │                 NOT DINT#0: res := 2;
       │                 ^^^^^^^^^^ Case condition -1 occurs more than once
    ");
}

#[test]
fn switch_case_condition_has_the_value_of_its_operation() {
    // GIVEN a range that ends with a negative result of two unsigned operands, which is 4294967295 at run time
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            wide : LINT;
            res : DINT;
        END_VAR
            CASE wide OF
                0..(UDINT#0 - UDINT#1): res := 1;
                4294967296:             res := 2;
                5:                      res := 3;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN the range matches values, and only the value inside it is reported
    assert_snapshot!(diagnostics, @r"
    error[E078]: Case condition 5 overlaps with case condition 0..4294967295
       ┌─ <internal>:10:17
       │
    10 │                 5:                      res := 3;
       │                 ^ Case condition 5 overlaps with case condition 0..4294967295
    ");
}

#[test]
fn switch_case_condition_reads_the_constant_of_an_instance() {
    // GIVEN a constant of a function block and a global constant with the same name
    // WHEN a case condition reads the constant through an instance
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            LIMIT : DINT := 20;
        END_VAR

        VAR_GLOBAL
            instance : fb;
        END_VAR

        FUNCTION_BLOCK fb
        VAR CONSTANT
            LIMIT : DINT := 1;
        END_VAR
        VAR
            input, res : DINT;
        END_VAR
            CASE input OF
                instance.LIMIT..10: res := 1;
            END_CASE
        END_FUNCTION_BLOCK
      "#,
    );

    // THEN the range is 1..10 and matches values
    assert!(diagnostics.is_empty(), "{diagnostics}");
}

#[test]
fn switch_case_condition_reads_the_constant_of_a_global_or_indexed_instance() {
    // GIVEN a constant of a function block, and an enum with the name of an instance and a variant with the name
    // of that constant
    // WHEN case conditions read the constant through a global reference and through an element of an array
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE Instance : (LIMIT := 9); END_TYPE

        VAR_GLOBAL
            instance : fb;
            instances : ARRAY[0..1] OF fb;
        END_VAR

        FUNCTION_BLOCK fb
        VAR CONSTANT
            LIMIT : DINT := 1;
        END_VAR
        VAR
            input, res : DINT;
        END_VAR
            CASE input OF
                .instance.LIMIT:            res := 1;
                instances[0].LIMIT + 1:     res := 2;
                9:                          res := 3;
            END_CASE
        END_FUNCTION_BLOCK
      "#,
    );

    // THEN the conditions are 1, 2 and 9
    assert!(diagnostics.is_empty(), "{diagnostics}");
}

#[test]
fn switch_case_condition_that_reads_a_variable_of_an_instance_is_no_constant() {
    // GIVEN a function block with a variable
    // WHEN case conditions read it through an instance
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            instance : fb;
        END_VAR

        FUNCTION_BLOCK fb
        VAR_INPUT
            threshold : DINT;
        END_VAR
        END_FUNCTION_BLOCK

        FUNCTION main : DINT
        VAR
            input, res : DINT;
        END_VAR
            CASE input OF
                instance.threshold:         res := 1;
                1..instance.threshold:      res := 2;
                instance.threshold + 1:     res := 3;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN each condition is reported
    assert_snapshot!(diagnostics, @"
    error[E080]: Case condition has no constant value
       ┌─ <internal>:17:17
       │
    17 │                 instance.threshold:         res := 1;
       │                 ^^^^^^^^^^^^^^^^^^ Case condition has no constant value

    error[E080]: Case condition has no constant value
       ┌─ <internal>:18:17
       │
    18 │                 1..instance.threshold:      res := 2;
       │                 ^^^^^^^^^^^^^^^^^^^^^ Case condition has no constant value

    error[E080]: Case condition has no constant value
       ┌─ <internal>:19:17
       │
    19 │                 instance.threshold + 1:     res := 3;
       │                 ^^^^^^^^^^^^^^^^^^^^^^ Case condition has no constant value
    ");
}

#[test]
fn switch_case_condition_does_not_read_a_global_for_a_member_of_a_variable() {
    // GIVEN a variable with the name of a type, and a global constant with the name of its member
    // WHEN a case condition reads the member of the variable
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE Rec : STRUCT flags : DINT; END_STRUCT END_TYPE
        TYPE Sample : STRUCT other : DINT; END_STRUCT END_TYPE

        VAR_GLOBAL CONSTANT
            flags : DINT := 1;
        END_VAR

        FUNCTION main : DINT
        VAR
            sample : Rec;
            input, res : DINT;
        END_VAR
            CASE input OF
                sample.flags:   res := 1;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN the condition is no constant
    assert_snapshot!(diagnostics, @"
    error[E080]: Case condition has no constant value
       ┌─ <internal>:15:17
       │
    15 │                 sample.flags:   res := 1;
       │                 ^^^^^^^^^^^^ Case condition has no constant value
    ");
}

#[test]
fn switch_case_conditions_are_compared_in_the_selector_type() {
    // GIVEN case statements whose conditions differ as written but are equal in the type of the selector
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            res : DINT;
            unsigned : USINT;
            signed : SINT;
        END_VAR
            // 256 is 0 in a USINT
            CASE unsigned OF
                0:          res := 1;
                256:        res := 2;
            END_CASE

            // -1 is 255 in a USINT
            CASE unsigned OF
                255:        res := 1;
                -1:         res := 2;
            END_CASE

            // 200 is -56 in a SINT
            CASE signed OF
                200..10:    res := 1;
                0..3:       res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN each condition is reported with its value in the type of the selector
    assert_snapshot!(&diagnostics, @"
    error[E078]: Case condition 0 occurs more than once
       ┌─ <internal>:11:17
       │
    11 │                 256:        res := 2;
       │                 ^^^ Case condition 0 occurs more than once

    error[E078]: Case condition 255 occurs more than once
       ┌─ <internal>:17:17
       │
    17 │                 -1:         res := 2;
       │                 ^^ Case condition 255 occurs more than once

    error[E078]: Case condition 0..3 overlaps with case condition -56..10
       ┌─ <internal>:23:17
       │
    23 │                 0..3:       res := 2;
       │                 ^^^^ Case condition 0..3 overlaps with case condition -56..10
    ");
}

#[test]
fn switch_case_duplicate_conditions_that_are_not_integer_literals() {
    // GIVEN case statements with BOOL, time and date conditions that share a value
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            ONE_SECOND : TIME := T#1s;
        END_VAR

        FUNCTION main : DINT
        VAR
            res : DINT;
            flag : BOOL;
            duration : TIME;
            long_duration : LTIME;
            day : DATE;
        END_VAR
            CASE flag OF
                TRUE:           res := 1;
                TRUE:           res := 2;
            END_CASE

            CASE duration OF
                T#1s:           res := 1;
                T#1000ms:       res := 2;
            END_CASE

            CASE duration OF
                ONE_SECOND:     res := 1;
                T#500ms..T#2s:  res := 2;
            END_CASE

            CASE long_duration OF
                LTIME#1s:       res := 1;
                LTIME#1000ms:   res := 2;
            END_CASE

            CASE day OF
                D#2020-01-02:   res := 1;
                D#2020-01-03:   res := 2;
                D#2020-01-02:   res := 3;
            END_CASE

            // a NOT of a BOOL is compared
            CASE flag OF
                NOT TRUE:       res := 1;
                FALSE:          res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN each condition that shares a value with an earlier condition is reported
    assert_snapshot!(&diagnostics, @"
    error[E078]: Case condition 1 occurs more than once
       ┌─ <internal>:16:17
       │
    16 │                 TRUE:           res := 2;
       │                 ^^^^ Case condition 1 occurs more than once

    error[E078]: Case condition 1000 occurs more than once
       ┌─ <internal>:21:17
       │
    21 │                 T#1000ms:       res := 2;
       │                 ^^^^^^^^ Case condition 1000 occurs more than once

    error[E078]: Case condition 500..2000 overlaps with case condition 1000
       ┌─ <internal>:26:17
       │
    26 │                 T#500ms..T#2s:  res := 2;
       │                 ^^^^^^^^^^^^^ Case condition 500..2000 overlaps with case condition 1000

    error[E078]: Case condition 1000000000 occurs more than once
       ┌─ <internal>:31:17
       │
    31 │                 LTIME#1000ms:   res := 2;
       │                 ^^^^^^^^^^^^ Case condition 1000000000 occurs more than once

    error[E078]: Case condition 1577923200 occurs more than once
       ┌─ <internal>:37:17
       │
    37 │                 D#2020-01-02:   res := 3;
       │                 ^^^^^^^^^^^^ Case condition 1577923200 occurs more than once

    error[E078]: Case condition 0 occurs more than once
       ┌─ <internal>:43:17
       │
    43 │                 FALSE:          res := 2;
       │                 ^^^^^ Case condition 0 occurs more than once
    ");
}

#[test]
fn switch_case_duplicate_character_conditions() {
    // GIVEN case statements with CHAR and WCHAR conditions that share a value
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            res : DINT;
            letter : CHAR;
            wide_letter : WCHAR;
        END_VAR
            CASE letter OF
                'A':    res := 1;
                'B':    res := 2;
                'A':    res := 3;
            END_CASE

            CASE wide_letter OF
                "A":    res := 1;
                "A":    res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN each character that occurs again is reported with its code
    assert_snapshot!(&diagnostics, @r#"
    error[E078]: Case condition 65 occurs more than once
       ┌─ <internal>:11:17
       │
    11 │                 'A':    res := 3;
       │                 ^^^ Case condition 65 occurs more than once

    error[E078]: Case condition 65 occurs more than once
       ┌─ <internal>:16:17
       │
    16 │                 "A":    res := 2;
       │                 ^^^ Case condition 65 occurs more than once
    "#);
}

#[test]
fn switch_case_range_without_values() {
    // GIVEN case statements with a range whose start is greater than its end
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            input, res : DINT;
            unsigned : USINT;
        END_VAR
            CASE input OF
                9..1:       res := 1;
                5:          res := 2;
            END_CASE

            // 260 is 4 in a USINT
            CASE unsigned OF
                250..260:   res := 1;
                3:          res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN each range is reported, and no later condition overlaps with it
    assert_snapshot!(&diagnostics, @"
    error[E080]: Case condition 9..1 matches no value, its start is greater than its end
      ┌─ <internal>:8:17
      │
    8 │                 9..1:       res := 1;
      │                 ^^^^ Case condition 9..1 matches no value, its start is greater than its end

    error[E080]: Case condition 250..4 matches no value, its start is greater than its end
       ┌─ <internal>:14:17
       │
    14 │                 250..260:   res := 1;
       │                 ^^^^^^^^ Case condition 250..4 matches no value, its start is greater than its end
    ");
}

#[test]
fn switch_case_multiplied_statement_as_condition() {
    // GIVEN a case statement with multiplied statements as conditions
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION main : DINT
        VAR
            input, res : DINT;
        END_VAR
            CASE input OF
                4294967295(1):  res := 1;
                2, 3(5):        res := 2;
            END_CASE
        END_FUNCTION
      "#,
    );

    // THEN each multiplied statement is reported once, its element is not repeated
    assert_snapshot!(&diagnostics, @"
    error[E079]: Invalid case condition
      ┌─ <internal>:7:17
      │
    7 │                 4294967295(1):  res := 1;
      │                 ^^^^^^^^^^^^^ Invalid case condition

    error[E079]: Invalid case condition
      ┌─ <internal>:8:20
      │
    8 │                 2, 3(5):        res := 2;
      │                    ^^^^ Invalid case condition
    ");
}

#[test]
fn case_condition_used_outside_case_statement() {
    // GIVEN switch case statement
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM main
        VAR
            var1 : TOD;
        END_VAR
            var1 := TOD#20:15:30:123;
            23:
            var1 := TOD#20:15:30;
        END_PROGRAM
      "#,
    );

    // THEN
    assert_snapshot!(&diagnostics);
}

#[test]
fn subrange_compare_function_causes_no_error() {
    // GIVEN comparison of subranges
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM main
        VAR
            a, b, c, d, e, f : BOOL;
        END_VAR
        VAR_TEMP
            x,y : INT(0..500);
        END_VAR
            a := x < y;
            b := x = y;
            c := x = 3;
            d := y = 500;
            e := x >= 0 AND x <= 500;
            f := x < 0 OR x > 500;
        END_PROGRAM
        "#,
    );

    // THEN the validator does not throw an error
    assert!(diagnostics.is_empty());
}

#[test]
fn aliased_subrange_compare_function_causes_no_error() {
    // GIVEN comparison of aliased subranges
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE MyInt: INT(0..500); END_TYPE
        PROGRAM main
        VAR
            a, b, c, d, e, f : BOOL;
        END_VAR
        VAR_TEMP
            x,y : MyInt;
        END_VAR
            a := x < y;
            b := x = y;
            c := x = 3;
            d := y = 500;
            e := x >= 0 AND x <= 500;
            f := x < 0 OR x > 500;
        END_PROGRAM
        "#,
    );

    // THEN the validator does not throw an error
    assert!(diagnostics.is_empty());
}

#[test]
fn aliased_int_compare_function_causes_no_error() {
    // GIVEN comparison of aliased integers
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE MyInt: INT; END_TYPE
        PROGRAM main
        VAR
            a, b, c, d, e, f : BOOL;
        END_VAR
        VAR_TEMP
            x,y : MyInt;
        END_VAR
            a := x < y;
            b := x = y;
            c := x = 3;
            d := y = 500;
            e := x >= 0 AND x <= 500;
            f := x < 0 OR x > 500;
        END_PROGRAM
        "#,
    );

    // THEN the validator does not throw an error
    assert!(diagnostics.is_empty());
}

#[test]
fn program_missing_inout_assignment() {
    // GIVEN
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM prog
        VAR_INPUT
            input1 : DINT;
        END_VAR
        VAR_OUTPUT
            output1 : DINT;
        END_VAR
        VAR_IN_OUT
            inout1 : DINT;
        END_VAR
        END_PROGRAM

        PROGRAM main
        VAR
            var1, var2, var3 : DINT;
        END_VAR
            prog(input1 := var1, output1 => var2);
            prog(var1, var2);
            prog(var1);
            prog();
        END_PROGRAM
        ",
    );
    // THEN
    assert_snapshot!(&diagnostics);
}

#[test]
fn function_call_parameter_validation() {
    // GIVEN
    // WHEN
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION foo : DINT
        VAR_INPUT
            input1 : DINT;
        END_VAR
        VAR_IN_OUT
            inout1 : DINT;
        END_VAR
        VAR_OUTPUT
            output1 : DINT;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR
            var1 : DINT;
            var2 : STRING;
            var3 : REF_TO WSTRING;
            var4 : REAL;
        END_VAR
            foo(input1 := var1, inout1 := var1, output1 => var1); // valid

            foo(output1 => var1, var1, var1); // invalid cannot mix explicit and implicit

            foo(input1 := var2, inout1 := var3, output1 => var4); // invalid types assigned
            //                                  ^^^^^^^^^^^^^^^ REAL assignment to DINT is valid
            foo(var2, var3, var4); // invalid types assigned
            //              ^^^^ REAL assignment to DINT is valid
        END_PROGRAM
        "#,
    );

    // THEN
    assert_snapshot!(&diagnostics);
}

#[test]
fn program_call_parameter_validation() {
    // GIVEN
    // WHEN
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM prog
        VAR_INPUT
            input1 : DINT;
        END_VAR
        VAR_IN_OUT
            inout1 : DINT;
        END_VAR
        VAR_OUTPUT
            output1 : DINT;
        END_VAR
        END_PROGRAM

        PROGRAM main
        VAR
            var1 : DINT;
            var2 : STRING;
            var3 : REF_TO WSTRING;
            var4 : REAL;
        END_VAR
            prog(input1 := var1, inout1 := var1, output1 => var1); // valid

            prog(output1 => var1, var1, var1); // invalid cannot mix explicit and implicit

            prog(input1 := var2, inout1 := var3, output1 => var4); // invalid types assigned
            //                                   ^^^^^^^^^^^^^^^ REAL assignment to DINT is valid
            prog(var2, var3, var4); // invalid types assigned
            //               ^^^^ REAL assignment to DINT is valid
        END_PROGRAM
        "#,
    );

    // THEN
    assert_snapshot!(&diagnostics);
}

#[test]
fn reference_to_reference_assignments_in_function_arguments() {
    let diagnostics = parse_and_validate_buffered(
        r#"
    VAR_GLOBAL
        global1 : STRUCT_params;
        global2 : STRUCT_params;
        global3 : STRUCT_params;

        global4 : INT := 1;
        global5 : REAL := 1.1;
        global6 : String[6] := 'foobar';
    END_VAR

    TYPE STRUCT_params :
        STRUCT
            param1 : BOOL;
            param2 : BOOL;
            param3 : BOOL;
        END_STRUCT
    END_TYPE

    PROGRAM prog
        VAR_INPUT
            input1 : REF_TO STRUCT_params;
            input2 : REF_TO STRUCT_params;
            input3 : REF_TO STRUCT_params;
        END_VAR
    END_PROGRAM

    PROGRAM main
        prog(
            // ALL of these should be valid
            input1 := ADR(global1),
            input2 := REF(global2),
        );

        prog(
            // ALL of these should be valid because ADR(...) returns no type information and instead
            // only a LWORD is returned which we allow to be assigned to any pointer
            input1 := ADR(global4),
            input2 := ADR(global5),
            input3 := ADR(global6),
        );

        prog(
            // NONE of these should be valid because REF(...) returns type information and we
            // explicitly check if pointer assignments are of the same type
            input1 := REF(global4),
            input2 := REF(global5),
            input3 := REF(global6),
        );
    END_PROGRAM
    "#,
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn ref_builtin_function_reports_invalid_param_count() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            x: ARRAY[0..1] OF INT;
        END_VAR
            REF(x); // valid
            REF();
            REF(x, 1, 2, 'abc');
        END_FUNCTION
    ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn builtin_functions_named_arguments_mixed_with_positional_arguments() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            arr: ARRAY[0..5] OF INT;
            a, b: INT;
            sel: BOOL;
        END_VAR
            // SEL with mixed named and positional parameter
            a := SEL(G := sel, IN0 := a, b);

            // SIZEOF only has one parameter so no mixing possible

            // MOVE only has one parameter so no mixing possible

            // ADR only has one parameter so no mixing possible

            // REF only has one parameter so no mixing possible

            // UPPER_BOUND with mixed named and positional parameter
            a := UPPER_BOUND(arr := arr, 1);

            // LOWER_BOUND with mixed named and positional parameter
            a := LOWER_BOUND(arr := arr, 1);

            // LOWER_BOUND with mixed named and positional parameter
            a := DIV(IN1 := a, b);

            // LOWER_BOUND with mixed named and positional parameter
            a := SUB(IN1 := a, b);
        END_FUNCTION
    ",
    );

    assert_snapshot!(diagnostics, @"
    error[E037]: Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:20:30
       │
    20 │             a := UPPER_BOUND(arr := arr, 1);
       │                              ^^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:20:18
       │
    20 │             a := UPPER_BOUND(arr := arr, 1);
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E037]: Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:23:30
       │
    23 │             a := LOWER_BOUND(arr := arr, 1);
       │                              ^^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:23:18
       │
    23 │             a := LOWER_BOUND(arr := arr, 1);
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.
    ");
}

#[test]
fn mixed_implicit_explicit_user_function_call() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION myfunc : INT
        VAR_INPUT
            a : INT := 1;
            b : INT := 2;
            c : INT := 3;
        END_VAR
            myfunc := a + b + c;
        END_FUNCTION

        PROGRAM main
        VAR x : INT; END_VAR
            // pure calls — no warnings
            x := myfunc();
            x := myfunc(10, 20, 30);
            x := myfunc(a := 10, b := 20, c := 30);

            // mixed calls — each positional arg after/before named gets E132
            x := myfunc(10, b := 20);
            x := myfunc(a := 10, 20);
            x := myfunc(10, b := 20, c := 30);
            x := myfunc(a := 10, 20, c := 30);
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"");
}

#[test]
fn mixed_implicit_explicit_program_call() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM myprog
        VAR_INPUT
            a : INT;
            b : INT;
        END_VAR
        END_PROGRAM

        PROGRAM main
        VAR x : INT; END_VAR
            myprog(10, b := 20);
            myprog(a := 10, 20);
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"");
}

#[test]
fn mixed_implicit_explicit_function_block_call() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK MyFB
        VAR_INPUT
            a : INT;
            b : INT;
        END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
        VAR fb : MyFB; END_VAR
            fb(10, b := 20);
            fb(a := 10, 20);
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"");
}

#[test]
fn mixed_implicit_explicit_type_errors_still_reported() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION myfunc : INT
        VAR_INPUT
            a : INT;
            b : STRING;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR
            x : INT;
            s : STRING;
        END_VAR
            // type error on the positional arg + mixing warning
            x := myfunc(a := x, x);
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"
    error[E037]: Invalid assignment: cannot assign 'INT' to 'STRING'
       ┌─ <internal>:15:33
       │
    15 │             x := myfunc(a := x, x);
       │                                 ^ Invalid assignment: cannot assign 'INT' to 'STRING'
    ");
}

#[test]
fn mixed_implicit_explicit_named_first_general_case() {
    // named arg that is NOT the first parameter, followed by a positional arg
    // i.e. myfunc(b := 20, 1) where params are (a, b)
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION myfunc : INT
        VAR_INPUT
            a : INT;
            b : INT;
            c : INT;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR x : INT; END_VAR
            // b named, then 1 positional -> 1 should fill 'a', 2 should fill 'c'
            x := myfunc(b := 20, 1, 3);
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"");
}

#[test]
fn mixed_implicit_explicit_collision_positional_and_named_same_param() {
    // The positional arg `1` would naturally fill param `a`, but the caller also supplies `a := 10`.
    // E131 flags the collision so the ambiguity is visible — without it the resolver would silently
    // reinterpret `myfunc(1, a := 10)` as `a := 10, b := 1`.
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION myfunc : INT
        VAR_INPUT
            a : INT;
            b : INT;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR x : INT; END_VAR
            x := myfunc(1, a := 10);
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"
    error[E131]: Positional argument collides with later named argument `a`
       ┌─ <internal>:11:25
       │
    11 │             x := myfunc(1, a := 10);
       │                         ^  ------- see also
       │                         │   
       │                         Positional argument collides with later named argument `a`
    ");
}

#[test]
fn mixed_implicit_explicit_var_in_out_is_resolved() {
    // VAR_IN_OUT passed by reference in a mixed call, both as positional and as named.
    // Only E132 (mixing) fires — VAR_IN_OUT itself resolves cleanly.
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION foo : DINT
        VAR_INPUT
            input1 : DINT;
        END_VAR
        VAR_IN_OUT
            inout1 : DINT;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR
            v1 : DINT;
            v2 : DINT;
        END_VAR
            foo(v1, inout1 := v2);       // positional input, named inout
            foo(input1 := v1, v2);       // named input, positional inout
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"");
}

#[test]
fn mixed_implicit_explicit_non_trailing_default_is_rejected() {
    // Gap — pinned for future reference:
    //
    // IEC 61131-3 treats every input as zero-initialized, so semantically
    // `myfunc(a := 0, 2)` with signature `(a, b := 1, c)` should resolve to
    // a=0, b=2, c=0 (implicit zero-default for c). Today the arity check at
    // validate_argument_count uses `take_while` from the END of the param list,
    // so only TRAILING defaults count as optional. A default sandwiched between
    // non-default params (here: b) doesn't make the call arity-flexible.
    //
    // Both forms below are rejected — mixed and all-named — so the mixing
    // feature in this branch is not the cause.
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION myfunc : INT
        VAR_INPUT
            a : INT;
            b : INT := 1;
            c : INT;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR x : INT; END_VAR
            x := myfunc(a := 0, 2);        // mixed
            x := myfunc(a := 0, c := 2);   // all named, still rejected
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"
    error[E032]: this POU takes 3 arguments but 2 arguments were supplied
       ┌─ <internal>:12:18
       │
    12 │             x := myfunc(a := 0, 2);        // mixed
       │                  ^^^^^^ this POU takes 3 arguments but 2 arguments were supplied

    error[E032]: this POU takes 3 arguments but 2 arguments were supplied
       ┌─ <internal>:13:18
       │
    13 │             x := myfunc(a := 0, c := 2);   // all named, still rejected
       │                  ^^^^^^ this POU takes 3 arguments but 2 arguments were supplied
    ");
}

#[test]
fn mixed_implicit_explicit_missing_required_param() {
    // `b` has no default. `myfunc(1, c := 3)` fills a=1 via positional, skips b, names c.
    // The arity check (E032) catches this — the resolver doesn't track per-param coverage, but
    // counting args is enough to flag the hole when no param has a default.
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION myfunc : INT
        VAR_INPUT
            a : INT;
            b : INT;
            c : INT;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR x : INT; END_VAR
            x := myfunc(1, c := 3);
        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics, @"
    error[E032]: this POU takes 3 arguments but 2 arguments were supplied
       ┌─ <internal>:12:18
       │
    12 │             x := myfunc(1, c := 3);
       │                  ^^^^^^ this POU takes 3 arguments but 2 arguments were supplied
    ");
}

#[test]
fn builtin_functions_named_arguments_invalid_parameter_names() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            arr: ARRAY[0..5] OF INT;
            arr2: ARRAY[0..5] OF INT;
            a, b: INT;
            sel: BOOL;
        END_VAR
            // SEL with wrong parameter names
            a := SEL(WRONG := sel, IN0 := a, IN1 := b);
            a := SEL(G := sel, INVALID := a, IN1 := b);

            // MOVE with wrong parameter name
            arr2 := MOVE(SOURCE := arr);

            // SIZEOF with wrong parameter name
            a := SIZEOF(INVALID := arr);

            // ADR with wrong parameter name
            ADR(WRONG := arr);

            // REF with wrong parameter name
            REF(INVALID := arr);

            // UPPER_BOUND with wrong parameter names
            a := UPPER_BOUND(INVALID := arr, DIM := 1);
            a := UPPER_BOUND(ARR := arr, WRONG := 1);

            // LOWER_BOUND with wrong parameter names
            a := LOWER_BOUND(WRONG := arr, DIM := 1);
            a := LOWER_BOUND(ARR := arr, INVALID := 1);
        END_FUNCTION
    ",
    );

    assert_snapshot!(diagnostics, @"
    error[E089]: Invalid call parameters
       ┌─ <internal>:10:22
       │
    10 │             a := SEL(WRONG := sel, IN0 := a, IN1 := b);
       │                      ^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to WRONG
       ┌─ <internal>:10:22
       │
    10 │             a := SEL(WRONG := sel, IN0 := a, IN1 := b);
       │                      ^^^^^ Could not resolve reference to WRONG

    error[E089]: Invalid call parameters
       ┌─ <internal>:11:32
       │
    11 │             a := SEL(G := sel, INVALID := a, IN1 := b);
       │                                ^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to INVALID
       ┌─ <internal>:11:32
       │
    11 │             a := SEL(G := sel, INVALID := a, IN1 := b);
       │                                ^^^^^^^ Could not resolve reference to INVALID

    error[E089]: Invalid call parameters
       ┌─ <internal>:14:26
       │
    14 │             arr2 := MOVE(SOURCE := arr);
       │                          ^^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to SOURCE
       ┌─ <internal>:14:26
       │
    14 │             arr2 := MOVE(SOURCE := arr);
       │                          ^^^^^^ Could not resolve reference to SOURCE

    error[E037]: Invalid assignment: cannot assign 'U' to 'ARRAY[0..5] OF INT'
       ┌─ <internal>:14:13
       │
    14 │             arr2 := MOVE(SOURCE := arr);
       │             ^^^^^^^^^^^^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'U' to 'ARRAY[0..5] OF INT'

    error[E089]: Invalid call parameters
       ┌─ <internal>:17:25
       │
    17 │             a := SIZEOF(INVALID := arr);
       │                         ^^^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to INVALID
       ┌─ <internal>:17:25
       │
    17 │             a := SIZEOF(INVALID := arr);
       │                         ^^^^^^^ Could not resolve reference to INVALID

    warning[E067]: Implicit downcast from 'ULINT' to 'INT'.
       ┌─ <internal>:17:18
       │
    17 │             a := SIZEOF(INVALID := arr);
       │                  ^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'ULINT' to 'INT'.

    error[E089]: Invalid call parameters
       ┌─ <internal>:20:17
       │
    20 │             ADR(WRONG := arr);
       │                 ^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to WRONG
       ┌─ <internal>:20:17
       │
    20 │             ADR(WRONG := arr);
       │                 ^^^^^ Could not resolve reference to WRONG

    error[E089]: Invalid call parameters
       ┌─ <internal>:23:17
       │
    23 │             REF(INVALID := arr);
       │                 ^^^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to INVALID
       ┌─ <internal>:23:17
       │
    23 │             REF(INVALID := arr);
       │                 ^^^^^^^ Could not resolve reference to INVALID

    error[E089]: Invalid call parameters
       ┌─ <internal>:26:30
       │
    26 │             a := UPPER_BOUND(INVALID := arr, DIM := 1);
       │                              ^^^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to INVALID
       ┌─ <internal>:26:30
       │
    26 │             a := UPPER_BOUND(INVALID := arr, DIM := 1);
       │                              ^^^^^^^ Could not resolve reference to INVALID

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:26:18
       │
    26 │             a := UPPER_BOUND(INVALID := arr, DIM := 1);
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E037]: Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:27:30
       │
    27 │             a := UPPER_BOUND(ARR := arr, WRONG := 1);
       │                              ^^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'

    error[E089]: Invalid call parameters
       ┌─ <internal>:27:42
       │
    27 │             a := UPPER_BOUND(ARR := arr, WRONG := 1);
       │                                          ^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to WRONG
       ┌─ <internal>:27:42
       │
    27 │             a := UPPER_BOUND(ARR := arr, WRONG := 1);
       │                                          ^^^^^ Could not resolve reference to WRONG

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:27:18
       │
    27 │             a := UPPER_BOUND(ARR := arr, WRONG := 1);
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E089]: Invalid call parameters
       ┌─ <internal>:30:30
       │
    30 │             a := LOWER_BOUND(WRONG := arr, DIM := 1);
       │                              ^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to WRONG
       ┌─ <internal>:30:30
       │
    30 │             a := LOWER_BOUND(WRONG := arr, DIM := 1);
       │                              ^^^^^ Could not resolve reference to WRONG

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:30:18
       │
    30 │             a := LOWER_BOUND(WRONG := arr, DIM := 1);
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E037]: Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:31:30
       │
    31 │             a := LOWER_BOUND(ARR := arr, INVALID := 1);
       │                              ^^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'

    error[E089]: Invalid call parameters
       ┌─ <internal>:31:42
       │
    31 │             a := LOWER_BOUND(ARR := arr, INVALID := 1);
       │                                          ^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to INVALID
       ┌─ <internal>:31:42
       │
    31 │             a := LOWER_BOUND(ARR := arr, INVALID := 1);
       │                                          ^^^^^^^ Could not resolve reference to INVALID

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:31:18
       │
    31 │             a := LOWER_BOUND(ARR := arr, INVALID := 1);
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.
    ");
}

#[test]
fn builtin_functions_named_arguments_type_mismatches() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            arr: ARRAY[0..5] OF INT;
            a, b: INT;
            sel: BOOL;
            str_val: STRING;
        END_VAR
            // SEL with type mismatches
            a := SEL(G := str_val, IN0 := a, IN1 := b);  // wrong type for selector

            // MOVE with type mismatches
            MOVE(IN := a, OUT := str_val);  // incompatible array types

            // SIZEOF - should work with any type, so no type mismatch possible

            // ADR - should work with any type, so no type mismatch possible

            // REF - should work with any type, so no type mismatch possible

            // UPPER_BOUND with type mismatches
            a := UPPER_BOUND(ARR := a, DIM := 1);  // not an array
            a := UPPER_BOUND(ARR := arr, DIM := str_val);  // wrong type for dimension

            // LOWER_BOUND with type mismatches
            a := LOWER_BOUND(ARR := str_val, DIM := 1);  // not an array
            a := LOWER_BOUND(ARR := arr, DIM := sel);  // wrong type for dimension
        END_FUNCTION
    ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E037]: Invalid assignment: cannot assign 'STRING' to 'BOOL'
       ┌─ <internal>:10:22
       │
    10 │             a := SEL(G := str_val, IN0 := a, IN1 := b);  // wrong type for selector
       │                      ^^^^^^^^^^^^ Invalid assignment: cannot assign 'STRING' to 'BOOL'

    error[E089]: Invalid call parameters
       ┌─ <internal>:13:27
       │
    13 │             MOVE(IN := a, OUT := str_val);  // incompatible array types
       │                           ^^^^^^^^^^^^^^ Invalid call parameters

    error[E048]: Could not resolve reference to OUT
       ┌─ <internal>:13:27
       │
    13 │             MOVE(IN := a, OUT := str_val);  // incompatible array types
       │                           ^^^ Could not resolve reference to OUT

    error[E037]: Invalid assignment: cannot assign 'INT' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:22:30
       │
    22 │             a := UPPER_BOUND(ARR := a, DIM := 1);  // not an array
       │                              ^^^^^^^^ Invalid assignment: cannot assign 'INT' to 'VARIABLE LENGTH ARRAY'

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:22:18
       │
    22 │             a := UPPER_BOUND(ARR := a, DIM := 1);  // not an array
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E062]: Invalid type nature for generic argument. STRING is no ANY_INT
       ┌─ <internal>:23:49
       │
    23 │             a := UPPER_BOUND(ARR := arr, DIM := str_val);  // wrong type for dimension
       │                                                 ^^^^^^^ Invalid type nature for generic argument. STRING is no ANY_INT

    error[E037]: Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:23:30
       │
    23 │             a := UPPER_BOUND(ARR := arr, DIM := str_val);  // wrong type for dimension
       │                              ^^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:23:18
       │
    23 │             a := UPPER_BOUND(ARR := arr, DIM := str_val);  // wrong type for dimension
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E037]: Invalid assignment: cannot assign 'STRING' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:26:30
       │
    26 │             a := LOWER_BOUND(ARR := str_val, DIM := 1);  // not an array
       │                              ^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'STRING' to 'VARIABLE LENGTH ARRAY'

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:26:18
       │
    26 │             a := LOWER_BOUND(ARR := str_val, DIM := 1);  // not an array
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E062]: Invalid type nature for generic argument. BOOL is no ANY_INT
       ┌─ <internal>:27:49
       │
    27 │             a := LOWER_BOUND(ARR := arr, DIM := sel);  // wrong type for dimension
       │                                                 ^^^ Invalid type nature for generic argument. BOOL is no ANY_INT

    error[E037]: Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'
       ┌─ <internal>:27:30
       │
    27 │             a := LOWER_BOUND(ARR := arr, DIM := sel);  // wrong type for dimension
       │                              ^^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..5] OF INT' to 'VARIABLE LENGTH ARRAY'

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:27:18
       │
    27 │             a := LOWER_BOUND(ARR := arr, DIM := sel);  // wrong type for dimension
       │                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit downcast from 'DINT' to 'INT'.
    ");
}

#[test]
fn address_of_operations() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE MyStruct: STRUCT
            a : SubStruct;
        END_STRUCT
        END_TYPE

        TYPE SubStruct: STRUCT
            b : INT;
        END_STRUCT
        END_TYPE

        PROGRAM main
            VAR
                a: INT;
                b: ARRAY[0..5] OF INT;
                c: MyStruct;
            END_VAR

            // Should work
            REF(a);
            REF(b[1]);
            REF(c.a.b);

            // Should not work
            REF(REF(a));
            REF(100);
            REF(a+3);
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn validate_call_by_ref() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION func : DINT
            VAR_INPUT
                byValInput : INT;
            END_VAR

            VAR_IN_OUT
                byRefInOut : INT;
            END_VAR

            VAR_OUTPUT
                byRefOutput : INT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                x : INT := 1;
            END_VAR

            // The second and third arguments are expected to be references, as such
            // any call to `func` where these two arguments are literals will fail
            func(1, 2, 3);
            func(1, 2, x);
            func(1, x, 3);
            func(1, x, x); // Valid
            func(x, 2, 3);
            func(x, 2, x);
            func(x, x, 3);
            func(x, x, x); // Valid
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn validate_call_by_ref_explicit() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION func : DINT
            VAR_INPUT
                byValInput : INT;
            END_VAR

            VAR_IN_OUT
                byRefInOut : INT;
            END_VAR

            VAR_OUTPUT
                byRefOutput : INT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                x : INT := 1;
            END_VAR

            // The second and third arguments are expected to be references, as such
            // any call to `func` where these two arguments are literals will fail
            func(byValInput := 1, byRefInOut := 2, byRefOutput =>  );
            func(byValInput := 1, byRefInOut := x, byRefOutput =>  ); // Valid (Output assignments are optional)
            func(byValInput := 1, byRefInOut := 2, byRefOutput => 3);
            func(byValInput := 1, byRefInOut := 2, byRefOutput => x);
            func(byValInput := 1, byRefInOut := x, byRefOutput => 3);
            func(byValInput := 1, byRefInOut := x, byRefOutput => x); // Valid
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn validate_call_by_ref_reference_to_input() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION func : DINT
            VAR_INPUT
                refIn : REFERENCE TO DINT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                x : DINT;
                r : REFERENCE TO DINT;
            END_VAR

            func(refIn := x); // Valid
            func(refIn := r); // Valid
            func(x);          // Valid
            func(refIn := 5);
            func(refIn := x + 1);
            func(refIn := );
            func(5);
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @"
    error[E031]: Expected a reference for parameter refIn because their type is REFERENCE TO
       ┌─ <internal>:17:27
       │
    17 │             func(refIn := 5);
       │                           ^ Expected a reference for parameter refIn because their type is REFERENCE TO

    error[E031]: Expected a reference for parameter refIn because their type is REFERENCE TO
       ┌─ <internal>:18:27
       │
    18 │             func(refIn := x + 1);
       │                           ^^^^^ Expected a reference for parameter refIn because their type is REFERENCE TO

    error[E031]: Expected a reference for parameter refIn because their type is REFERENCE TO
       ┌─ <internal>:19:27
       │
    19 │             func(refIn := );
       │                           ^ Expected a reference for parameter refIn because their type is REFERENCE TO

    error[E031]: Expected a reference for parameter refIn because their type is REFERENCE TO
       ┌─ <internal>:20:18
       │
    20 │             func(5);
       │                  ^ Expected a reference for parameter refIn because their type is REFERENCE TO
    ");
}

#[test]
fn validate_reference_to_input_argument_must_have_identical_type() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION func : DINT
            VAR_INPUT
                refIn : REFERENCE TO DINT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                d : DINT;
                i : INT;
                l : LINT;
                r : REFERENCE TO DINT;
                ri : REFERENCE TO INT;
                p : REF_TO DINT;
            END_VAR

            func(refIn := d); // Valid
            func(refIn := r); // Valid
            func(refIn := i);
            func(refIn := l);
            func(refIn := ri);
            func(refIn := p);
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @"
    error[E037]: Parameter refIn is passed by reference, it requires an argument of type DINT but got INT
       ┌─ <internal>:20:27
       │
    20 │             func(refIn := i);
       │                           ^ Parameter refIn is passed by reference, it requires an argument of type DINT but got INT

    error[E037]: Parameter refIn is passed by reference, it requires an argument of type DINT but got LINT
       ┌─ <internal>:21:27
       │
    21 │             func(refIn := l);
       │                           ^ Parameter refIn is passed by reference, it requires an argument of type DINT but got LINT

    warning[E067]: Implicit downcast from 'LINT' to 'DINT'.
       ┌─ <internal>:21:27
       │
    21 │             func(refIn := l);
       │                           ^ Implicit downcast from 'LINT' to 'DINT'.

    error[E037]: Parameter refIn is passed by reference, it requires an argument of type DINT but got INT
       ┌─ <internal>:22:27
       │
    22 │             func(refIn := ri);
       │                           ^^ Parameter refIn is passed by reference, it requires an argument of type DINT but got INT

    error[E065]: The type DINT 32 is too small to hold a Pointer
       ┌─ <internal>:23:18
       │
    23 │             func(refIn := p);
       │                  ^^^^^^^^^^ The type DINT 32 is too small to hold a Pointer
    ");
}

#[test]
fn validate_by_ref_argument_must_have_identical_type() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION func : DINT
            VAR_IN_OUT
                io : DINT;
            END_VAR

            VAR_OUTPUT
                out : DINT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                d : DINT;
                i : INT;
                l : LINT;
                r : REAL;
            END_VAR

            func(io := d, out => d); // Valid
            func(io := i, out => d); // Smaller argument, accessed beyond its bounds
            func(io := d, out => i);
            func(io := l, out => d); // Larger argument, endianness-dependent reinterpretation
            func(io := d, out => l);
            func(io := r, out => d); // Equal size, reinterpreted bit pattern
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @"
    error[E037]: Parameter io is passed by reference, it requires an argument of type DINT but got INT
       ┌─ <internal>:21:24
       │
    21 │             func(io := i, out => d); // Smaller argument, accessed beyond its bounds
       │                        ^ Parameter io is passed by reference, it requires an argument of type DINT but got INT

    error[E037]: Parameter out is passed by reference, it requires an argument of type DINT but got INT
       ┌─ <internal>:22:34
       │
    22 │             func(io := d, out => i);
       │                                  ^ Parameter out is passed by reference, it requires an argument of type DINT but got INT

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:22:27
       │
    22 │             func(io := d, out => i);
       │                           ^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E037]: Parameter io is passed by reference, it requires an argument of type DINT but got LINT
       ┌─ <internal>:23:24
       │
    23 │             func(io := l, out => d); // Larger argument, endianness-dependent reinterpretation
       │                        ^ Parameter io is passed by reference, it requires an argument of type DINT but got LINT

    warning[E067]: Implicit downcast from 'LINT' to 'DINT'.
       ┌─ <internal>:23:24
       │
    23 │             func(io := l, out => d); // Larger argument, endianness-dependent reinterpretation
       │                        ^ Implicit downcast from 'LINT' to 'DINT'.

    error[E037]: Parameter out is passed by reference, it requires an argument of type DINT but got LINT
       ┌─ <internal>:24:34
       │
    24 │             func(io := d, out => l);
       │                                  ^ Parameter out is passed by reference, it requires an argument of type DINT but got LINT

    error[E037]: Parameter io is passed by reference, it requires an argument of type DINT but got REAL
       ┌─ <internal>:25:24
       │
    25 │             func(io := r, out => d); // Equal size, reinterpreted bit pattern
       │                        ^ Parameter io is passed by reference, it requires an argument of type DINT but got REAL

    warning[E067]: Implicit downcast from 'REAL' to 'DINT'.
       ┌─ <internal>:25:24
       │
    25 │             func(io := r, out => d); // Equal size, reinterpreted bit pattern
       │                        ^ Implicit downcast from 'REAL' to 'DINT'.
    ");
}

#[test]
fn validate_by_ref_argument_must_not_be_constant() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION func : DINT
            VAR_INPUT
                byVal : DINT;
                refIn : REFERENCE TO DINT;
            END_VAR

            VAR_IN_OUT
                io : DINT;
            END_VAR

            VAR_OUTPUT
                out : DINT;
            END_VAR
        END_FUNCTION

        FUNCTION reader : DINT
            VAR_INPUT {ref}
                efficientIn : DINT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR CONSTANT
                c : DINT := 1;
            END_VAR
            VAR
                x : DINT;
            END_VAR

            func(byVal := c, refIn := x, io := x, out => x); // Valid, by-val inputs accept constants
            reader(efficientIn := c);                        // Valid, {ref} is a read-only optimization
            func(byVal := x, refIn := c, io := x, out => x);
            func(byVal := x, refIn := x, io := c, out => x);
            func(byVal := x, refIn := x, io := x, out => c);
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @"
    error[E031]: Parameter refIn is passed by reference and needs a variable with write access, but 'main.c' is constant
       ┌─ <internal>:33:39
       │
    33 │             func(byVal := x, refIn := c, io := x, out => x);
       │                                       ^ Parameter refIn is passed by reference and needs a variable with write access, but 'main.c' is constant

    error[E031]: Parameter io is passed by reference and needs a variable with write access, but 'main.c' is constant
       ┌─ <internal>:34:48
       │
    34 │             func(byVal := x, refIn := x, io := c, out => x);
       │                                                ^ Parameter io is passed by reference and needs a variable with write access, but 'main.c' is constant

    error[E031]: Parameter out is passed by reference and needs a variable with write access, but 'main.c' is constant
       ┌─ <internal>:35:58
       │
    35 │             func(byVal := x, refIn := x, io := x, out => c);
       │                                                          ^ Parameter out is passed by reference and needs a variable with write access, but 'main.c' is constant
    ");
}

#[test]
fn validate_by_ref_argument_with_alias_and_subrange_types() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE MyInt : DINT; END_TYPE
        TYPE MyRange : INT(1..10); END_TYPE

        FUNCTION refFunc : DINT
            VAR_INPUT
                refDint : REFERENCE TO DINT;
                refInt : REFERENCE TO INT;
                refRange : REFERENCE TO MyRange;
            END_VAR
        END_FUNCTION

        FUNCTION inOutFunc : DINT
            VAR_IN_OUT
                io : DINT;
                ioInt : INT;
                ioRange : MyRange;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                d : DINT;
                i : INT;
                alias : MyInt;
                ranged : MyRange;
            END_VAR

            // Valid: aliases resolve to their target type, subranges share their
            // intrinsic type's representation (both directions)
            refFunc(refDint := alias, refInt := ranged, refRange := i);
            refFunc(refDint := d, refInt := i, refRange := ranged);
            inOutFunc(io := alias, ioInt := ranged, ioRange := i);

            // Different representations: MyRange is an INT, MyInt is a DINT
            refFunc(refDint := ranged, refInt := alias, refRange := d);
            inOutFunc(io := ranged, ioInt := alias, ioRange := ranged);
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @"
    error[E037]: Parameter refDint is passed by reference, it requires an argument of type DINT but got MyRange
       ┌─ <internal>:36:32
       │
    36 │             refFunc(refDint := ranged, refInt := alias, refRange := d);
       │                                ^^^^^^ Parameter refDint is passed by reference, it requires an argument of type DINT but got MyRange

    error[E037]: Parameter refInt is passed by reference, it requires an argument of type INT but got DINT
       ┌─ <internal>:36:50
       │
    36 │             refFunc(refDint := ranged, refInt := alias, refRange := d);
       │                                                  ^^^^^ Parameter refInt is passed by reference, it requires an argument of type INT but got DINT

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:36:50
       │
    36 │             refFunc(refDint := ranged, refInt := alias, refRange := d);
       │                                                  ^^^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E037]: Parameter refRange is passed by reference, it requires an argument of type MyRange but got DINT
       ┌─ <internal>:36:69
       │
    36 │             refFunc(refDint := ranged, refInt := alias, refRange := d);
       │                                                                     ^ Parameter refRange is passed by reference, it requires an argument of type MyRange but got DINT

    warning[E067]: Implicit downcast from 'DINT' to 'MyRange'.
       ┌─ <internal>:36:69
       │
    36 │             refFunc(refDint := ranged, refInt := alias, refRange := d);
       │                                                                     ^ Implicit downcast from 'DINT' to 'MyRange'.

    error[E037]: Parameter io is passed by reference, it requires an argument of type DINT but got MyRange
       ┌─ <internal>:37:29
       │
    37 │             inOutFunc(io := ranged, ioInt := alias, ioRange := ranged);
       │                             ^^^^^^ Parameter io is passed by reference, it requires an argument of type DINT but got MyRange

    error[E037]: Parameter ioInt is passed by reference, it requires an argument of type INT but got DINT
       ┌─ <internal>:37:46
       │
    37 │             inOutFunc(io := ranged, ioInt := alias, ioRange := ranged);
       │                                              ^^^^^ Parameter ioInt is passed by reference, it requires an argument of type INT but got DINT

    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:37:46
       │
    37 │             inOutFunc(io := ranged, ioInt := alias, ioRange := ranged);
       │                                              ^^^^^ Implicit downcast from 'DINT' to 'INT'.
    ");
}

#[test]
fn validate_by_ref_argument_type_check_skips_builtins() {
    // LOWER_BOUND and UPPER_BOUND declare a generic VAR_IN_OUT parameter; builtins bring
    // their own validation and must not be checked against their placeholder types.
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION func : DINT
            VAR_IN_OUT
                arr : ARRAY[*] OF INT;
            END_VAR
            VAR
                i : INT;
                d : DINT;
            END_VAR

            func := LOWER_BOUND(arr, 1) + UPPER_BOUND(arr, 1);
            func := MUX(i, d, d, d);
            func := SEL(FALSE, d, d);
        END_FUNCTION
        "#,
    );

    assert_snapshot!(&diagnostics, @"");
}

#[test]
fn validate_method_call_requires_reference_to_input() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK fb_t
            VAR_INPUT
                refFbIn : REFERENCE TO DINT;
            END_VAR

            METHOD m
                VAR_INPUT
                    refIn : REFERENCE TO DINT;
                    plain : DINT;
                END_VAR
            END_METHOD
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                fb : fb_t;
                x : DINT;
            END_VAR

            fb.m(refIn := x);             // Valid, `plain` stays optional
            fb.m(refIn := x, plain := 1); // Valid
            fb.m(plain := 1);
            fb.m();

            // The binding of a stateful POU input persists in the instance, it stays optional
            fb(refFbIn := x); // Valid
            fb();             // Valid
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @"
    error[E030]: Argument `refIn` is missing
       ┌─ <internal>:23:13
       │
    23 │             fb.m(plain := 1);
       │             ^^^^ Argument `refIn` is missing

    error[E030]: Argument `refIn` is missing
       ┌─ <internal>:24:13
       │
    24 │             fb.m();
       │             ^^^^ Argument `refIn` is missing
    ");
}

#[test]
fn exlicit_param_unknown_reference() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK func
            VAR_INPUT
                byValInput : INT;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                fb: func;
            END_VAR

            fb(unknown := 2);
            fb(byVALInput := 2); //different case but valid
            fb(byValInput := 2); //valid

        END_PROGRAM
        ",
    );
    assert_snapshot!(diagnostics)
}

#[test]
fn exlicit_param_different_casing() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK func
            VAR_INPUT
                IN : INT;
                IN2 : INT;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                fb: func;
            END_VAR

            fb(in := 2);
            fb(in := 2, IN2 := 3);
            fb(IN := 2, in2 := 3);
            fb(in := 2, in2 := 3);
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics)
}

#[test]
fn implicit_param_downcast_in_function_call() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM main
        VAR
            var1_lint, var2_lint : LINT;
            var_lreal            : LREAL;
            var_lword            : LWORD;
            // trying to implicitly cast arrays gives an invalid assignment error, it shouldn't also give a downcast warning
            var_in_out_wstr       : WSTRING;
            var_arr              : ARRAY[1..3] OF LINT;
        END_VAR
            foo(
                var1_lint, // downcast
                var_lword, // downcast
                var_lreal, // downcast
                INT#var1_lint, // downcast
                var2_lint, // downcast
                var_in_out_wstr, // invalid
                var1_lint // downcast
            );
        END_PROGRAM

        FUNCTION foo : DINT
        VAR_INPUT {ref}
            in_ref_int      : INT;
            in_ref_dword    : DWORD;
        END_VAR
        VAR_INPUT
            in_real         : REAL;
            in_sint         : SINT;
        END_VAR
        VAR_IN_OUT
            in_out          : INT;
            in_out_str      : STRING;
        END_VAR
        VAR_OUTPUT
            out_var         : DINT;
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn function_block_implicit_downcast() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM main
        VAR
            fb: fb_t;
            var1_lint, var2_lint : LINT;
            var_real             : REAL;
            var_lword            : LWORD;
            var_wstr             : WSTRING;
        END_VAR
            fb(
                var1_lint, // downcast
                var_lword, // downcast
                var_real, // ok
                INT#var1_lint, // downcast
                var2_lint, // downcast
                var_wstr, // invalid
                var1_lint // downcast
            );
        END_PROGRAM

        FUNCTION_BLOCK fb_t
        VAR_INPUT {ref}
            in_ref_int      : INT;
            in_ref_dword    : DWORD;
        END_VAR
        VAR_INPUT
            in_real         : LREAL;
            in_sint         : SINT;
        END_VAR
        VAR_IN_OUT
            in_out          : INT;
            in_out_arr      : STRING;
        END_VAR
        VAR_OUTPUT
            out_var         : DINT;
        END_VAR
        END_FUNCTION_BLOCK
    "#,
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn program_implicit_downcast() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM main
        VAR
            var1_lint, var2_lint : LINT;
            var_real             : REAL;
            var_lword            : LWORD;
            var_wstr             : WSTRING;
        END_VAR
            prog(
                var1_lint, // downcast
                var_lword, // downcast
                var_real, // ok
                INT#var1_lint, // downcast
                var2_lint, // downcast
                var_wstr, // invalid
                var1_lint // downcast
            );
        END_PROGRAM

        PROGRAM prog
        VAR_INPUT {ref}
            in_ref_int      : INT;
            in_ref_dword    : DWORD;
        END_VAR
        VAR_INPUT
            in_real         : LREAL;
            in_sint         : SINT;
        END_VAR
        VAR_IN_OUT
            in_out          : INT;
            in_out_arr      : STRING;
        END_VAR
        VAR_OUTPUT
            out_var         : DINT;
        END_VAR
        END_PROGRAM
    "#,
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn action_implicit_downcast() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM main
        VAR
            var_lint : LINT;
            var_wstr : WSTRING;
            var_arr  : ARRAY[1..3] OF LINT;
            fb       : fb_t;
        END_VAR
            fb.foo(var_lint, var_wstr); // downcast, invalid
            prog.bar(var_lint, var_arr); // downcast, invalid
        END_PROGRAM

        FUNCTION_BLOCK fb_t
        VAR_INPUT
            in1 : DINT;
            in2 : STRING;
        END_VAR
        END_FUNCTION_BLOCK

        ACTIONS fb_t
        ACTION foo
        END_ACTION
        END_ACTIONS

        PROGRAM prog
        VAR_INPUT
            in1 : INT;
            in2 : STRING;
        END_VAR
        END_PROGRAM

        ACTIONS prog
        ACTION bar
        END_ACTION
        END_ACTIONS
    "#,
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn method_implicit_downcast() {
    let diagnostics = parse_and_validate_buffered(
        r#"
    PROGRAM main
    VAR
        cl : MyClass;
        var_lint : LINT;
        var_arr : ARRAY[1..3] OF DINT;
    END_VAR
        cl.testMethod(var_lint, var_arr, ADR(var_arr)); // downcast, invalid, ok
    END_PROGRAM

    CLASS MyClass
    VAR
        x, y : DINT;
    END_VAR

    METHOD testMethod
    VAR_INPUT
        val : INT;
        arr : ARRAY[1..3] OF SINT;
        ref : REF_TO ARRAY[1..3] OF DINT;
    END_VAR
    END_METHOD
    END_CLASS
    "#,
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn validate_array_elements_passed_to_functions_by_ref() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION func : DINT
            VAR_IN_OUT
                byRefInOut : INT;
            END_VAR

            VAR_OUTPUT
                byRefOutput : INT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                x : ARRAY[0..1] OF INT;
            END_VAR

            func(x, x);                                    // Invalid because we pass a whole array
            func(x[0], x[1]);                              // Valid because we pass a variable by array access
            func(byRefInOut := x[0], byRefOutput => x[1]); // Valid because we pass a variable by array access
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn validate_arrays_passed_to_functions() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION func : DINT
            VAR_INPUT
                arr_dint  : ARRAY[0..1] OF DINT;
            END_VAR
        END_FUNCTION

        PROGRAM main
            VAR
                arr_sint   : ARRAY[0..1] OF   SINT;
                arr_int    : ARRAY[0..1] OF    INT;
                arr_dint   : ARRAY[0..1] OF   DINT;
                arr_lint   : ARRAY[0..1] OF   LINT;
                arr_real   : ARRAY[0..1] OF   REAL;
                arr_lreal  : ARRAY[0..1] OF  LREAL;

                arr_dint_1_2            : ARRAY[1..2]       OF DINT;
                arr_dint_3_4            : ARRAY[3..4]       OF DINT;
                arr_dint_1_10           : ARRAY[1..10]      OF DINT;
                arr_dint_10_100         : ARRAY[10..100]    OF DINT;

                arr_dint_2d : ARRAY[0..1] OF ARRAY[0..1] OF DINT;
            END_VAR

            // Check if datatypes are correctly checked; only `arr_dint` should work
            func(arr_sint);
            func(arr_int);
            func(arr_dint);
            func(arr_lint);
            func(arr_real);
            func(arr_lreal);

            // Check if dimensions are correctly checked
            func(arr_dint_1_2); // Should work (but why would you write this)
            func(arr_dint_3_4); // ^
            func(arr_dint_1_10);
            func(arr_dint_10_100);

            // Check if 2D arrays are correctly checked
            func(arr_dint_2d);
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn assigning_to_rvalue() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION func : DINT
        VAR_INPUT
            x : INT;
        END_VAR
        END_FUNCTION

        PROGRAM main
        VAR
            i : INT;
        END_VAR
            1 := 1;
            1 := i;
            func(1 := 1);
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn assigning_to_qualified_references_allowed() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM prg
        VAR_INPUT
            x : INT;
        END_VAR
        END_PROGRAM

        PROGRAM main
            prg.x := 1;
        END_PROGRAM
        "#,
    );

    assert!(diagnostics.is_empty());
}

#[test]
fn assigning_to_rvalue_allowed_for_directaccess() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM main
        VAR
            x : INT;
        END_VAR
            x.%X1 := 1;
            x.%B1 := 1;
            x.1 := 1;
        END_PROGRAM
        "#,
    );

    assert!(diagnostics.is_empty());
}

#[test]
fn allowed_assignable_types() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM main
        VAR
            v : INT;
            x : ARRAY[0..1] OF INT;
            y : REF_TO INT;
            z : REF_TO ARRAY[0..1] OF INT;
        END_VAR
            v := 0;
            x[0] := 1;
            y^ := 2;
            y^.1 := 1;
            z^[0] := 4;
            z^[1].1 := 1;
        END_PROGRAM
        "#,
    );

    assert!(diagnostics.is_empty());
}

#[test]
fn assignment_of_incompatible_types_is_reported() {
    let diagnostics = parse_and_validate_buffered(
        r#"
    PROGRAM prog
    VAR
        dint_ : DINT;
        string_ : STRING := 'Hello, world!';
        array_ : ARRAY[0..3] OF LWORD;
    END_VAR
        string_ := dint_;           // invalid
        string_ := array_;          // invalid
        dint_ := string_;           // invalid
        array_ := string_;          // invalid
    END_PROGRAM
    "#,
    );
    assert_snapshot!(diagnostics);
}

#[test]
fn passing_compatible_numeric_types_to_functions_is_allowed() {
    let diagnostics = parse_and_validate_buffered(
        r#"
    PROGRAM prog
    VAR
        dint_ : DINT;
        lreal_ : LREAL;
    END_VAR
        foo(dint_);
        bar(lreal_);
    END_PROGRAM

    FUNCTION foo : DINT
    VAR_INPUT r : REAL; END_VAR
    END_FUNCTION

    FUNCTION bar : DINT
    VAR_INPUT i : LINT; END_VAR
    END_FUNCTION
    "#,
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn bit_access_with_incorrect_operator_causes_warning() {
    let diagnostics = parse_and_validate_buffered(
        "PROGRAM mainProg
        VAR_INPUT
            Input : STRUCT1;
        END_VAR
        VAR
            access : STRUCT2;
        END_VAR
        VAR_OUTPUT
            Output : STRUCT1;
        END_VAR
            Output.var1.%Wn1.%Bn1.%Xn1 := Input.var1; // OK
            Output.var1.n1             := Input.var1; // bitaccess without %X -> Warning
        END_PROGRAM

        TYPE STRUCT1 :
        STRUCT
            var1 : DWORD;
        END_STRUCT
        END_TYPE

        TYPE ENUM1 :
        (
            n1 := 1,
            n2 := 2
        );
        END_TYPE

        TYPE STRUCT2 :
        STRUCT
            var1 : BOOL;
        END_STRUCT
        END_TYPE",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn invalid_cast_statement_causes_error() {
    let diagnostics = parse_and_validate_buffered(
        "PROGRAM mainProg
            VAR_INPUT
                s : STRUCT1;
                i : INT;
            END_VAR

                i := INT#s.var1; // illegal, var1 cannot be found in INT
                i := INT#i;      // ok
                i := INT#4;      // ok
        END_PROGRAM

        TYPE STRUCT1 :
        STRUCT
            var1 : DWORD;
        END_STRUCT
        END_TYPE
       ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn if_statement_triggers_error_if_condition_is_not_boolean() {
    let diagnostic = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                x : BOOL;
                y : DINT;
                z : STRING;
            END_VAR

            IF      y THEN // Returns a warning, because we're dealing with an integer
            ELSIF   z THEN // Returns an error, because we're dealing with neither integers nor booleans

            // These are OK
            ELSIF   0 THEN
            ELSIF   1 THEN
            ELSIF   x               THEN
            ELSIF   (0 < 1)         THEN
            ELSIF   (y < 0)         THEN
            ELSIF   ((1 = 2) = 3)   THEN
            END_IF
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostic, @r"
    warning[E096]: Expected a boolean, got `DINT`, consider adding an `=` or `<>` operator for better clarity
      ┌─ <internal>:9:21
      │
    9 │             IF      y THEN // Returns a warning, because we're dealing with an integer
      │                     ^ Expected a boolean, got `DINT`, consider adding an `=` or `<>` operator for better clarity

    error[E094]: Expected a boolean, got `STRING`
       ┌─ <internal>:10:21
       │
    10 │             ELSIF   z THEN // Returns an error, because we're dealing with neither integers nor booleans
       │                     ^ Expected a boolean, got `STRING`
    ");
}

#[test]
fn if_condition_with_constant_zero_or_one_still_validates_references() {
    let diagnostic = parse_and_validate_buffered(
        "
        PROGRAM p
            VAR CONSTANT
                hidden : DINT := 1;
            END_VAR
        END_PROGRAM

        FUNCTION_BLOCK fb
            VAR CONSTANT
                k : DINT := 0;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                f : fb;
            END_VAR
            VAR CONSTANT
                hidden : DINT := 1;
            END_VAR

            // Each is a constant 0 or 1, so no boolean warning, but each is a private member
            IF      p.hidden THEN
            ELSIF   f.k THEN
            END_IF
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostic, @"
    warning[E049]: Illegal access to private member p.hidden
       ┌─ <internal>:23:23
       │
    23 │             IF      p.hidden THEN
       │                       ^^^^^^ Illegal access to private member p.hidden

    warning[E049]: Illegal access to private member fb.k
       ┌─ <internal>:24:23
       │
    24 │             ELSIF   f.k THEN
       │                       ^ Illegal access to private member fb.k
    ");
}

#[test]
fn unary_not_on_aggregate_operand_is_rejected() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE PI_T_mainTask_bToggle1 : STRUCT
            out : BOOL;
        END_STRUCT
        END_TYPE

        TYPE PI_T_mainTask : STRUCT
            bToggle1 AT %QX1.2.3.4 : PI_T_mainTask_bToggle1;
        END_STRUCT
        END_TYPE

        VAR_GLOBAL
            mainTask_pi : PI_T_mainTask;
        END_VAR

        PROGRAM mainProg
        VAR
            cycleCnt : UDINT := 1;
        END_VAR

        cycleCnt := cycleCnt + 1;
        mainTask_pi.bToggle1 := NOT mainTask_pi.bToggle1;
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics, @"
    error[E151]: Unary `NOT` requires a bit or integer operand, got `PI_T_mainTask_bToggle1`
       ┌─ <internal>:22:33
       │
    22 │         mainTask_pi.bToggle1 := NOT mainTask_pi.bToggle1;
       │                                 ^^^^^^^^^^^^^^^^^^^^^^^^ Unary `NOT` requires a bit or integer operand, got `PI_T_mainTask_bToggle1`
    ");
}

#[test]
fn unary_not_on_qualified_addressed_leaf_is_allowed() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE PI_T_mainTask_bToggle1 : STRUCT
            out : BOOL;
        END_STRUCT
        END_TYPE

        TYPE PI_T_mainTask : STRUCT
            bToggle1 AT %QX1.2.3.4 : PI_T_mainTask_bToggle1;
        END_STRUCT
        END_TYPE

        VAR_GLOBAL
            mainTask_pi : PI_T_mainTask;
        END_VAR

        PROGRAM mainProg
            mainTask_pi.bToggle1.out := NOT mainTask_pi.bToggle1.out;
        END_PROGRAM
        ",
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn unary_not_on_integer_operand_is_allowed() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM mainProg
        VAR
            input  : UINT;
            output : UINT;
        END_VAR

            output := NOT input;
        END_PROGRAM
        ",
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn action_calls_without_parentheses() {
    // Given a POU with defined actions,
    // when trying to call them without parentheses
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK fb1
            FOO;
            BAR;
        END_FUNCTION_BLOCK

        ACTIONS
            ACTION FOO
            END_ACTION

            ACTION BAR
            END_ACTION
        END_ACTIONS
        ",
    );

    // we expect a validation error for each "call"-statement
    assert_snapshot!(diagnostics, @r"
    error[E095]: A reference to fb1.FOO exists, but it is an ACTION. If you meant to call it, add `()` to the statement: `fb1.FOO()`
      ┌─ <internal>:3:13
      │
    3 │             FOO;
      │             ^^^ A reference to fb1.FOO exists, but it is an ACTION. If you meant to call it, add `()` to the statement: `fb1.FOO()`

    error[E095]: A reference to fb1.BAR exists, but it is an ACTION. If you meant to call it, add `()` to the statement: `fb1.BAR()`
      ┌─ <internal>:4:13
      │
    4 │             BAR;
      │             ^^^ A reference to fb1.BAR exists, but it is an ACTION. If you meant to call it, add `()` to the statement: `fb1.BAR()`
    ");
}

#[test]
fn action_as_reference_does_not_cause_parentheses_diagnostic() {
    // Given a POU with defined actions,
    // when getting the address of a qualified action reference
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM prog
        VAR
            fb : fb1;
            address: LWORD;
        END_VAR
            address := ADR(fb1.FOO);
        END_PROGRAM

        FUNCTION_BLOCK fb1
        END_FUNCTION_BLOCK

        ACTIONS
            ACTION FOO
            END_ACTION
        END_ACTIONS
        ",
    );

    // we expect no missing parentheses diagnostic
    assert!(diagnostics.is_empty());
}

#[test]
fn action_assignment_attempt_does_not_report_missing_parentheses() {
    // Given a qualified action reference,
    // when trying to assign it to a variable
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM prog
        VAR
            fb : fb1;
            address: LWORD;
        END_VAR
            address := fb1.FOO;
        END_PROGRAM

        FUNCTION_BLOCK fb1
        END_FUNCTION_BLOCK

        ACTIONS
            ACTION FOO
            END_ACTION
        END_ACTIONS
        ",
    );

    // we expect no missing parentheses diagnostic
    assert_snapshot!(diagnostics, @r"
    error[E095]: A reference to fb1.FOO exists, but it is an ACTION. If you meant to call it, add `()` to the statement: `fb1.FOO()`
      ┌─ <internal>:7:28
      │
    7 │             address := fb1.FOO;
      │                            ^^^ A reference to fb1.FOO exists, but it is an ACTION. If you meant to call it, add `()` to the statement: `fb1.FOO()`

    error[E037]: Invalid assignment: cannot assign 'FOO' to 'LWORD'
      ┌─ <internal>:7:13
      │
    7 │             address := fb1.FOO;
      │             ^^^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'FOO' to 'LWORD'
    ");
}

#[test]
fn incorrect_argument_count_stateless_pous() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
            fn_with_one_parameter();
            fn_with_one_parameter(1, 2);

            fn_with_two_parameters(1);
            fn_with_two_parameters(1, 2, 3);

            fn_with_one_variadic_parameter();
            fn_with_one_variadic_parameter(1);
            fn_with_one_variadic_parameter(1, 2);
            fn_with_one_variadic_parameter(1, 2, 3);
        END_FUNCTION

        FUNCTION fn_with_one_parameter
            VAR_INPUT
                in_one : DINT;
            END_VAR
        END_FUNCTION

        FUNCTION fn_with_two_parameters
            VAR_INPUT
                in_one : DINT;
            END_VAR

            VAR_OUTPUT
                out_two : DINT;
            END_VAR
        END_FUNCTION

        FUNCTION fn_with_one_variadic_parameter
            VAR_INPUT
                vararg: DINT...;
            END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E032]: this POU takes 1 argument but 0 arguments were supplied
      ┌─ <internal>:3:13
      │
    3 │             fn_with_one_parameter();
      │             ^^^^^^^^^^^^^^^^^^^^^ this POU takes 1 argument but 0 arguments were supplied

    error[E032]: this POU takes 1 argument but 2 arguments were supplied
      ┌─ <internal>:4:13
      │
    4 │             fn_with_one_parameter(1, 2);
      │             ^^^^^^^^^^^^^^^^^^^^^ this POU takes 1 argument but 2 arguments were supplied

    error[E032]: this POU takes 2 arguments but 1 argument was supplied
      ┌─ <internal>:6:13
      │
    6 │             fn_with_two_parameters(1);
      │             ^^^^^^^^^^^^^^^^^^^^^^ this POU takes 2 arguments but 1 argument was supplied

    error[E032]: this POU takes 2 arguments but 3 arguments were supplied
      ┌─ <internal>:7:13
      │
    7 │             fn_with_two_parameters(1, 2, 3);
      │             ^^^^^^^^^^^^^^^^^^^^^^ this POU takes 2 arguments but 3 arguments were supplied

    error[E031]: Expected a reference for parameter out_two because their type is Output
      ┌─ <internal>:7:39
      │
    7 │             fn_with_two_parameters(1, 2, 3);
      │                                       ^ Expected a reference for parameter out_two because their type is Output
    ");
}

#[test]
fn incorrect_argument_count_stateless_pous_optional_params() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
            fn_with_one_parameter(); //allowed
            fn_with_one_parameter(1); //allowed
            fn_with_one_parameter(1, 2); //not allowed

            fn_with_two_parameters(1); // allowed
            fn_with_two_parameters(1, 2); // allowed
            fn_with_two_parameters(1, 2, 3); // not allowed
            fn_with_two_parameters_default_first(); // not allowed
            fn_with_two_parameters_default_first(1); // not allowed
            fn_with_two_parameters_default_first(1,2); // allowed
            fn_with_two_parameters_default_first(1,2,3); // not allowed

            fn_with_one_variadic_parameter();
            fn_with_one_variadic_parameter(1);
            fn_with_one_variadic_parameter(1, 2);
            fn_with_one_variadic_parameter(1, 2, 3);
        END_FUNCTION

        FUNCTION fn_with_one_parameter
            VAR_INPUT
                in_one : DINT := 0;
            END_VAR
        END_FUNCTION

        FUNCTION fn_with_two_parameters
            VAR_INPUT
                in_one : DINT;
                in_two : DINT := 0;
            END_VAR
        END_FUNCTION

        FUNCTION fn_with_two_parameters_default_first
            VAR_INPUT
                in_one : DINT := 0;
                in_two : DINT;
            END_VAR
        END_FUNCTION

        FUNCTION fn_with_one_variadic_parameter
            VAR_INPUT
                vararg: DINT...;
            END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E032]: this POU takes 1 argument but 2 arguments were supplied
      ┌─ <internal>:5:13
      │
    5 │             fn_with_one_parameter(1, 2); //not allowed
      │             ^^^^^^^^^^^^^^^^^^^^^ this POU takes 1 argument but 2 arguments were supplied

    error[E032]: this POU takes 2 arguments but 3 arguments were supplied
      ┌─ <internal>:9:13
      │
    9 │             fn_with_two_parameters(1, 2, 3); // not allowed
      │             ^^^^^^^^^^^^^^^^^^^^^^ this POU takes 2 arguments but 3 arguments were supplied

    error[E032]: this POU takes 2 arguments but 0 arguments were supplied
       ┌─ <internal>:10:13
       │
    10 │             fn_with_two_parameters_default_first(); // not allowed
       │             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ this POU takes 2 arguments but 0 arguments were supplied

    error[E032]: this POU takes 2 arguments but 1 argument was supplied
       ┌─ <internal>:11:13
       │
    11 │             fn_with_two_parameters_default_first(1); // not allowed
       │             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ this POU takes 2 arguments but 1 argument was supplied

    error[E032]: this POU takes 2 arguments but 3 arguments were supplied
       ┌─ <internal>:13:13
       │
    13 │             fn_with_two_parameters_default_first(1,2,3); // not allowed
       │             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ this POU takes 2 arguments but 3 arguments were supplied
    ");
}

#[test]
fn incorrect_argument_count_stateful_pous() {
    let source = r"
        FUNCTION main : DINT
            VAR
                one_instance : fn_with_one_parameter;
                two_instance : fn_with_two_parameters;
            END_VAR

            one_instance();
            one_instance(1, 2);

            two_instance(1);
            two_instance(1, 2, 3);
        END_FUNCTION

        <REPLACE_ME> fn_with_one_parameter
            VAR_INPUT
                in_one : DINT;
            END_VAR
        END_<REPLACE_ME>

        <REPLACE_ME> fn_with_two_parameters
            VAR_INPUT
                in_one : DINT;
            END_VAR

            VAR_OUTPUT
                out_two : DINT;
            END_VAR
        END_<REPLACE_ME>

    ";

    let diagnostics = parse_and_validate_buffered(&source.replace("<REPLACE_ME>", "FUNCTION_BLOCK"));
    assert_snapshot!(diagnostics, @r"
    error[E032]: this POU takes 1 argument but 2 arguments were supplied
      ┌─ <internal>:9:13
      │
    9 │             one_instance(1, 2);
      │             ^^^^^^^^^^^^ this POU takes 1 argument but 2 arguments were supplied

    error[E032]: this POU takes 2 arguments but 3 arguments were supplied
       ┌─ <internal>:12:13
       │
    12 │             two_instance(1, 2, 3);
       │             ^^^^^^^^^^^^ this POU takes 2 arguments but 3 arguments were supplied

    error[E031]: Expected a reference for parameter out_two because their type is Output
       ┌─ <internal>:12:29
       │
    12 │             two_instance(1, 2, 3);
       │                             ^ Expected a reference for parameter out_two because their type is Output
    ");

    let diagnostics = parse_and_validate_buffered(&source.replace("<REPLACE_ME>", "PROGRAM"));
    assert_snapshot!(diagnostics, @r"
    error[E032]: this POU takes 1 argument but 2 arguments were supplied
      ┌─ <internal>:9:13
      │
    9 │             one_instance(1, 2);
      │             ^^^^^^^^^^^^ this POU takes 1 argument but 2 arguments were supplied

    error[E032]: this POU takes 2 arguments but 3 arguments were supplied
       ┌─ <internal>:12:13
       │
    12 │             two_instance(1, 2, 3);
       │             ^^^^^^^^^^^^ this POU takes 2 arguments but 3 arguments were supplied

    error[E031]: Expected a reference for parameter out_two because their type is Output
       ┌─ <internal>:12:29
       │
    12 │             two_instance(1, 2, 3);
       │                             ^ Expected a reference for parameter out_two because their type is Output
    ");
}

#[test]
fn binary_expressions_with_incompatible_types() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                var_int         : INT;
                var_dint        : DINT;
                var_real        : REAL;
                var_string      : STRING;
                var_array_tod   : ARRAY[1..5] OF TOD;
            END_VAR

            // Compatible Types
            var_int + var_dint + var_real;

            // Incompatible Types
            var_int + var_string;
            var_string + var_array_tod;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E162]: Implicit conversion from 'DINT' to 'REAL' may lose precision.
       ┌─ <internal>:12:13
       │
    12 │             var_int + var_dint + var_real;
       │             ^^^^^^^^^^^^^^^^^^ Implicit conversion from 'DINT' to 'REAL' may lose precision.

    error[E031]: Invalid expression, types INT and STRING are incompatible in the given context
       ┌─ <internal>:15:13
       │
    15 │             var_int + var_string;
       │             ^^^^^^^^^^^^^^^^^^^^ Invalid expression, types INT and STRING are incompatible in the given context

    error[E031]: Invalid expression, types STRING and ARRAY[1..5] OF TOD are incompatible in the given context
       ┌─ <internal>:16:13
       │
    16 │             var_string + var_array_tod;
       │             ^^^^^^^^^^^^^^^^^^^^^^^^^^ Invalid expression, types STRING and ARRAY[1..5] OF TOD are incompatible in the given context
    ");
}

#[test]
fn builtin_math_functions_with_incompatible_types() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                var_int         : INT;
                var_dint        : DINT;
                var_real        : REAL;
                var_string      : STRING;
                var_array_tod   : ARRAY[1..5] OF TOD;
            END_VAR

            // Incompatible Types
            ADD(var_int, var_string, var_array_tod);
            SUB(var_int, var_string);
            MUL(var_int, var_string);
            DIV(var_int, var_string);
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E156]: Operator `+` is not defined for `INT` and `STRING`
       ┌─ <internal>:12:17
       │
    12 │             ADD(var_int, var_string, var_array_tod);
       │                 ^^^^^^^^^^^^^^^^^^^ Operator `+` is not defined for `INT` and `STRING`

    error[E156]: Operator `-` is not defined for `INT` and `STRING`
       ┌─ <internal>:13:17
       │
    13 │             SUB(var_int, var_string);
       │                 ^^^^^^^^^^^^^^^^^^^ Operator `-` is not defined for `INT` and `STRING`

    error[E156]: Operator `*` is not defined for `INT` and `STRING`
       ┌─ <internal>:14:17
       │
    14 │             MUL(var_int, var_string);
       │                 ^^^^^^^^^^^^^^^^^^^ Operator `*` is not defined for `INT` and `STRING`

    error[E156]: Operator `/` is not defined for `INT` and `STRING`
       ┌─ <internal>:15:17
       │
    15 │             DIV(var_int, var_string);
       │                 ^^^^^^^^^^^^^^^^^^^ Operator `/` is not defined for `INT` and `STRING`
    ");
}

#[test]
fn builtin_math_functions_with_incompatible_literal_types() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            ADD(1, 'string');
            SUB(1, 'string');
            MUL(1, 'string');
            DIV(1, 'string');
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E156]: Operator `+` is not defined for `DINT` and `STRING`
      ┌─ <internal>:3:17
      │
    3 │             ADD(1, 'string');
      │                 ^^^^^^^^^^^ Operator `+` is not defined for `DINT` and `STRING`

    error[E156]: Operator `-` is not defined for `DINT` and `STRING`
      ┌─ <internal>:4:17
      │
    4 │             SUB(1, 'string');
      │                 ^^^^^^^^^^^ Operator `-` is not defined for `DINT` and `STRING`

    error[E156]: Operator `*` is not defined for `DINT` and `STRING`
      ┌─ <internal>:5:17
      │
    5 │             MUL(1, 'string');
      │                 ^^^^^^^^^^^ Operator `*` is not defined for `DINT` and `STRING`

    error[E156]: Operator `/` is not defined for `DINT` and `STRING`
      ┌─ <internal>:6:17
      │
    6 │             DIV(1, 'string');
      │                 ^^^^^^^^^^^ Operator `/` is not defined for `DINT` and `STRING`
    ");
}

#[test]
fn validate_property_call_with_braces() {
    let diagnostics = test_utils::parse_and_validate_buffered(
        "
        FUNCTION_BLOCK fb
        PROPERTY_GET foo: REF_TO DINT END_PROPERTY
        END_FUNCTION_BLOCK

        FUNCTION main
            VAR
                fb_instance : fb;
            END_VAR

            fb_instance.foo();
        END_FUNCTION
        ",
    );

    insta::assert_snapshot!(diagnostics, @r"
    error[E007]: Properties cannot be called like functions. Remove `()`
       ┌─ <internal>:11:13
       │
    11 │             fb_instance.foo();
       │             ^^^^^^^^^^^^^^^ Properties cannot be called like functions. Remove `()`
    ");
}

#[test]
fn unresolved_reference_in_array_access() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM mainProg
        VAR
            foo: ARRAY[0..1] OF DINT;
            val: DINT;
        END_VAR
            // OK
            foo[val];
            // unresolved reference
            foo[bar];
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E048]: Could not resolve reference to bar
       ┌─ <internal>:10:17
       │
    10 │             foo[bar];
       │                 ^^^ Could not resolve reference to bar
    ");
}

#[test]
fn unresolved_qualified_reference_in_array_access() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK fb
        VAR
            val: DINT;
        END_VAR
        END_FUNCTION_BLOCK
        PROGRAM mainProg
        VAR
            foo: ARRAY[0..1] OF DINT;
            instance: fb;
        END_VAR
            // OK
            foo[fb.val];
            // unresolved reference
            foo[fb.bar];
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @r"
    warning[E049]: Illegal access to private member fb.val
       ┌─ <internal>:13:20
       │
    13 │             foo[fb.val];
       │                    ^^^ Illegal access to private member fb.val

    error[E048]: Could not resolve reference to bar
       ┌─ <internal>:15:20
       │
    15 │             foo[fb.bar];
       │                    ^^^ Could not resolve reference to bar
    ");
}

#[test]
fn division_by_zero_literal_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                x : DINT;
                divX : DINT;
            END_VAR

            x := 5;
            divX := x / 0;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E123]: Division by Zero
      ┌─ <internal>:9:21
      │
    9 │             divX := x / 0;
      │                     ^^^^^ Division by Zero
    ");
}

#[test]
fn division_by_nested_zero_literal_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                x : DINT;
                divX : DINT;
            END_VAR

            x := 5;
            divX := x / (0);
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E123]: Division by Zero
      ┌─ <internal>:9:21
      │
    9 │             divX := x / (0);
      │                     ^^^^^^^ Division by Zero
    ");
}

#[test]
fn division_by_zero_constant_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            ConstantZero: DINT := 0;
        END_VAR

        FUNCTION main
            VAR
                x : DINT;
                divX : DINT;
            END_VAR

            x := 5;
            divX := x / ConstantZero;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E123]: Division by Zero
       ┌─ <internal>:13:21
       │
    13 │             divX := x / ConstantZero;
       │                     ^^^^^^^^^^^^^^^^ Division by Zero
    ");
}

#[test]
fn division_by_local_zero_constant_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                x : DINT;
                divX : DINT;
            END_VAR
            VAR CONSTANT
                ConstantZero: DINT := 0;
            END_VAR

            x := 5;
            divX := x / ConstantZero;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E123]: Division by Zero
       ┌─ <internal>:12:21
       │
    12 │             divX := x / ConstantZero;
       │                     ^^^^^^^^^^^^^^^^ Division by Zero
    ");
}

#[test]
fn modulo_by_zero_literal_or_constant_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                x : DINT;
                modX : DINT;
            END_VAR
            VAR CONSTANT
                ConstantZero: DINT := 0;
            END_VAR

            x := 5;
            modX := x MOD 0;
            modX := x MOD (0);
            modX := x MOD ConstantZero;
            modX := 0 MOD x; // a zero dividend is valid
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E123]: Division by Zero
       ┌─ <internal>:12:21
       │
    12 │             modX := x MOD 0;
       │                     ^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:13:21
       │
    13 │             modX := x MOD (0);
       │                     ^^^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:14:21
       │
    14 │             modX := x MOD ConstantZero;
       │                     ^^^^^^^^^^^^^^^^^^ Division by Zero
    ");
}

#[test]
fn modulo_by_zero_duration_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                t : TIME;
                lt : LTIME;
            END_VAR
            VAR CONSTANT
                ZeroTime : TIME := T#0s;
            END_VAR

            t := t MOD T#0s;
            lt := lt MOD LTIME#0ms;
            t := t MOD ZeroTime;
            t := t MOD T#1ms;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E123]: Division by Zero
       ┌─ <internal>:11:18
       │
    11 │             t := t MOD T#0s;
       │                  ^^^^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:12:19
       │
    12 │             lt := lt MOD LTIME#0ms;
       │                   ^^^^^^^^^^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:13:18
       │
    13 │             t := t MOD ZeroTime;
       │                  ^^^^^^^^^^^^^^ Division by Zero
    ");
}

#[test]
fn division_by_zero_in_struct_constant_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE Position:
            STRUCT
                x: DINT := 0;
                y: DINT := 5;
            END_STRUCT
        END_TYPE

        VAR_GLOBAL CONSTANT
            pos: Position;
        END_VAR

        FUNCTION main
            VAR
                x: DINT := 5;
            END_VAR

            x / pos.x;
            x / pos.y;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E123]: Division by Zero
       ┌─ <internal>:18:13
       │
    18 │             x / pos.x;
       │             ^^^^^^^^^ Division by Zero
    ");
}

#[test]
fn division_by_zero_variable_must_not_result_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main
            VAR
                x : DINT := 5;
                y : DINT := 0;
                divX : DINT;
            END_VAR

            y := 5;

            divX := x / y;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn builtin_division_by_zero_results_in_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        {external} FUNCTION DIV_TIME__LINT : TIME VAR_INPUT IN1 : TIME; IN2 : LINT; END_VAR END_FUNCTION

        VAR_GLOBAL CONSTANT
            ConstantZero : DINT := 0;
        END_VAR

        FUNCTION main
            VAR
                x : DINT;
                t : TIME;
            END_VAR

            x := DIV(x, 0);
            x := DIV(IN2 := ConstantZero, IN1 := x);
            t := DIV(t, (0));
            x := DIV(x, x);
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E123]: Division by Zero
       ┌─ <internal>:14:22
       │
    14 │             x := DIV(x, 0);
       │                      ^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:15:22
       │
    15 │             x := DIV(IN2 := ConstantZero, IN1 := x);
       │                      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Division by Zero

    error[E123]: Division by Zero
       ┌─ <internal>:16:22
       │
    16 │             t := DIV(t, (0));
       │                      ^^^^^^ Division by Zero
    ");
}

#[test]
fn function_call_with_variadics_should_not_produce_downcast_warnings() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE LogLevel :
        (
            LOG_LEVEL_INFO := 0,
        );
        END_TYPE

        FUNCTION Log_Print : ErrorCode
        VAR_INPUT
            Priority : LogLevel;
            Format : STRING[1023];
            Args : ...;
        END_VAR
            // Do nothing
        END_FUNCTION

        FUNCTION main
            VAR
                x : UDINT := 21;
                y : LREAL := 42;
            END_VAR

            Log_Print(LOG_LEVEL_INFO, 'X(%u): Y = %f', x, y);
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn and_then_with_non_bool_operands_is_an_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM main
        VAR
            a : DINT;
            b : DINT;
            c : DINT;
        END_VAR
            c := a AND_THEN b;
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E133]: `AND_THEN` requires boolean operands, use `AND` for bitwise operations on non-boolean types
      ┌─ <internal>:8:18
      │
    8 │             c := a AND_THEN b;
      │                  ^^^^^^^^^^^^ `AND_THEN` requires boolean operands, use `AND` for bitwise operations on non-boolean types
    ");
}

#[test]
fn or_else_with_non_bool_operands_is_an_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM main
        VAR
            a : DINT;
            b : DINT;
            c : DINT;
        END_VAR
            c := a OR_ELSE b;
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E133]: `OR_ELSE` requires boolean operands, use `OR` for bitwise operations on non-boolean types
      ┌─ <internal>:8:18
      │
    8 │             c := a OR_ELSE b;
      │                  ^^^^^^^^^^^ `OR_ELSE` requires boolean operands, use `OR` for bitwise operations on non-boolean types
    ");
}

#[test]
fn and_then_with_bool_operands_is_ok() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM main
        VAR
            a : BOOL;
            b : BOOL;
            c : BOOL;
        END_VAR
            c := a AND_THEN b;
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn or_else_with_bool_operands_is_ok() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM main
        VAR
            a : BOOL;
            b : BOOL;
            c : BOOL;
        END_VAR
            c := a OR_ELSE b;
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn by_reference_variable_of_alias_type_is_used_like_its_base_type() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE Text : STRING[10]; END_TYPE
        TYPE TextAlias : Text; END_TYPE
        TYPE IntRef : REF_TO INT; END_TYPE
        TYPE IntRefAlias : IntRef; END_TYPE
        TYPE IntAlias : INT; END_TYPE
        TYPE IntDoubleAlias : IntAlias; END_TYPE
        TYPE Numbers : ARRAY[1..2] OF INT; END_TYPE
        TYPE NumbersAlias : Numbers; END_TYPE
        TYPE NumbersDoubleAlias : NumbersAlias; END_TYPE
        TYPE CounterAlias : Counter; END_TYPE

        FUNCTION_BLOCK Counter
        VAR
            value : INT;
        END_VAR
            METHOD increment
                value := value + 1;
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION func
        VAR_IN_OUT
            text : TextAlias;
            int_ref : IntRefAlias;
            int : IntDoubleAlias;
            numbers : NumbersDoubleAlias;
            counter : CounterAlias;
        END_VAR
            text := 'hello';
            int_ref^ := 1;
            int.%X0 := TRUE;
            numbers[1] := 1;
            counter.increment();
            counter();
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn plain_call_that_resolves_to_a_builtin_function_instead_of_a_method_is_reported() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK Calculator
            METHOD add: DINT
                VAR_INPUT
                    in1, in2: DINT;
                END_VAR
            END_METHOD

            METHOD run: DINT
                run := add(10, 20);
            END_METHOD
        END_FUNCTION_BLOCK
        ",
    );

    assert_snapshot!(diagnostics, @r"
    warning[E167]: `add` is ambiguous. It is defined as `Calculator.add` and as the built-in function `ADD`. Use `THIS^.add` to call the member
       ┌─ <internal>:10:24
       │
     3 │             METHOD add: DINT
       │                    --- see also
       ·
    10 │                 run := add(10, 20);
       │                        ^^^ `add` is ambiguous. It is defined as `Calculator.add` and as the built-in function `ADD`. Use `THIS^.add` to call the member
    ");
}

#[test]
fn plain_call_that_hides_an_instance_of_a_method_names_no_other_spelling() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION scale: DINT
        END_FUNCTION

        FUNCTION_BLOCK Scaler
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK Machine
            METHOD run
                VAR
                    scale: Scaler;
                END_VAR

                scale();
            END_METHOD
        END_FUNCTION_BLOCK
        ",
    );

    assert_snapshot!(diagnostics, @r"
    warning[E167]: `scale` is ambiguous. It is defined as `Machine.run.scale` and as the function `scale`
       ┌─ <internal>:14:17
       │
     2 │         FUNCTION scale: DINT
       │                  ----- see also
       ·
    11 │                     scale: Scaler;
       │                     ----- see also
       ·
    14 │                 scale();
       │                 ^^^^^ `scale` is ambiguous. It is defined as `Machine.run.scale` and as the function `scale`
    ");
}

#[test]
fn qualified_call_of_a_method_named_like_a_builtin_function_is_not_reported() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK Calculator
            METHOD add: DINT
                VAR_INPUT
                    in1, in2: DINT;
                END_VAR
            END_METHOD

            METHOD run: DINT
                run := THIS^.add(10, 20);
            END_METHOD
        END_FUNCTION_BLOCK
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn method_named_like_a_builtin_function_takes_the_arguments_of_the_method() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK Counter
            METHOD add: DINT
                VAR_INPUT
                    in: DINT;
                END_VAR
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION main: DINT
            VAR
                counter: Counter;
            END_VAR

            main := counter.add(10);
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn call_of_a_function_named_like_a_variable_that_is_not_callable_is_not_reported() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION scale: DINT
        END_FUNCTION

        FUNCTION main: DINT
            VAR
                scale: DINT;
            END_VAR

            scale();
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn recursive_call_of_a_function_that_returns_a_function_block_is_not_reported() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK Counter
        END_FUNCTION_BLOCK

        FUNCTION make: Counter
            make();
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"");
}
