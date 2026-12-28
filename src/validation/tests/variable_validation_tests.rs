use crate::validation::test_utils::parse_and_validate_buffered;
use insta::assert_snapshot;

#[test]
fn uninitialized_constants_fall_back_to_the_default() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL
            gX : INT;
            gXi : INT := 7;
        END_VAR

        VAR_GLOBAL CONSTANT
            cgX : INT;
            cgXi : INT := 7;
        END_VAR

        PROGRAM prg
            VAR
                x : INT;
                xi : INT := 7;
            END_VAR

            VAR CONSTANT
                cx : INT;
                cxi : INT := 7;
            END_VAR
        END_PROGRAM
       ",
    );

    assert!(diagnostics.is_empty());
}

#[test]
fn uninitialized_derived_array_constants_do_not_report_array_literal_syntax_errors() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE internArraySint : ARRAY [1..3] OF SINT := [1,2,3]; END_TYPE

        VAR_GLOBAL CONSTANT
            gVargDerivedArray : internArraySint;
        END_VAR
       ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn uninitialized_array_constants_without_type_default_report_e033() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE internArraySint : ARRAY [1..3] OF SINT; END_TYPE

        VAR_GLOBAL CONSTANT
            gVargDerivedArray : internArraySint;
        END_VAR
       ",
    );

    assert_snapshot!(&diagnostics, @r"
    error[E033]: Unresolved constant `gVargDerivedArray` variable: no explicit initializer and no default value could be resolved
      ┌─ <internal>:5:13
      │
    5 │             gVargDerivedArray : internArraySint;
      │             ^^^^^^^^^^^^^^^^^ Unresolved constant `gVargDerivedArray` variable: no explicit initializer and no default value could be resolved
    ");
}

#[test]
fn array_constants_with_non_constant_initializers_report_e033() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION F : INT
            F := 1;
        END_FUNCTION

        VAR_GLOBAL CONSTANT
            arr : ARRAY[1..2] OF INT := [F(), 2];
        END_VAR
       ",
    );

    assert_snapshot!(&diagnostics, @r"
    error[E033]: Unresolved constant `arr` variable: Call-statement 'F' in initializer is not constant.
      ┌─ <internal>:7:41
      │
    7 │             arr : ARRAY[1..2] OF INT := [F(), 2];
      │                                         ^^^^^^^^ Unresolved constant `arr` variable: Call-statement 'F' in initializer is not constant.
    ");
}

#[test]
fn uninitialized_array_constants_with_unresolvable_type_default_report_e033() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION F : INT
            F := 1;
        END_FUNCTION

        TYPE arr_t : ARRAY[1..2] OF INT := [F(), 2]; END_TYPE

        VAR_GLOBAL CONSTANT
            a : arr_t;
        END_VAR
       ",
    );

    assert_snapshot!(&diagnostics, @r"
    error[E033]: Unresolved constant `a` variable: Call-statement 'F' in initializer is not constant.
      ┌─ <internal>:9:13
      │
    9 │             a : arr_t;
      │             ^ Unresolved constant `a` variable: Call-statement 'F' in initializer is not constant.
    ");
}

#[test]
fn unresolvable_variables_are_reported() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL
            gX : INT := 7 + cgX;
            gXi : INT := 7;
        END_VAR

        VAR_GLOBAL CONSTANT
            cgX : INT;  //default
            cgXi : INT := 7;
        END_VAR

        PROGRAM prg
            VAR
                x : INT;
                xi : INT := 7;
            END_VAR

            VAR CONSTANT
                cx : INT := cx;  //unresolvable
                cxi : INT := 7;
                cai : INT := a;  //unresolvable
            END_VAR
        END_PROGRAM
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn constant_on_illegal_var_blocks_cause_validation_issue() {
    // GIVEN different variable block types with the CONSTANT modifier
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT //OK
        END_VAR

        PROGRAM prg
            VAR_INPUT CONSTANT //accepted, no effect
            END_VAR

            VAR_OUTPUT CONSTANT //illegal
            END_VAR

            VAR_IN_OUT CONSTANT //illegal
            END_VAR

            VAR CONSTANT //ok
            END_VAR

        END_PROGRAM

        CLASS cls
            VAR CONSTANT //ok
            END_VAR

             METHOD testMethod
                VAR_INPUT CONSTANT //accepted, no effect
                END_VAR

                VAR_OUTPUT CONSTANT //illegal
                END_VAR

                VAR_IN_OUT CONSTANT //illegal
                END_VAR

                VAR CONSTANT //ok
                END_VAR
            END_METHOD
        END_CLASS
       ",
    );

    // THEN everything but VAR, VAR_GLOBAL and VAR_INPUT is reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn constant_fb_instances_are_illegal() {
    // GIVEN a couple of constants, including FB instances and class-instances
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK MyFb
            ;
        END_FUNCTION_BLOCK

        CLASS cls
            METHOD testMethod : INT
                VAR_INPUT myMethodArg : INT; END_VAR
                testMethod := 1;
            END_METHOD
        END_CLASS

        VAR_GLOBAL CONSTANT
            x : INT := 1;
            y : MyFb;
            z : cls;
        END_VAR
      ",
    );

    // THEN everything but VAR and VAR_GLOBALS are reported
    assert_snapshot!(&diagnostics);
}

#[test]
fn sized_varargs_require_type() {
    // GIVEN a function with a untyped sized variadic argument
    // WHEN it is validated
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION f_with_var : INT
        VAR_INPUT
            in   : INT;
            args : {sized}...;
        END_VAR
        END_FUNCTION
      ",
    );

    assert_snapshot!(&diagnostics);
}

mod overflows {
    use crate::validation::test_utils::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn overflows_with_literals() {
        let diagnostics = parse_and_validate_buffered(
            "
        FUNCTION main : DINT
            VAR
                // 8
                min_sint    : SINT  := -129;    // -128
                max_sint    : SINT  :=  128;    //  127
                min_usint   : USINT  := -1;     // 0
                max_usint   : USINT  := 257;    // 256

                // 16
                min_int     : INT  := -32_769;  // -32768
                max_int     : INT  := 32_768;   //  32767
                min_uint    : UINT  := -1;      // 0
                max_uint    : UINT  := 65_537;  // 65536

                // 32
                min_dint    : DINT  := -2_147_483_649;  // -2_147_483_648
                max_dint    : DINT  :=  2_147_483_648;  //  2_147_483_647
                min_udint   : UDINT  := -1;             // 0
                max_udint   : UDINT  := 4_294_967_296;  // 4_294_967_296

                // 64
                min_lint    : LINT  := -9_223_372_036_854_775_809;  // -9_223_372_036_854_775_808
                max_lint    : LINT  :=  9_223_372_036_854_775_808;  //  9_223_372_036_854_775_807
                min_ulint   : ULINT  := -1;                         // 0
                max_ulint   : ULINT  := 18_446_744_073_709_551_616; // 18_446_744_073_709_551_615

                // f32
                min_real : REAL := -3.50282347E+38; // -3.40282347E+38 // -inf is no overflow
                max_real : REAL :=  3.50282347E+38; //  3.40282347E+38 //  inf is no overflow

                // f64
                min_lreal : LREAL := -1.8076931348623157E+308; // -1.7976931348623157E+308 inf is no overflow
                max_lreal : LREAL :=  1.8076931348623157E+308; //  1.7976931348623157E+308 inf is no overflow
            END_VAR
        END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn overflows_with_expressions() {
        let diagnostics = parse_and_validate_buffered(
            "
        FUNCTION main : DINT
            VAR
                // 8
                min_sint    : SINT  := ((-128 * 1) * 2);    // -128
                max_sint    : SINT  :=  ((127 * 1) * 2);    //  127
                min_usint   : USINT  := ((1 * 1) * -2);     // 0
                max_usint   : USINT  := ((256 * 1) * 2);    // 256

                // 16
                min_int     : INT  := ((-32_768 * 1) * 2);   // -32768
                max_int     : INT  :=  ((32_767 * 1) * 2);   //  32767
                min_uint    : UINT  := ((1 * 1) * -2);      // 0
                max_uint    : UINT  := ((65_536 * 1) * 2);  // 65536

                // 32
                min_dint    : DINT  := ((-2_147_483_649 * 1) * 2);  // -2_147_483_648
                max_dint    : DINT  := (( 2_147_483_648 * 1) * 2);  //  2_147_483_647
                min_udint   : UDINT  := ((1 * 1) * -2);             // 0
                max_udint   : UDINT  := ((4_294_967_296 * 1) * 2);  // 4_294_967_296

                // 64
                min_lint    : LINT  := ((-9_223_372_036_854_775_808 * 1) * 2);  // -9_223_372_036_854_775_808
                max_lint    : LINT  := (( 9_223_372_036_854_775_807 * 1) * 2);  //  9_223_372_036_854_775_807
                min_ulint   : ULINT  := ((1 * 1) * -2);                         // 0
                max_ulint   : ULINT  := ((18_446_744_073_709_551_615 * 1) * 2); // 18_446_744_073_709_551_615

                // f32
                min_real : REAL := ((-3.40282347E+38 * 1) * 2); // -inf is no overflow
                max_real : REAL := (( 3.40282347E+38 * 1) * 2); //  inf is no overflow

                // f64
                min_lreal : LREAL := ((-1.7976931348623157E+308 * 1) * 2); // -inf is no overflow
                max_lreal : LREAL := (( 1.7976931348623157E+308 * 1) * 2); //  -inf is no overflow
            END_VAR
        END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn overflows_with_globals() {
        let diagnostics = parse_and_validate_buffered(
            "
        VAR_GLOBAL
            a : INT := 32768;
            b : INT := 32767 + 1;
        END_VAR
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn overflows_with_aliases() {
        let diagnostics = parse_and_validate_buffered(
            "
        TYPE MyINT      : INT   := 60000; END_TYPE
        TYPE MyREAL     : REAL  := 3.50282347E+38; END_TYPE // Not an overflow, but inf
        TYPE MyLREAL    : LREAL := 1.8076931348623157E+308; END_TYPE // Not an overflow, but inf
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn overflows_with_constants() {
        let diagnostics = parse_and_validate_buffered(
            "
        VAR_GLOBAL CONSTANT
            a : INT := 16384; // OK
            b : INT := 16384; // OK
            c : INT := a + b; // Will overflow
        END_VAR
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn overflows_with_non_global_constants() {
        let diagnostics = parse_and_validate_buffered(
            "
        VAR_GLOBAL
            a : INT := 16384; // OK
            b : INT := 16384; // OK
            c : INT := a + b; // Will overflow
        END_VAR
        ",
        );

        // As of now we do not evaluate `c` because the variable block isn't defined to be constant.
        // If at some point we support evaluation such cases, this test should fail. See also:
        // https://github.com/PLC-lang/rusty/issues/847
        assert_snapshot!(diagnostics)
    }

    #[test]
    fn overflows_with_array_initializer() {
        // TODO(volsa): We currently only detect the first overflow value inside an array-initalizer because
        // the `evaluate_with_target_hint` method will return an error after it first detected such a value (i.e.
        // after `-1`).
        let diagnostics = parse_and_validate_buffered(
            "
        VAR_GLOBAL
            arr : ARRAY[0..5] OF UINT := [0, -1, -2, -3, -4, -5];
        END_VAR
        ",
        );

        assert_snapshot!(diagnostics)
    }

    #[test]
    fn overflows_with_not() {
        let diagnostics = parse_and_validate_buffered(
            "
        VAR_GLOBAL
            x : UINT := 1234;       // OK
            y : UINT := NOT -1234;  // Not OK (because of -1234)
        END_VAR
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn overflows_with_hex() {
        let diagnostics = parse_and_validate_buffered(
            "
        VAR_GLOBAL
            x : UINT := WORD#16#ffff;   // OK
            y : UINT := WORD#16#fffff;  // Not OK, should have been `ffff` not `ffff_f_`
        END_VAR
        ",
        );

        assert_snapshot!(diagnostics);
    }
}

#[test]
fn type_initializers_in_structs_are_validated() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE foo : STRUCT
            x : DINT;
        END_STRUCT END_TYPE

        TYPE MyStruct: STRUCT
            unknown_reference : foo := (xxx := 1);
            invalid_array_assignment : ARRAY[0..1] OF INT := 0;
        END_STRUCT END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn assignment_suggestion_for_equal_operation_with_no_effect() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM main
            VAR
                value       : DINT;
                condition   : BOOL;

                // These Should work
                arr_bool : ARRAY[1..5] OF BOOL := [1 = 1, 2 = 2, 3 = 3, 4 = 4, 5 = 10];
            END_VAR

            // These should work
            IF   condition = TRUE   THEN (* ... *) END_IF
            IF  (condition = TRUE)  THEN (* ... *) END_IF
            IF ((condition = TRUE)) THEN (* ... *) END_IF

            IF   condition = TRUE  AND  condition = TRUE    THEN (* ... *) END_IF
            IF  (condition = TRUE) AND (condition = TRUE)   THEN (* ... *) END_IF
            IF ((condition = TRUE) AND (condition = TRUE))  THEN (* ... *) END_IF

            // These should NOT work
            value = 1;
            value = condition AND condition;
            value = condition AND (condition = TRUE);

            IF TRUE THEN value = 1; END_IF
            WHILE TRUE DO value = 1; END_WHILE
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn equal_operation_in_call_arguments_does_not_trigger_no_effect_warning() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM mainProg
        VAR
            w1, w2 : WORD;
        END_VAR

            foo(w1 = w2);
            foo2(w1 = w2);

        END_PROGRAM

        FUNCTION foo
            VAR_INPUT
                b : BOOL;
            END_VAR
        END_FUNCTION

        {external}
        FUNCTION foo2
            VAR_INPUT
                b : ...;
            END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn equal_operation_as_statement_still_triggers_no_effect_warning() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM mainProg
        VAR
            w1, w2 : WORD;
        END_VAR

            foo2(w1 = w2);
            w1 = w2;

        END_PROGRAM

        {external}
        FUNCTION foo2
            VAR_INPUT
                b : ...;
            END_VAR
        END_FUNCTION
        ",
    );

    assert_eq!(diagnostics.matches("warning[E023]").count(), 1);
}

#[test]
fn invalid_initial_constant_values_in_pou_variables() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            MAX_LEN : INT := 99;
        END_VAR
        VAR_GLOBAL
            LEN : DINT := MAX_LEN - 2;
        END_VAR
        PROGRAM prg
          VAR_INPUT
            my_len: INT := LEN + 4;  //cannot be evaluated at compile time!
          END_VAR
        END_PROGRAM
        "#,
    );

    assert_snapshot!(diagnostics, @"
    warning[E067]: Implicit downcast from 'DINT' to 'INT'.
       ┌─ <internal>:10:28
       │
    10 │             my_len: INT := LEN + 4;  //cannot be evaluated at compile time!
       │                            ^^^ Implicit downcast from 'DINT' to 'INT'.

    error[E033]: Unresolved constant `my_len` variable: `LEN` is no const reference
       ┌─ <internal>:10:28
       │
    10 │             my_len: INT := LEN + 4;  //cannot be evaluated at compile time!
       │                            ^^^^^^^ Unresolved constant `my_len` variable: `LEN` is no const reference
    ");
}

#[test]
#[ignore = "no validation for non-leap-year date literals yet"]
fn date_invalid_declaration() {
    let diagnostics = parse_and_validate_buffered(
        r#"PROGRAM prg
        VAR
          a : DATE := D#2001-02-29; (* feb29 on non-leap year should not pass *)
        END_VAR
        END_PROGRAM"#,
    );

    assert!(!diagnostics.is_empty());

    assert_snapshot!(diagnostics, @r###""###);
}

#[test]
fn var_conf_template_variable_does_not_exist() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.qux AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E107]: Template-variable must have a configuration
      ┌─ <internal>:4:17
      │
    4 │                 bar AT %I* : BOOL;
      │                 ^^^ Template-variable must have a configuration

    error[E101]: Template variable `qux` does not exist
       ┌─ <internal>:15:13
       │
    15 │             main.foo.qux AT %IX1.0 : BOOL;
       │             ^^^^^^^^^^^^ Template variable `qux` does not exist
    ");
}

#[test]
fn var_conf_config_and_template_variable_types_differ() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : DINT;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E001]: Config and Template variable types differ (BOOL and : DINT)
       ┌─ <internal>:15:13
       │
     4 │                 bar AT %I* : DINT;
       │                 --- see also
       ·
    15 │             main.foo.bar AT %IX1.0 : BOOL;
       │             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Config and Template variable types differ (BOOL and : DINT)
    ");
}

#[test]
fn var_conf_config_variable_has_incomplete_address() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %I* : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E104]: Variables defined in a VAR_CONFIG block must have a complete address
       ┌─ <internal>:15:26
       │
    15 │             main.foo.bar AT %I* : BOOL;
       │                          ^^^^^^ Variables defined in a VAR_CONFIG block must have a complete address
    ");
}

#[test]
fn var_conf_template_address_has_complete_address() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %IX1.0 : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E103]: The configured variable is not a template, overriding non-template hardware addresses is not allowed
       ┌─ <internal>:15:13
       │
     4 │                 bar AT %IX1.0 : BOOL;
       │                 --- see also
       ·
    15 │             main.foo.bar AT %IX1.0 : BOOL;
       │             ^^^^^^^^^^^^ The configured variable is not a template, overriding non-template hardware addresses is not allowed
    ");
}

#[test]
fn var_conf_template_variable_is_no_template() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E102]: `foo` is missing a hardware binding
       ┌─ <internal>:4:17
       │
     4 │                 bar : BOOL;
       │                 ^^^ `foo` is missing a hardware binding
       ·
    15 │             main.foo.bar AT %IX1.0 : BOOL;
       │             ----------------------------- see also
    ");
}

#[test]
fn var_conf_inline_custom_string_does_not_panic() {
    // Regression for #1331: an inline custom-sized STRING (or WSTRING) in a
    // VAR_CONFIG entry used to panic in `global_var_indexer` because the
    // anonymous string type had no resolvable name. The fix synthesizes a
    // user-type name during pre-processing so the indexer can look it up.
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : STRING[100];
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %IX1.0 : STRING[100];
        END_VAR
        "#,
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn var_conf_inline_custom_wstring_does_not_panic() {
    // Companion to the STRING regression — WSTRING goes through the same path.
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : WSTRING[50];
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %IX2.0 : WSTRING[50];
        END_VAR
        "#,
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn only_constant_builtins_are_allowed_in_initializer() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            gb: BOOL;
            gb2: BOOL;
        END_VAR

        {constant}
        FUNCTION AlwaysTrue : BOOL
            AlwaysTrue := TRUE;
        END_FUNCTION

        FUNCTION Negate : BOOL
        VAR_INPUT
            in: BOOL;
        END_VAR
            Negate := NOT in;
        END_FUNCTION

        FUNCTION_BLOCK foo
            VAR
                bar : REF_TO BOOL := REF(gb); // OK
                qux : BOOL := AlwaysTrue(); // is const but no builtin, should err
                quux : BOOL := Negate(gb); // Should err
                corge : LWORD := ADR(gb); // OK
                grault : BOOL := SEL(TRUE, gb, gb2); // is builtin but no const, should err
            END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E105]: Pragma {constant} is not allowed in POU declarations
      ┌─ <internal>:7:9
      │  
    7 │ ╭         {constant}
    8 │ │         FUNCTION AlwaysTrue : BOOL
      │ ╰────────────────^ Pragma {constant} is not allowed in POU declarations

    error[E033]: Unresolved constant `qux` variable: Call-statement 'AlwaysTrue' in initializer is not constant.
       ┌─ <internal>:22:31
       │
    22 │                 qux : BOOL := AlwaysTrue(); // is const but no builtin, should err
       │                               ^^^^^^^^^^^^^ Unresolved constant `qux` variable: Call-statement 'AlwaysTrue' in initializer is not constant.

    error[E033]: Unresolved constant `quux` variable: Call-statement 'Negate' in initializer is not constant.
       ┌─ <internal>:23:32
       │
    23 │                 quux : BOOL := Negate(gb); // Should err
       │                                ^^^^^^^^^^ Unresolved constant `quux` variable: Call-statement 'Negate' in initializer is not constant.

    error[E033]: Unresolved constant `grault` variable: Call-statement 'SEL' in initializer is not constant.
       ┌─ <internal>:25:34
       │
    25 │                 grault : BOOL := SEL(TRUE, gb, gb2); // is builtin but no const, should err
       │                                  ^^^^^^^^^^^^^^^^^^ Unresolved constant `grault` variable: Call-statement 'SEL' in initializer is not constant.
    ");
}

#[test]
fn unresolved_references_to_const_builtins_in_initializer_are_reported() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo
            VAR
                bar : REF_TO BOOL := REF(gb); // unresolved reference to gb
            END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @"
    error[E048]: Could not resolve reference to gb
      ┌─ <internal>:4:42
      │
    4 │                 bar : REF_TO BOOL := REF(gb); // unresolved reference to gb
      │                                          ^^ Could not resolve reference to gb
    ");
}

#[test]
fn unknown_types_are_reported() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            a: undefined;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E052]: Unknown type: undefined
      ┌─ <internal>:3:16
      │
    3 │             a: undefined;
      │                ^^^^^^^^^ Unknown type: undefined
    ");
}

#[test]
fn aliases_are_not_reported_as_unknown_types() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE myDeclaredType : DINT; END_TYPE
        VAR_GLOBAL
            a: myDeclaredType;
        END_VAR
        "#,
    );

    assert!(diagnostics.is_empty())
}

#[test]
fn aliasing_to_undeclared_type_is_an_error() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE myDeclaredType : undeclaredType; END_TYPE
        VAR_GLOBAL
            a: myDeclaredType;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E052]: Unknown type: undeclaredType
      ┌─ <internal>:2:31
      │
    2 │         TYPE myDeclaredType : undeclaredType; END_TYPE
      │                               ^^^^^^^^^^^^^^ Unknown type: undeclaredType

    error[E052]: Type 'myDeclaredType' references an unknown type
      ┌─ <internal>:4:16
      │
    4 │             a: myDeclaredType;
      │                ^^^^^^^^^^^^^^ Type 'myDeclaredType' references an unknown type
    ");
}

#[test]
fn trying_to_initialize_a_pointer_of_unknown_type_is_reported() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            a: undefined;
        END_VAR
        FUNCTION_BLOCK foo
        VAR
            bar : REF_TO undefined := REF(a);
        END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E052]: Unknown type: undefined
      ┌─ <internal>:7:26
      │
    7 │             bar : REF_TO undefined := REF(a);
      │                          ^^^^^^^^^ Unknown type: undefined

    error[E052]: Unknown type: undefined
      ┌─ <internal>:3:16
      │
    3 │             a: undefined;
      │                ^^^^^^^^^ Unknown type: undefined
    ");
}

#[test]
fn trying_to_initialize_a_pointer_with_builtin_ref_with_type_mismatch_leads_to_warning() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            a: DINT;
        END_VAR
        FUNCTION_BLOCK foo
        VAR
            bar : REF_TO STRING := REF(a);
        END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @"
    warning[E090]: Pointers REF_TO STRING and DINT have different types
      ┌─ <internal>:7:36
      │
    7 │             bar : REF_TO STRING := REF(a);
      │                                    ^^^^^^ Pointers REF_TO STRING and DINT have different types
    ");
}

#[test]
fn unconfigured_template_variables_are_validated() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
                qux AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E107]: Template-variable must have a configuration
      ┌─ <internal>:5:17
      │
    5 │                 qux AT %I* : BOOL;
      │                 ^^^ Template-variable must have a configuration
    ");
}

#[test]
fn variable_configured_multiple_times() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo.bar AT %IX1.0 : BOOL;
            main.foo.bar AT %IX1.1 : BOOL;
            main.foo.bar AT %IX1.2 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E108]: Template variable configured multiple times
       ┌─ <internal>:15:13
       │
    15 │             main.foo.bar AT %IX1.0 : BOOL;
       │             ^^^^^^^^^^^^ Template variable configured multiple times
    16 │             main.foo.bar AT %IX1.1 : BOOL;
       │             ------------ see also
    17 │             main.foo.bar AT %IX1.2 : BOOL;
       │             ------------ see also
    ");
}

#[test]
fn all_array_elements_configured_causes_no_errors() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : ARRAY[0..1] OF foo_fb;
                bar : ARRAY[0..1, 0..1] OF foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo[0].bar AT %IX1.0 : BOOL;
            main.foo[1].bar AT %IX1.1 : BOOL;
            main.bar[0, 0].bar AT %IX1.2 : BOOL;
            main.bar[0, 1].bar AT %IX1.3 : BOOL;
            main.bar[1, 0].bar AT %IX1.4 : BOOL;
            main.bar[1, 1].bar AT %IX1.5 : BOOL;
        END_VAR
        "#,
    );

    assert!(diagnostics.is_empty());
}

#[test]
fn missing_array_elements_are_reported() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : ARRAY[0..1] OF foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo[0].bar AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E107]: One or more template-elements in array have not been configured
      ┌─ <internal>:4:17
      │
    4 │                 bar AT %I* : BOOL;
      │                 ^^^ One or more template-elements in array have not been configured
    ");
}

#[test]
fn missing_configurations_in_arrays_with_multiple_dimensions_are_validated() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : ARRAY[0..1, 2..3] OF foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo[0, 2].bar AT %IX1.0 : BOOL;
            main.foo[1, 2].bar AT %IX1.1 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E107]: One or more template-elements in array have not been configured
      ┌─ <internal>:4:17
      │
    4 │                 bar AT %I* : BOOL;
      │                 ^^^ One or more template-elements in array have not been configured
    ");
}

#[test]
fn arrays_with_const_expr_access_cause_errors() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            START: DINT := 0;
        END_VAR

        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : ARRAY[START..1] OF foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo[START].bar AT %IX1.0 : BOOL;
            main.foo[1].bar AT %IX1.1 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E001]: VAR_CONFIG array access must be a literal integer
       ┌─ <internal>:19:22
       │
    19 │             main.foo[START].bar AT %IX1.0 : BOOL;
       │                      ^^^^^ VAR_CONFIG array access must be a literal integer

    error[E107]: One or more template-elements in array have not been configured
      ┌─ <internal>:8:17
      │
    8 │                 bar AT %I* : BOOL;
      │                 ^^^ One or more template-elements in array have not been configured
    ");
}

#[test]
fn multi_dim_arrays_with_const_expr_access_cause_errors() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL CONSTANT
            START: DINT := 0;
        END_VAR

        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : ARRAY[START..1, 0..1] OF foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo[START + 3, 0].bar AT %IX1.0 : BOOL;
            main.foo[START - 23, 1].bar AT %IX1.1 : BOOL;
            main.foo[1, START * 2].bar AT %IX1.2 : BOOL;
            main.foo[1, 1].bar AT %IX1.3 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E001]: VAR_CONFIG array access must be a literal integer
       ┌─ <internal>:19:22
       │
    19 │             main.foo[START + 3, 0].bar AT %IX1.0 : BOOL;
       │                      ^^^^^^^^^ VAR_CONFIG array access must be a literal integer

    error[E001]: VAR_CONFIG array access must be a literal integer
       ┌─ <internal>:20:22
       │
    20 │             main.foo[START - 23, 1].bar AT %IX1.1 : BOOL;
       │                      ^^^^^^^^^^ VAR_CONFIG array access must be a literal integer

    error[E001]: VAR_CONFIG array access must be a literal integer
       ┌─ <internal>:21:25
       │
    21 │             main.foo[1, START * 2].bar AT %IX1.2 : BOOL;
       │                         ^^^^^^^^^ VAR_CONFIG array access must be a literal integer

    error[E107]: One or more template-elements in array have not been configured
      ┌─ <internal>:8:17
      │
    8 │                 bar AT %I* : BOOL;
      │                 ^^^ One or more template-elements in array have not been configured
    ");
}

#[test]
fn array_access_with_non_integer_literal_causes_error() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR
                bar AT %I* : BOOL;
            END_VAR
        END_FUNCTION_BLOCK

        PROGRAM main
            VAR
                foo : ARRAY[0..1] OF foo_fb;
            END_VAR
        END_PROGRAM

        VAR_CONFIG
            main.foo['hello world'].bar AT %IX1.0 : BOOL;
            main.foo[1.4].bar AT %IX1.1 : BOOL;
        END_VAR
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E001]: VAR_CONFIG array access must be a literal integer
       ┌─ <internal>:15:22
       │
    15 │             main.foo['hello world'].bar AT %IX1.0 : BOOL;
       │                      ^^^^^^^^^^^^^ VAR_CONFIG array access must be a literal integer

    error[E001]: VAR_CONFIG array access must be a literal integer
       ┌─ <internal>:16:22
       │
    16 │             main.foo[1.4].bar AT %IX1.1 : BOOL;
       │                      ^^^ VAR_CONFIG array access must be a literal integer

    error[E107]: One or more template-elements in array have not been configured
      ┌─ <internal>:4:17
      │
    4 │                 bar AT %I* : BOOL;
      │                 ^^^ One or more template-elements in array have not been configured
    ");
}

#[test]
fn use_of_var_external_block_gives_a_warning() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            b: BOOL;
        END_VAR
        FUNCTION_BLOCK foo_fb
            VAR_EXTERNAL
                b : BOOL;
            END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    warning[E106]: VAR_EXTERNAL blocks have no effect
      ┌─ <internal>:6:13
      │
    6 │             VAR_EXTERNAL
      │             ^^^^^^^^^^^^ VAR_EXTERNAL blocks have no effect
    ");
}

#[test]
fn unresolved_var_external_reference_does_not_lead_to_errors() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            a: BOOL;
        END_VAR
        FUNCTION_BLOCK foo_fb
            VAR_EXTERNAL
                b : BOOL;
            END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    warning[E106]: VAR_EXTERNAL blocks have no effect
      ┌─ <internal>:6:13
      │
    6 │             VAR_EXTERNAL
      │             ^^^^^^^^^^^^ VAR_EXTERNAL blocks have no effect
    ");
}

#[test]
fn var_external_with_initializer_does_not_err() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            b: BOOL;
        END_VAR
        FUNCTION_BLOCK foo_fb
            VAR_EXTERNAL
                b : BOOL := TRUE;
            END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    warning[E106]: VAR_EXTERNAL blocks have no effect
      ┌─ <internal>:6:13
      │
    6 │             VAR_EXTERNAL
      │             ^^^^^^^^^^^^ VAR_EXTERNAL blocks have no effect
    ");
}

#[test]
fn using_var_external_variable_without_matching_global_will_not_resolve() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo_fb
            VAR_EXTERNAL
                b : BOOL := TRUE;
            END_VAR

            b := FALSE;
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    warning[E106]: VAR_EXTERNAL blocks have no effect
      ┌─ <internal>:3:13
      │
    3 │             VAR_EXTERNAL
      │             ^^^^^^^^^^^^ VAR_EXTERNAL blocks have no effect

    error[E048]: Could not resolve reference to b
      ┌─ <internal>:7:13
      │
    7 │             b := FALSE;
      │             ^ Could not resolve reference to b
    ");
}

#[test]
fn assigning_a_temp_reference_to_stateful_var_is_error() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK foo
            VAR
                s1: REF_TO DINT := REF(t1);     // error
                s2 AT t1 : DINT;                // error
                s3 : REFERENCE TO DINT REF= t1; // error
                s4 AT s2 : DINT;                // OK
                s5 : REF_TO DINT := REF(s4);    // OK
                s6 : REFERENCE TO DINT REF= s5; // OK
            END_VAR
            VAR_TEMP
                t1 : DINT;
                t2 : REF_TO DINT := REF(t1);    // OK
                t3 AT s1 : DINT;                // OK
                t4 : REFERENCE TO DINT REF= t3; // OK
            END_VAR
        END_FUNCTION_BLOCK

        // all of these assignments are okay in a function, since they are all stack-variables
        FUNCTION bar
            VAR
                s1: REF_TO DINT := REF(t1);
                s2 AT t1 : DINT;
                s3 : REFERENCE TO DINT REF= t1;
                s4 AT s2 : DINT;
                s5 : REF_TO DINT := REF(s4);
                s6 : REFERENCE TO DINT REF= s5;
            END_VAR
            VAR_TEMP
                t1 : DINT;
                t2 : REF_TO DINT := REF(t1);
                t3 AT s1 : DINT;
                t4 : REFERENCE TO DINT REF= t3;
            END_VAR
        END_FUNCTION
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E109]: Cannot assign address of temporary variable to a member-variable
      ┌─ <internal>:4:40
      │
    4 │                 s1: REF_TO DINT := REF(t1);     // error
      │                                        ^^ Cannot assign address of temporary variable to a member-variable

    error[E109]: Cannot assign address of temporary variable to a member-variable
      ┌─ <internal>:5:23
      │
    5 │                 s2 AT t1 : DINT;                // error
      │                       ^^ Cannot assign address of temporary variable to a member-variable

    error[E109]: Cannot assign address of temporary variable to a member-variable
      ┌─ <internal>:6:45
      │
    6 │                 s3 : REFERENCE TO DINT REF= t1; // error
      │                                             ^^ Cannot assign address of temporary variable to a member-variable
    ")
}

#[test]
fn output_variables_must_not_be_assignable_outside_of_their_scope() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK function_block_0
            VAR_INPUT
            END_VAR

            VAR_OUTPUT
                out1 : BOOL;
            END_VAR

            VAR
            END_VAR

            METHOD someMethod
                VAR
                END_VAR

                out1 := 1;
            END_METHOD

            PROPERTY_GET someProperty: DINT
                out1 := 1;
            END_PROPERTY
            PROPERTY_SET someProperty: DINT
            END_PROPERTY

            out1 := 1;
        END_FUNCTION_BLOCK

        ACTIONS function_block_0
            ACTION SetOutputAction
                out1 := 1;
            END_ACTION
        END_ACTIONS

        PROGRAM mainProg
            VAR
                fb : function_block_0;
            END_VAR

            fb.out1 := 1;
            fb();
        END_PROGRAM
       ",
    );

    assert_snapshot!(&diagnostics, @r"
    error[E037]: VAR_OUTPUT variables cannot be assigned outside of their scope.
       ┌─ <internal>:40:13
       │
    40 │             fb.out1 := 1;
       │             ^^^^^^^^^^^^ VAR_OUTPUT variables cannot be assigned outside of their scope.
    ");
}

#[test]
fn output_variables_must_be_assignable_within_the_scope_of_inheritance() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK function_block_0
            VAR_INPUT
            END_VAR

            VAR_OUTPUT
                out1 : BOOL;
            END_VAR

            VAR
            END_VAR

            ;
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK function_block_1 EXTENDS function_block_0
            VAR_INPUT
            END_VAR

            VAR_OUTPUT
                out2 : BOOL;
            END_VAR

            VAR
            END_VAR

            METHOD someMethod
                VAR
                END_VAR

                out1 := 1;
            END_METHOD

            PROPERTY_GET someProperty: DINT
                out1 := 1;
            END_PROPERTY
            PROPERTY_SET someProperty: DINT
            END_PROPERTY

            out1 := 1;
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK function_block_2 EXTENDS function_block_1
            VAR_INPUT
            END_VAR

            VAR_OUTPUT
            END_VAR

            VAR
            END_VAR

            out1 := 1;
            out2 := TRUE;
        END_FUNCTION_BLOCK

        PROGRAM mainProg
            VAR
                fb1 : function_block_1;
                fb2 : function_block_2;
            END_VAR

            fb1();
            fb2();
        END_PROGRAM
       ",
    );

    assert_snapshot!(&diagnostics, @"");
}

#[test]
fn in_out_variables_must_not_be_accessible_outside_of_their_scope() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK FB_Sample
            VAR_IN_OUT
                Velocity : LREAL;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION takeIt : DINT
            VAR_INPUT
                value : LREAL;
            END_VAR
        END_FUNCTION

        PROGRAM prog
            VAR_IN_OUT
                progInOut : LREAL;
            END_VAR
        END_PROGRAM

        PROGRAM mainProg
            VAR
                myVel : LREAL;
                fbSample : FB_Sample;
                pVel : POINTER TO LREAL;
            END_VAR

            fbSample.Velocity := myVel;
            myVel := fbSample.Velocity;
            myVel := fbSample.Velocity + 1.0;
            takeIt(fbSample.Velocity);
            takeIt(value := fbSample.Velocity);
            pVel := ADR(fbSample.Velocity);
            prog.progInOut := myVel;
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @r"
    error[E037]: VAR_IN_OUT variables cannot be accessed outside of their scope.
       ┌─ <internal>:27:13
       │
    27 │             fbSample.Velocity := myVel;
       │             ^^^^^^^^^^^^^^^^^ VAR_IN_OUT variables cannot be accessed outside of their scope.

    error[E037]: VAR_IN_OUT variables cannot be accessed outside of their scope.
       ┌─ <internal>:28:22
       │
    28 │             myVel := fbSample.Velocity;
       │                      ^^^^^^^^^^^^^^^^^ VAR_IN_OUT variables cannot be accessed outside of their scope.

    error[E037]: VAR_IN_OUT variables cannot be accessed outside of their scope.
       ┌─ <internal>:29:22
       │
    29 │             myVel := fbSample.Velocity + 1.0;
       │                      ^^^^^^^^^^^^^^^^^ VAR_IN_OUT variables cannot be accessed outside of their scope.

    error[E037]: VAR_IN_OUT variables cannot be accessed outside of their scope.
       ┌─ <internal>:30:20
       │
    30 │             takeIt(fbSample.Velocity);
       │                    ^^^^^^^^^^^^^^^^^ VAR_IN_OUT variables cannot be accessed outside of their scope.

    error[E037]: VAR_IN_OUT variables cannot be accessed outside of their scope.
       ┌─ <internal>:31:29
       │
    31 │             takeIt(value := fbSample.Velocity);
       │                             ^^^^^^^^^^^^^^^^^ VAR_IN_OUT variables cannot be accessed outside of their scope.

    error[E037]: VAR_IN_OUT variables cannot be accessed outside of their scope.
       ┌─ <internal>:32:25
       │
    32 │             pVel := ADR(fbSample.Velocity);
       │                         ^^^^^^^^^^^^^^^^^ VAR_IN_OUT variables cannot be accessed outside of their scope.

    error[E037]: VAR_IN_OUT variables cannot be accessed outside of their scope.
       ┌─ <internal>:33:13
       │
    33 │             prog.progInOut := myVel;
       │             ^^^^^^^^^^^^^^ VAR_IN_OUT variables cannot be accessed outside of their scope.
    ");
}

#[test]
fn in_out_variables_are_accessible_within_their_scope() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK FB_Other
            VAR_IN_OUT
                otherInOut : LREAL;
            END_VAR
        END_FUNCTION_BLOCK

        FUNCTION_BLOCK FB_Sample
            VAR_IN_OUT
                Velocity : LREAL;
            END_VAR
            VAR
                innerFb : FB_Other;
            END_VAR

            METHOD someMethod
                Velocity := 3.0;
            END_METHOD

            Velocity := Velocity + 1.0;
            THIS^.Velocity := 2.0;
            innerFb(otherInOut := Velocity);
        END_FUNCTION_BLOCK

        ACTIONS FB_Sample
            ACTION someAction
                Velocity := 4.0;
            END_ACTION
        END_ACTIONS

        FUNCTION_BLOCK FB_Child EXTENDS FB_Sample
            Velocity := 5.0;
        END_FUNCTION_BLOCK

        PROGRAM mainProg
            VAR
                myVel : LREAL;
                fbSample : FB_Sample;
            END_VAR

            fbSample(Velocity := myVel);
        END_PROGRAM
        "#,
    );

    assert_snapshot!(&diagnostics, @"");
}

#[test]
fn enum_and_fb_output_must_not_generate_duplicate_symbol_error() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE MC_AXIS_STATUS :
        (
            ErrorStop          := 0  (* Errorstop state *)
        );
        END_TYPE

        FUNCTION_BLOCK MC_ReadStatus
        VAR_IN_OUT
        END_VAR
        VAR_INPUT
        END_VAR
        VAR_OUTPUT
            ErrorStop           : BOOL;           (**< [out] See state diagram (From any state: An error in the axis occurred.) *)
            StatusEnumerator    : MC_AXIS_STATUS; (**< [out] The current status of the axis as enumerator *)
        END_VAR
        VAR
        END_VAR
            ErrorStop := TRUE;
            StatusEnumerator := MC_AXIS_STATUS.ErrorStop;
        END_FUNCTION_BLOCK

        PROGRAM mainProg
            VAR
                fb : MC_ReadStatus;
            END_VAR

            fb();
        END_PROGRAM
       ",
    );

    assert_snapshot!(&diagnostics, @"");
}

#[test]
fn function_output_with_mismatched_type_assignment_must_produce_a_friendly_error_message() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION libFunction : INT
        VAR_INPUT
            inVar1 : INT;
            inVar2 : REAL;
        END_VAR
        VAR_OUTPUT
            result : REAL;
        END_VAR
        END_FUNCTION

        PROGRAM mainProg
            VAR
                i1 : INT;
            END_VAR

            libFunction(
                inVar1 := 0,
                inVar2 := 0.0,
                result => i1
            );
        END_PROGRAM
       ",
    );

    assert_snapshot!(&diagnostics, @"
    error[E037]: Parameter result is passed by reference, it requires an argument of type REAL but got INT
       ┌─ <internal>:20:27
       │
    20 │                 result => i1
       │                           ^^ Parameter result is passed by reference, it requires an argument of type REAL but got INT

    warning[E067]: Implicit downcast from 'REAL' to 'INT'.
       ┌─ <internal>:20:17
       │
    20 │                 result => i1
       │                 ^^^^^^ Implicit downcast from 'REAL' to 'INT'.

    warning[E163]: Implicit conversion from 'REAL' to 'INT' truncates the value.
       ┌─ <internal>:20:17
       │
    20 │                 result => i1
       │                 ^^^^^^ Implicit conversion from 'REAL' to 'INT' truncates the value.
    ");
}

#[test]
fn incomplete_hardware_address_in_function_is_rejected() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION foo : DINT
        VAR
            flag AT %I* : BOOL;
        END_VAR
        END_FUNCTION
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E136]: Incomplete hardware address `AT %I*` is not allowed in `FUNCTION` or `METHOD`; only `PROGRAM`, `FUNCTION_BLOCK`, and `VAR_GLOBAL` may declare these
      ┌─ <internal>:4:13
      │
    4 │             flag AT %I* : BOOL;
      │             ^^^^^^^^^^^ Incomplete hardware address `AT %I*` is not allowed in `FUNCTION` or `METHOD`; only `PROGRAM`, `FUNCTION_BLOCK`, and `VAR_GLOBAL` may declare these
    ");
}

#[test]
fn incomplete_hardware_address_in_method_is_rejected() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK fb
            METHOD m
            VAR
                flag AT %I* : BOOL;
            END_VAR
            END_METHOD
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E136]: Incomplete hardware address `AT %I*` is not allowed in `FUNCTION` or `METHOD`; only `PROGRAM`, `FUNCTION_BLOCK`, and `VAR_GLOBAL` may declare these
      ┌─ <internal>:5:17
      │
    5 │                 flag AT %I* : BOOL;
      │                 ^^^^^^^^^^^ Incomplete hardware address `AT %I*` is not allowed in `FUNCTION` or `METHOD`; only `PROGRAM`, `FUNCTION_BLOCK`, and `VAR_GLOBAL` may declare these
    ");
}

#[test]
fn incomplete_hardware_address_in_function_block_is_clean() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK fb
        VAR
            flag AT %I* : BOOL;
        END_VAR
        END_FUNCTION_BLOCK
        "#,
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn incomplete_hardware_address_in_program_is_clean() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM prg
        VAR
            flag AT %I* : BOOL;
        END_VAR
        END_PROGRAM

        VAR_CONFIG
            prg.flag AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn incomplete_hardware_address_in_var_global_is_clean() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        VAR_GLOBAL
            flag AT %I* : BOOL;
        END_VAR

        VAR_CONFIG
            flag AT %IX1.0 : BOOL;
        END_VAR
        "#,
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn function_and_method_parameters_do_not_trip_template_address_check() {
    // Parameters never carry an `AT` address, so the template-address check
    // must skip them silently — even inside FUNCTION / METHOD bodies where
    // a template-addressed local would be rejected.
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION foo : DINT
        VAR_INPUT
            in1 : BOOL;
        END_VAR
        VAR_OUTPUT
            out1 : BOOL;
        END_VAR
        VAR_IN_OUT
            io1 : BOOL;
        END_VAR
        END_FUNCTION

        FUNCTION_BLOCK fb
            METHOD m : DINT
            VAR_INPUT
                in1 : BOOL;
            END_VAR
            VAR_OUTPUT
                out1 : BOOL;
            END_VAR
            END_METHOD
        END_FUNCTION_BLOCK
        "#,
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn fb_var_temp_is_not_visible_inside_method() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK Bug
        VAR_TEMP
            scratch : BOOL;
        END_VAR
        METHOD PUBLIC DoIt
            scratch := TRUE;
        END_METHOD
        END_FUNCTION_BLOCK
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E137]: `scratch` is a VAR_TEMP of `Bug` and is not visible inside its METHODs
      ┌─ <internal>:7:13
      │
    4 │             scratch : BOOL;
      │             ------- see also
      ·
    7 │             scratch := TRUE;
      │             ^^^^^^^ `scratch` is a VAR_TEMP of `Bug` and is not visible inside its METHODs
    ");
}

#[test]
fn fb_var_temp_visible_inside_fb_body_and_actions() {
    // VAR_TEMP on a FUNCTION_BLOCK remains accessible from the FB body itself and
    // from its ACTIONs (which share the FB's stack frame). Only METHODs are blocked.
    let diagnostics = parse_and_validate_buffered(
        r#"
        FUNCTION_BLOCK Bug
        VAR_TEMP
            scratch : BOOL;
        END_VAR
        scratch := TRUE;
        END_FUNCTION_BLOCK

        ACTIONS Bug
            ACTION DoIt
                scratch := FALSE;
            END_ACTION
        END_ACTIONS
        "#,
    );

    assert!(diagnostics.is_empty(), "expected clean diagnostics, got:\n{diagnostics}");
}

#[test]
fn typed_literal_initializers_are_validated_against_the_cast_type() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        PROGRAM mainProg
        VAR
            dintFromBool : DINT := DINT#TRUE;
            dintFromReal : DINT := DINT#1.5;
            realFromBool : REAL := REAL#TRUE;
            boolFromInt : BOOL := BOOL#5;
            validDint : DINT := DINT#5;
            validReal : REAL := REAL#1.5;
            validBool : BOOL := BOOL#TRUE;
            validBoolFromInt : BOOL := BOOL#1;
        END_VAR
        END_PROGRAM
        "#,
    );

    assert_snapshot!(diagnostics, @r#"
    warning[E039]: This will overflow for type BOOL
      ┌─ <internal>:7:40
      │
    7 │             boolFromInt : BOOL := BOOL#5;
      │                                        ^ This will overflow for type BOOL

    error[E054]: Literal true is not compatible to DINT
      ┌─ <internal>:4:36
      │
    4 │             dintFromBool : DINT := DINT#TRUE;
      │                                    ^^^^^^^^^ Literal true is not compatible to DINT

    error[E033]: Unresolved constant `dintFromBool` variable: Expected integer value, found LiteralBool { value: true }
      ┌─ <internal>:4:36
      │
    4 │             dintFromBool : DINT := DINT#TRUE;
      │                                    ^^^^^^^^^ Unresolved constant `dintFromBool` variable: Expected integer value, found LiteralBool { value: true }

    error[E054]: Literal 1.5 is not compatible to DINT
      ┌─ <internal>:5:36
      │
    5 │             dintFromReal : DINT := DINT#1.5;
      │                                    ^^^^^^^^ Literal 1.5 is not compatible to DINT

    error[E033]: Unresolved constant `dintFromReal` variable: Expected integer value, found LiteralReal { value: "1.5" }
      ┌─ <internal>:5:36
      │
    5 │             dintFromReal : DINT := DINT#1.5;
      │                                    ^^^^^^^^ Unresolved constant `dintFromReal` variable: Expected integer value, found LiteralReal { value: "1.5" }

    error[E054]: Literal true is not compatible to REAL
      ┌─ <internal>:6:36
      │
    6 │             realFromBool : REAL := REAL#TRUE;
      │                                    ^^^^^^^^^ Literal true is not compatible to REAL

    error[E033]: Unresolved constant `realFromBool` variable: Expected floating point type, got: Some(LiteralBool { value: true })
      ┌─ <internal>:6:36
      │
    6 │             realFromBool : REAL := REAL#TRUE;
      │                                    ^^^^^^^^^ Unresolved constant `realFromBool` variable: Expected floating point type, got: Some(LiteralBool { value: true })

    error[E053]: Literal 5 out of range (BOOL)
      ┌─ <internal>:7:35
      │
    7 │             boolFromInt : BOOL := BOOL#5;
      │                                   ^^^^^^ Literal 5 out of range (BOOL)
    "#);
}

#[test]
fn initializers_with_incompatible_types_are_reported() {
    let diagnostics = parse_and_validate_buffered(
        r#"
        TYPE MyStruct : STRUCT
            member : STRING := 3;
        END_STRUCT END_TYPE

        VAR_GLOBAL
            gInt : DINT := 'abc';
        END_VAR

        FUNCTION_BLOCK MyFb
        VAR
            fbStr : WSTRING := 3;
        END_VAR
        END_FUNCTION_BLOCK

        PROGRAM mainProg
        VAR
            str : STRING := 3;
            strFromReal : STRING := 3.5;
            strFromBool : STRING := TRUE;
            int : INT := 'abc';
            dintFromBool : DINT := TRUE;
            boolFromInt : BOOL := 5;
            validStr : STRING := 'abc';
            validBool : BOOL := 1;
            validInt : DINT := 3;
            validReal : LREAL := 3;
            validStruct : MyStruct := (member := 'abc');
            validArray : ARRAY[0..1] OF DINT := [1, 2];
            validFb : MyFb;
        END_VAR
        END_PROGRAM
        "#,
    );

    assert_snapshot!(diagnostics, @"
    warning[E039]: This will overflow for type BOOL
       ┌─ <internal>:23:35
       │
    23 │             boolFromInt : BOOL := 5;
       │                                   ^ This will overflow for type BOOL

    error[E037]: Invalid assignment: cannot assign 'DINT' to 'WSTRING'
       ┌─ <internal>:12:32
       │
    12 │             fbStr : WSTRING := 3;
       │                                ^ Invalid assignment: cannot assign 'DINT' to 'WSTRING'

    error[E037]: Invalid assignment: cannot assign 'DINT' to 'STRING'
       ┌─ <internal>:18:29
       │
    18 │             str : STRING := 3;
       │                             ^ Invalid assignment: cannot assign 'DINT' to 'STRING'

    error[E037]: Invalid assignment: cannot assign 'REAL' to 'STRING'
       ┌─ <internal>:19:37
       │
    19 │             strFromReal : STRING := 3.5;
       │                                     ^^^ Invalid assignment: cannot assign 'REAL' to 'STRING'

    error[E037]: Invalid assignment: cannot assign 'BOOL' to 'STRING'
       ┌─ <internal>:20:37
       │
    20 │             strFromBool : STRING := TRUE;
       │                                     ^^^^ Invalid assignment: cannot assign 'BOOL' to 'STRING'

    error[E037]: Invalid assignment: cannot assign 'STRING' to 'INT'
       ┌─ <internal>:21:26
       │
    21 │             int : INT := 'abc';
       │                          ^^^^^ Invalid assignment: cannot assign 'STRING' to 'INT'

    error[E037]: Invalid assignment: cannot assign 'BOOL' to 'DINT'
       ┌─ <internal>:22:36
       │
    22 │             dintFromBool : DINT := TRUE;
       │                                    ^^^^ Invalid assignment: cannot assign 'BOOL' to 'DINT'

    error[E037]: Invalid assignment: cannot assign the value 5 to 'BOOL'
       ┌─ <internal>:23:35
       │
    23 │             boolFromInt : BOOL := 5;
       │                                   ^ Invalid assignment: cannot assign the value 5 to 'BOOL'

    error[E037]: Invalid assignment: cannot assign 'DINT' to 'STRING'
      ┌─ <internal>:3:32
      │
    3 │             member : STRING := 3;
      │                                ^ Invalid assignment: cannot assign 'DINT' to 'STRING'

    error[E037]: Invalid assignment: cannot assign 'STRING' to 'DINT'
      ┌─ <internal>:7:28
      │
    7 │             gInt : DINT := 'abc';
      │                            ^^^^^ Invalid assignment: cannot assign 'STRING' to 'DINT'
    ");
}

#[test]
fn bool_initializers_reject_constant_values_other_than_zero_or_one() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            cTwo : INT := 2;
        END_VAR

        TYPE MyStruct : STRUCT
            a : BOOL;
        END_STRUCT END_TYPE

        FUNCTION foo : BOOL
        VAR_INPUT
            x : BOOL := 1 + 1;
        END_VAR
        END_FUNCTION

        PROGRAM mainProg
        VAR
            fromConstant : BOOL := cTwo;
            fromElement : ARRAY[0..1] OF BOOL := [0, INT#2];
            fromMember : MyStruct := (a := INT#3);
            validConstant : BOOL := INT#1;
        END_VAR
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E039]: This will overflow for type BOOL
       ┌─ <internal>:12:25
       │
    12 │             x : BOOL := 1 + 1;
       │                         ^^^^^ This will overflow for type BOOL

    error[E037]: Invalid assignment: cannot assign the value 2 to 'BOOL'
       ┌─ <internal>:12:25
       │
    12 │             x : BOOL := 1 + 1;
       │                         ^^^^^ Invalid assignment: cannot assign the value 2 to 'BOOL'

    error[E037]: Invalid assignment: cannot assign the value 2 to 'BOOL'
       ┌─ <internal>:18:36
       │
    18 │             fromConstant : BOOL := cTwo;
       │                                    ^^^^ Invalid assignment: cannot assign the value 2 to 'BOOL'

    error[E037]: Invalid assignment: cannot assign the value 2 to 'BOOL'
       ┌─ <internal>:19:54
       │
    19 │             fromElement : ARRAY[0..1] OF BOOL := [0, INT#2];
       │                                                      ^^^^^ Invalid assignment: cannot assign the value 2 to 'BOOL'

    error[E037]: Invalid assignment: cannot assign the value 3 to 'BOOL'
       ┌─ <internal>:20:39
       │
    20 │             fromMember : MyStruct := (a := INT#3);
       │                                       ^^^^^^^^^^ Invalid assignment: cannot assign the value 3 to 'BOOL'

    warning[E067]: Implicit downcast from 'INT' to 'BOOL'.
       ┌─ <internal>:21:37
       │
    21 │             validConstant : BOOL := INT#1;
       │                                     ^^^^^ Implicit downcast from 'INT' to 'BOOL'.

    warning[E165]: Implicit conversion from 'INT' to 'BOOL' mixes BOOL with a numeric type.
       ┌─ <internal>:21:37
       │
    21 │             validConstant : BOOL := INT#1;
       │                                     ^^^^^ Implicit conversion from 'INT' to 'BOOL' mixes BOOL with a numeric type.
    ");
}

#[test]
fn bool_temp_initializer_reports_a_constant_value_once() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM mainProg
        VAR_TEMP
            t : BOOL := INT#2;
        END_VAR
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"
    error[E037]: Invalid assignment: cannot assign the value 2 to 'BOOL'
      ┌─ <internal>:4:25
      │
    4 │             t : BOOL := INT#2;
      │                         ^^^^^ Invalid assignment: cannot assign the value 2 to 'BOOL'
    ");
}

#[test]
fn constant_of_a_subrange_type_overflows_its_base_type() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE Percent : SINT(-100..100); END_TYPE
        VAR_GLOBAL CONSTANT
            fits : Percent := 100;
            overflows : Percent := 300;
        END_VAR
        ",
    );

    assert_snapshot!(diagnostics, @r"
    warning[E039]: This will overflow for type SINT
      ┌─ <internal>:5:36
      │
    5 │             overflows : Percent := 300;
      │                                    ^^^ This will overflow for type SINT

    warning[E067]: Implicit downcast from 'UINT' to 'Percent'.
      ┌─ <internal>:5:36
      │
    5 │             overflows : Percent := 300;
      │                                    ^^^ Implicit downcast from 'UINT' to 'Percent'.
    ");
}

#[test]
fn resolved_value_that_the_declared_type_does_not_hold_overflows() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            wide : INT := 300;
            reference : SINT := wide;
            parenthesized : SINT := (wide);
            negation : SINT := -wide;
            complement : WORD := NOT 0;
            fits : DINT := wide;
        END_VAR
        ",
    );

    assert_snapshot!(diagnostics, @r"
    warning[E039]: This will overflow for type SINT
      ┌─ <internal>:4:33
      │
    4 │             reference : SINT := wide;
      │                                 ^^^^ This will overflow for type SINT

    warning[E039]: This will overflow for type SINT
      ┌─ <internal>:5:37
      │
    5 │             parenthesized : SINT := (wide);
      │                                     ^^^^^^ This will overflow for type SINT

    warning[E039]: This will overflow for type SINT
      ┌─ <internal>:6:32
      │
    6 │             negation : SINT := -wide;
      │                                ^^^^^ This will overflow for type SINT

    warning[E067]: Implicit downcast from 'INT' to 'SINT'.
      ┌─ <internal>:4:33
      │
    4 │             reference : SINT := wide;
      │                                 ^^^^ Implicit downcast from 'INT' to 'SINT'.

    warning[E067]: Implicit downcast from 'INT' to 'SINT'.
      ┌─ <internal>:5:37
      │
    5 │             parenthesized : SINT := (wide);
      │                                     ^^^^^^ Implicit downcast from 'INT' to 'SINT'.

    warning[E067]: Implicit downcast from 'INT' to 'SINT'.
      ┌─ <internal>:6:33
      │
    6 │             negation : SINT := -wide;
      │                                 ^^^^ Implicit downcast from 'INT' to 'SINT'.

    warning[E160]: Implicit conversion from 'SINT' to 'WORD' may change the sign.
      ┌─ <internal>:7:34
      │
    7 │             complement : WORD := NOT 0;
      │                                  ^^^^^ Implicit conversion from 'SINT' to 'WORD' may change the sign.
    ");
}

#[test]
fn negative_result_of_unsigned_operands_is_no_constant_value() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            cu : USINT := 200;
            difference : LINT := UDINT#0 - UDINT#1;
            bit_string : LINT := BYTE#0 - BYTE#1;
            literal_operand : LINT := 0 - UDINT#1;
            constant_operand : LINT := USINT#100 - cu;
            parenthesized : LINT := (UDINT#0 - UDINT#1);
            last_operation : LINT := USINT#250 - cu - cu;
            operand_of_an_operation : LINT := (UDINT#1 - UDINT#2) + 5;
            elements : ARRAY[0..1] OF LINT := [1, UDINT#0 - UDINT#1];
            signed_operand : LINT := UDINT#2 * DINT#-1;
            negation : LINT := -UDINT#1;
            untyped : LINT := 5 - 10;
        END_VAR

        VAR_GLOBAL
            variable : LINT := UDINT#0 - UDINT#1;
        END_VAR

        FUNCTION main : DINT
        VAR CONSTANT
            local : LINT := UDINT#0 - UDINT#1;
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E033]: Unresolved constant `local` variable: A negative result of unsigned operands is no constant value
       ┌─ <internal>:23:29
       │
    23 │             local : LINT := UDINT#0 - UDINT#1;
       │                             ^^^^^^^^^^^^^^^^^ Unresolved constant `local` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `difference` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:4:34
      │
    4 │             difference : LINT := UDINT#0 - UDINT#1;
      │                                  ^^^^^^^^^^^^^^^^^ Unresolved constant `difference` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `bit_string` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:5:34
      │
    5 │             bit_string : LINT := BYTE#0 - BYTE#1;
      │                                  ^^^^^^^^^^^^^^^ Unresolved constant `bit_string` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `literal_operand` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:6:39
      │
    6 │             literal_operand : LINT := 0 - UDINT#1;
      │                                       ^^^^^^^^^^^ Unresolved constant `literal_operand` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `constant_operand` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:7:40
      │
    7 │             constant_operand : LINT := USINT#100 - cu;
      │                                        ^^^^^^^^^^^^^^ Unresolved constant `constant_operand` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `parenthesized` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:8:38
      │
    8 │             parenthesized : LINT := (UDINT#0 - UDINT#1);
      │                                      ^^^^^^^^^^^^^^^^^ Unresolved constant `parenthesized` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `last_operation` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:9:38
      │
    9 │             last_operation : LINT := USINT#250 - cu - cu;
      │                                      ^^^^^^^^^^^^^^^^^^^ Unresolved constant `last_operation` variable: A negative result of unsigned operands is no constant value

    warning[E161]: Operand of type 'UDINT' is converted to 'DINT', which may change its sign.
       ┌─ <internal>:12:38
       │
    12 │             signed_operand : LINT := UDINT#2 * DINT#-1;
       │                                      ^^^^^^^ Operand of type 'UDINT' is converted to 'DINT', which may change its sign.
    ");
}

#[test]
fn operands_of_derived_types_are_judged_by_their_base_type() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE Alias : UDINT; END_TYPE
        TYPE Percent : UDINT(0..100); END_TYPE
        TYPE Color : (red := 1, green := 2) UDINT; END_TYPE
        TYPE SignedColor : (blue := 1, yellow := 2) DINT; END_TYPE

        VAR_GLOBAL CONSTANT
            ten : UDINT := 10;
            alias : Alias := 5;
            percent : Percent := 5;
            highest : LINT := 9223372036854775807;
            alias_operand : LINT := alias - ten;
            subrange_operand : LINT := percent - ten;
            enum_operand : LINT := Color.red - ten;
            signed_enum_operand : LINT := SignedColor.blue - ten;
            signed_constant_operand : ULINT := highest + 1;
        END_VAR
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E033]: Unresolved constant `alias_operand` variable: A negative result of unsigned operands is no constant value
       ┌─ <internal>:12:37
       │
    12 │             alias_operand : LINT := alias - ten;
       │                                     ^^^^^^^^^^^ Unresolved constant `alias_operand` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `subrange_operand` variable: A negative result of unsigned operands is no constant value
       ┌─ <internal>:13:40
       │
    13 │             subrange_operand : LINT := percent - ten;
       │                                        ^^^^^^^^^^^^^ Unresolved constant `subrange_operand` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `enum_operand` variable: A negative result of unsigned operands is no constant value
       ┌─ <internal>:14:36
       │
    14 │             enum_operand : LINT := Color.red - ten;
       │                                    ^^^^^^^^^^^^^^^ Unresolved constant `enum_operand` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `signed_constant_operand` variable: A result out of the 64-bit range of its type is no constant value
       ┌─ <internal>:16:48
       │
    16 │             signed_constant_operand : ULINT := highest + 1;
       │                                                ^^^^^^^^^^^ Unresolved constant `signed_constant_operand` variable: A result out of the 64-bit range of its type is no constant value
    ");
}

#[test]
fn constants_of_a_pou_are_checked_for_a_constant_value() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK Block
        VAR CONSTANT
            five : UDINT := 5;
            in_block : LINT := five - UDINT#10;
        END_VAR

        METHOD run
        VAR CONSTANT
            in_method : LINT := five - UDINT#10;
        END_VAR
        END_METHOD
        END_FUNCTION_BLOCK

        PROGRAM mainProg
        VAR CONSTANT
            in_program : LINT := UDINT#5 - UDINT#10;
        END_VAR
        VAR
            variable : LINT := UDINT#5 - UDINT#10;
        END_VAR
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E033]: Unresolved constant `in_block` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:5:32
      │
    5 │             in_block : LINT := five - UDINT#10;
      │                                ^^^^^^^^^^^^^^^ Unresolved constant `in_block` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `in_method` variable: A negative result of unsigned operands is no constant value
       ┌─ <internal>:10:33
       │
    10 │             in_method : LINT := five - UDINT#10;
       │                                 ^^^^^^^^^^^^^^^ Unresolved constant `in_method` variable: A negative result of unsigned operands is no constant value

    error[E033]: Unresolved constant `in_program` variable: A negative result of unsigned operands is no constant value
       ┌─ <internal>:17:34
       │
    17 │             in_program : LINT := UDINT#5 - UDINT#10;
       │                                  ^^^^^^^^^^^^^^^^^^ Unresolved constant `in_program` variable: A negative result of unsigned operands is no constant value
    ");
}

#[test]
fn result_out_of_the_64_bit_range_is_no_constant_value() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            above_lint : LINT := LINT#9223372036854775807 + 1;
            below_lint : LINT := LINT#-9223372036854775807 - 2;
            above_ulint : ULINT := ULINT#18446744073709551615 + ULINT#1;
            literals_above_ulint : ULINT := 18446744073709551615 + 1;
            in_range : LINT := DINT#2147483647 + DINT#1;
            literals_above_lint : ULINT := 9223372036854775807 + 1;
            literal_product : ULINT := 2 * 9223372036854775807;
            literal_bit_string : LWORD := 16#FFFFFFFF00000000 + 16#FF;
            literal_and_unsigned : ULINT := 9223372036854775807 + c5;
            c5 : UDINT := 5;
        END_VAR

        VAR_GLOBAL
            variable : LINT := LINT#9223372036854775807 + 1;
        END_VAR
        ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E039]: This will overflow for type LINT
      ┌─ <internal>:3:34
      │
    3 │             above_lint : LINT := LINT#9223372036854775807 + 1;
      │                                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type LINT

    warning[E039]: This will overflow for type LINT
      ┌─ <internal>:4:34
      │
    4 │             below_lint : LINT := LINT#-9223372036854775807 - 2;
      │                                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type LINT

    warning[E039]: This will overflow for type ULINT
      ┌─ <internal>:5:36
      │
    5 │             above_ulint : ULINT := ULINT#18446744073709551615 + ULINT#1;
      │                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type ULINT

    warning[E039]: This will overflow for type ULINT
      ┌─ <internal>:6:45
      │
    6 │             literals_above_ulint : ULINT := 18446744073709551615 + 1;
      │                                             ^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type ULINT

    warning[E039]: This will overflow for type LINT
       ┌─ <internal>:16:32
       │
    16 │             variable : LINT := LINT#9223372036854775807 + 1;
       │                                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type LINT

    error[E033]: Unresolved constant `above_lint` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:3:34
      │
    3 │             above_lint : LINT := LINT#9223372036854775807 + 1;
      │                                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `above_lint` variable: A result out of the 64-bit range of its type is no constant value

    error[E033]: Unresolved constant `below_lint` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:4:34
      │
    4 │             below_lint : LINT := LINT#-9223372036854775807 - 2;
      │                                  ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `below_lint` variable: A result out of the 64-bit range of its type is no constant value

    error[E033]: Unresolved constant `above_ulint` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:5:36
      │
    5 │             above_ulint : ULINT := ULINT#18446744073709551615 + ULINT#1;
      │                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `above_ulint` variable: A result out of the 64-bit range of its type is no constant value

    error[E033]: Unresolved constant `literals_above_ulint` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:6:45
      │
    6 │             literals_above_ulint : ULINT := 18446744073709551615 + 1;
      │                                             ^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `literals_above_ulint` variable: A result out of the 64-bit range of its type is no constant value
    ");
}

#[test]
fn negation_out_of_the_64_bit_range_is_no_constant_value() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            lowest : LINT := -9223372036854775807 - 1;
            negated_lowest : LINT := -lowest;
            negated_operation : ULINT := -(LINT#-9223372036854775807 - 1);
            in_range : LINT := -(lowest + 1);
            negated_literal : ULINT := 9223372036854775807 - -(1);
            negated_unsigned : LINT := -(UDINT#5);
        END_VAR

        VAR_GLOBAL
            variable : LINT := -lowest;
        END_VAR
        ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E039]: This will overflow for type LINT
      ┌─ <internal>:4:38
      │
    4 │             negated_lowest : LINT := -lowest;
      │                                      ^^^^^^^ This will overflow for type LINT

    warning[E039]: This will overflow for type LINT
       ┌─ <internal>:12:32
       │
    12 │             variable : LINT := -lowest;
       │                                ^^^^^^^ This will overflow for type LINT

    error[E033]: Unresolved constant `negated_lowest` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:4:38
      │
    4 │             negated_lowest : LINT := -lowest;
      │                                      ^^^^^^^ Unresolved constant `negated_lowest` variable: A result out of the 64-bit range of its type is no constant value

    error[E033]: Unresolved constant `negated_operation` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:5:42
      │
    5 │             negated_operation : ULINT := -(LINT#-9223372036854775807 - 1);
      │                                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `negated_operation` variable: A result out of the 64-bit range of its type is no constant value

    warning[E160]: Implicit conversion from 'LINT' to 'ULINT' may change the sign.
      ┌─ <internal>:5:42
      │
    5 │             negated_operation : ULINT := -(LINT#-9223372036854775807 - 1);
      │                                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Implicit conversion from 'LINT' to 'ULINT' may change the sign.

    warning[E160]: Implicit conversion from 'SINT' to 'ULINT' may change the sign.
      ┌─ <internal>:7:62
      │
    7 │             negated_literal : ULINT := 9223372036854775807 - -(1);
      │                                                              ^^^^ Implicit conversion from 'SINT' to 'ULINT' may change the sign.
    ");
}

#[test]
fn last_bitwise_operation_is_checked_for_a_constant_value() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            above_ulint : ULINT := (ULINT#18446744073709551615 + ULINT#1) OR ULINT#1;
            negative_unsigned : ULINT := (UDINT#0 - UDINT#1) OR UDINT#1;
            in_range : ULINT := ULINT#18446744073709551615 OR ULINT#1;
            cut_operand : BYTE := (BYTE#0 - BYTE#1) AND BYTE#255;
            bit_strings : WORD := WORD#16#FF00 XOR WORD#16#0FF0;
            booleans : BOOL := TRUE XOR FALSE;
        END_VAR
        ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E039]: This will overflow for type ULINT
      ┌─ <internal>:3:36
      │
    3 │             above_ulint : ULINT := (ULINT#18446744073709551615 + ULINT#1) OR ULINT#1;
      │                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type ULINT

    error[E033]: Unresolved constant `above_ulint` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:3:36
      │
    3 │             above_ulint : ULINT := (ULINT#18446744073709551615 + ULINT#1) OR ULINT#1;
      │                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `above_ulint` variable: A result out of the 64-bit range of its type is no constant value

    error[E033]: Unresolved constant `negative_unsigned` variable: A negative result of unsigned operands is no constant value
      ┌─ <internal>:4:42
      │
    4 │             negative_unsigned : ULINT := (UDINT#0 - UDINT#1) OR UDINT#1;
      │                                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `negative_unsigned` variable: A negative result of unsigned operands is no constant value
    ");
}

#[test]
fn negation_of_a_typed_operand_is_a_signed_operand() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            five : UDINT := 5;
            negated_unsigned : LINT := 9223372036854775807 - (-UDINT#1);
            negated_constant : LINT := 9223372036854775807 - (-five);
            negated_literal : LINT := 9223372036854775806 - -(1);
            in_range : LINT := 5 - (-(UDINT#1 + 2));
            bitwise : LINT := 9223372036854775807 OR (-UDINT#1);
        END_VAR
        ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E039]: This will overflow for type LINT
      ┌─ <internal>:4:40
      │
    4 │             negated_unsigned : LINT := 9223372036854775807 - (-UDINT#1);
      │                                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type LINT

    warning[E039]: This will overflow for type LINT
      ┌─ <internal>:5:40
      │
    5 │             negated_constant : LINT := 9223372036854775807 - (-five);
      │                                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ This will overflow for type LINT

    error[E033]: Unresolved constant `negated_unsigned` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:4:40
      │
    4 │             negated_unsigned : LINT := 9223372036854775807 - (-UDINT#1);
      │                                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `negated_unsigned` variable: A result out of the 64-bit range of its type is no constant value

    error[E033]: Unresolved constant `negated_constant` variable: A result out of the 64-bit range of its type is no constant value
      ┌─ <internal>:5:40
      │
    5 │             negated_constant : LINT := 9223372036854775807 - (-five);
      │                                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Unresolved constant `negated_constant` variable: A result out of the 64-bit range of its type is no constant value
    ");
}
