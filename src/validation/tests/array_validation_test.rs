use insta::assert_snapshot;

use crate::test_utils::tests::parse_and_validate_buffered;

#[test]
fn array_access_validation() {
    let diagnostics = parse_and_validate_buffered(
        "
            VAR_GLOBAL CONSTANT
                start : INT := 1;
                end : INT := 2;
            END_VAR

            PROGRAM prg
            VAR
                multi : ARRAY[0..1,2..3] OF INT;
                nested : ARRAY[0..1] OF ARRAY[2..3] OF INT;
                arr : ARRAY[0..1] OF INT;
                negative_start : ARRAY[-2..2] OF INT;
                negative : ARRAY[-3..-1] OF INT;
                const : ARRAY[start..end] OF INT;
                int_ref : INT;
                string_ref : STRING;
            END_VAR

            // valid
            multi[0,3];
            nested[1][3];
            arr[1];
            negative_start[-1];
            negative[-2];
            const[1];
            arr[int_ref];

            // invalid
            multi[1,4]; // out of range
            nested[1][4]; // out of range
            arr[3]; // out of range
            negative_start[-4]; // out of range
            negative[-4]; // out of range
            const[3]; // out of range
            arr[string_ref]; // invalid type for array access
            int_ref[1]; // not an array
            END_PROGRAM
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn pointer_index_access_validation() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION_BLOCK fb
            METHOD foo
            END_METHOD
        END_FUNCTION_BLOCK

        FUNCTION main
        VAR
            p : POINTER TO BYTE;
            typed : REF_TO DINT;
            method_pointer : __FPOINTER fb.foo;
            index : INT;
            text : STRING;
            ratio : REAL;
            flag : BYTE;
            value : DINT;
        END_VAR

            // valid
            flag := p[0];
            p[-1] := flag;
            p[index + 1] := flag;
            value := typed[index];

            // invalid
            flag := p[1, 2]; // one dimension only
            flag := p[ratio]; // invalid type for the index
            text := typed[0]; // the element has the type of the target
            value[1]; // not a pointer
            method_pointer[1]; // a function is no element
        END_FUNCTION
        ",
    );

    assert_snapshot!(&diagnostics, @r"
    error[E045]: Expected array access with 1 dimensions, found 2
       ┌─ <internal>:26:23
       │
    26 │             flag := p[1, 2]; // one dimension only
       │                       ^^^^ Expected array access with 1 dimensions, found 2

    error[E059]: Invalid type REAL for array access. Only variables of Integer types are allowed to access an array
       ┌─ <internal>:27:23
       │
    27 │             flag := p[ratio]; // invalid type for the index
       │                       ^^^^^ Invalid type REAL for array access. Only variables of Integer types are allowed to access an array

    error[E037]: Invalid assignment: cannot assign 'DINT' to 'STRING'
       ┌─ <internal>:28:13
       │
    28 │             text := typed[0]; // the element has the type of the target
       │             ^^^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'DINT' to 'STRING'

    error[E059]: Invalid type DINT for array access. Only variables of Array or Pointer types are allowed
       ┌─ <internal>:29:19
       │
    29 │             value[1]; // not a pointer
       │                   ^ Invalid type DINT for array access. Only variables of Array or Pointer types are allowed

    error[E059]: Invalid type __main_method_pointer for array access. Only variables of Array or Pointer types are allowed
       ┌─ <internal>:30:28
       │
    30 │             method_pointer[1]; // a function is no element
       │                            ^ Invalid type __main_method_pointer for array access. Only variables of Array or Pointer types are allowed
    ");
}

#[test]
fn array_initialization_validation() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            arr         : ARRAY[1..2] OF DINT;
            arr2        : ARRAY[1..2] OF DINT := 1, 2;                                              // Missing `[`
            arr3        : ARRAY[1..2] OF myStruct := ((var1 := 1), (var1 := 2, var2 := (1, 2)));    // Missing `[`
            arr4        : ARRAY[1..2] OF myStruct := ((var1 := 1), (var1 := 2, var2 := 1, 2));      // Missing `[`
            arr_init    : ARRAY[1..2] OF DINT := (1, 2);                                            // Missing `[`
            x           : myStruct;
            y           : myStruct := (var1 := 1, var2 := 3, 4);                                    // Missing `[`
        END_VAR
            arr := 1, 2;                                                                            // Missing `[`
            arr := (1, 2);                                                                          // Missing `[`
            arr := (arr_init); // valid
            x   := (var1 := 1, var2 := 3, 4);                                                       // Missing `[`
            x   := (var1 := 1, var2 := arr_init); // valid
        END_FUNCTION

        TYPE myStruct : STRUCT
                var1 : DINT;
                var2 : ARRAY[1..2] OF DINT;
            END_STRUCT
        END_TYPE
       ",
    );

    assert_snapshot!(&diagnostics);
}

#[test]
fn array_access_dimension_mismatch() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION fn : DINT
            VAR_INPUT {ref}
                arr : ARRAY[0..5] OF DINT;
                vla : ARRAY[*] OF DINT;
            END_VAR

            // Valid
            arr[0] := 1;
            vla[0] := 1;

            // Invalid
            arr[0, 1] := 1;
            vla[0, 1] := 1;
            arr[0, 1, 2] := 1;
            vla[0, 1, 2] := 1;
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn array_bounds_must_be_integer() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM p
        VAR
            bool_bounds   : ARRAY[FALSE .. TRUE] OF INT;
            real_bounds   : ARRAY[1.5 .. 3.5] OF INT;
            string_bounds : ARRAY['a' .. 'z'] OF INT;
            time_bounds   : ARRAY[T#0s .. T#1s] OF INT;
            mixed         : ARRAY[0 .. 5, FALSE .. TRUE] OF INT;
            valid         : ARRAY[0 .. 10] OF INT;
        END_VAR
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E008]: Invalid type 'BOOL' for array bounds. Only integer types are allowed
      ┌─ <internal>:4:35
      │
    4 │             bool_bounds   : ARRAY[FALSE .. TRUE] OF INT;
      │                                   ^^^^^ Invalid type 'BOOL' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'BOOL' for array bounds. Only integer types are allowed
      ┌─ <internal>:4:44
      │
    4 │             bool_bounds   : ARRAY[FALSE .. TRUE] OF INT;
      │                                            ^^^^ Invalid type 'BOOL' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'REAL' for array bounds. Only integer types are allowed
      ┌─ <internal>:5:35
      │
    5 │             real_bounds   : ARRAY[1.5 .. 3.5] OF INT;
      │                                   ^^^ Invalid type 'REAL' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'REAL' for array bounds. Only integer types are allowed
      ┌─ <internal>:5:42
      │
    5 │             real_bounds   : ARRAY[1.5 .. 3.5] OF INT;
      │                                          ^^^ Invalid type 'REAL' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'STRING' for array bounds. Only integer types are allowed
      ┌─ <internal>:6:35
      │
    6 │             string_bounds : ARRAY['a' .. 'z'] OF INT;
      │                                   ^^^ Invalid type 'STRING' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'STRING' for array bounds. Only integer types are allowed
      ┌─ <internal>:6:42
      │
    6 │             string_bounds : ARRAY['a' .. 'z'] OF INT;
      │                                          ^^^ Invalid type 'STRING' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'TIME' for array bounds. Only integer types are allowed
      ┌─ <internal>:7:35
      │
    7 │             time_bounds   : ARRAY[T#0s .. T#1s] OF INT;
      │                                   ^^^^ Invalid type 'TIME' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'TIME' for array bounds. Only integer types are allowed
      ┌─ <internal>:7:43
      │
    7 │             time_bounds   : ARRAY[T#0s .. T#1s] OF INT;
      │                                           ^^^^ Invalid type 'TIME' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'BOOL' for array bounds. Only integer types are allowed
      ┌─ <internal>:8:43
      │
    8 │             mixed         : ARRAY[0 .. 5, FALSE .. TRUE] OF INT;
      │                                           ^^^^^ Invalid type 'BOOL' for array bounds. Only integer types are allowed

    error[E008]: Invalid type 'BOOL' for array bounds. Only integer types are allowed
      ┌─ <internal>:8:52
      │
    8 │             mixed         : ARRAY[0 .. 5, FALSE .. TRUE] OF INT;
      │                                                    ^^^^ Invalid type 'BOOL' for array bounds. Only integer types are allowed
    ");
}

#[test]
fn array_bounds_with_const_integer_variables_are_valid() {
    let diagnostics = parse_and_validate_buffered(
        "
        VAR_GLOBAL CONSTANT
            START_IDX : DINT := 1;
            END_IDX   : DINT := 3;
        END_VAR

        PROGRAM p
        VAR
            arr : ARRAY[START_IDX .. END_IDX] OF INT;
        END_VAR
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn array_bounds_must_be_constants() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            x : INT := 5;
            arr : ARRAY[1..x] OF INT;
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E117]: Only constants are allowed as array boundaries
      ┌─ <internal>:5:28
      │
    5 │             arr : ARRAY[1..x] OF INT;
      │                            ^ Only constants are allowed as array boundaries
    ");
}

#[test]
fn array_bounds_with_parenthesized_integer_literals_are_valid() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM p
        VAR
            arr : ARRAY[((1)) .. ((10))] OF INT;
        END_VAR
        END_PROGRAM
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn assignment_1d() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
            VAR
                arr         : ARRAY[1..5] OF DINT := [1, 2, 3, 4, 5, 6];
                arr_alt     : ARRAY[1..5] OF DINT := (1, 2, 3, 4, 5, 6);
            END_VAR

            arr := [1, 2, 3, 4];    // Valid
            arr := [1, 2, 3, 4, 5]; // Valid

            arr := (1, 2, 3, 4);
            arr := (1, 2, 3, 4, 5);
            arr := (1, 2, 3, 4, 5, 6);
            arr := [1, 2, 3, 4, 5, 6];
            arr := [1, 2, 3, 4, 5);
            arr := (1, 2, 3, 4, 5];
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn assignment_2d() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
            VAR
                arr             : ARRAY[1..2, 1..5] OF DINT := [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
                arr_alt         : ARRAY[1..2, 1..5] OF DINT := (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);

                arr_nested      : ARRAY[1..2] OF ARRAY[1..5] OF DINT := [ [1, 2, 3, 4, 5], [6, 7, 8, 9, 10], [11, 12, 13, 14, 15] ];
                arr_nested_alt  : ARRAY[1..2] OF ARRAY[1..5] OF DINT := ( [1, 2, 3, 4, 5], [6, 7, 8, 9, 10], [11, 12, 13, 14, 15] );
            END_VAR

            arr := [1, 2, 3, 4, 5, 6, 7, 8, 9];     // Valid
            arr := [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]; // Valid

            arr := (1, 2, 3, 4, 5, 6, 7, 8, 9);
            arr := (1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
            arr := (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11);
            arr := [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];

            arr_nested      := [ [1, 2, 3, 4, 5], [6, 7, 8, 9, 10] ]; // Valid
            arr_nested      := [ [1, 2, 3, 4, 5], [6, 7, 8, 9, 10], [11, 12, 13, 14, 15] ];
            arr_nested      := ( [1, 2, 3, 4, 5], [6, 7, 8, 9, 10], [11, 12, 13, 14, 15] );
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn assignment_3d() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
            VAR
                arr         : ARRAY[1..2, 1..2, 1..2] OF DINT := [1, 2, 3, 4, 5, 6, 7, 8, 9];
                arr_alt     : ARRAY[1..2, 1..2, 1..2] OF DINT := (1, 2, 3, 4, 5, 6, 7, 8, 9);

                arr_nested      : ARRAY[1..2] OF ARRAY[1..2] OF ARRAY[1..2] OF DINT := [ [[1, 2], [3, 4]], [[5, 6], [7, 8]], [[9, 10], [11, 12]] ];
                arr_nested_alt  : ARRAY[1..2] OF ARRAY[1..2] OF ARRAY[1..2] OF DINT := ( [[1, 2], [3, 4]], [[5, 6], [7, 8]], [[9, 10], [11, 12]] );
            END_VAR

            arr := [1, 2, 3, 4, 5, 6, 7];       // Valid
            arr := [1, 2, 3, 4, 5, 6, 7, 8];    // Valid

            arr := (1, 2, 3, 4, 5, 6, 7, 8);
            arr := (1, 2, 3, 4, 5, 6, 7, 8, 9);
            arr := [1, 2, 3, 4, 5, 6, 7, 8, 9];

            arr_nested := [ [[1, 2], [3, 4]], [[5, 6], [7, 8]] ]; // Valid
            arr_nested := [ [[1, 2], [3, 4]], [[5, 6], [7, 8]], [[9, 10], [11, 12]] ];
            arr_nested := ( [[1, 2], [3, 4]], [[5, 6], [7, 8]], [[9, 10], [11, 12]] );
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn assignment_structs() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE FOO : STRUCT
            idx : DINT;
            arr : ARRAY[1..2] OF BAR;
        END_STRUCT END_TYPE

        TYPE BAR : STRUCT
            arr : ARRAY[1..5] OF DINT;
        END_STRUCT END_TYPE

        FUNCTION main : DINT
            VAR
                foo_valid_0     : FOO := (idx := 0, arr := [(arr := [1, 2, 3, 4, 5])]);
                foo_valid_1     : FOO := (idx := 0, arr := [(arr := [1, 2, 3, 4, 5]), (arr := [1, 2, 3])]);
                foo_valid_2     : FOO := (idx := 0, arr := [(arr := [1, 2, 3, 4, 5]), (arr := [1, 2, 3, 4, 5])]);
                foo_valid_3     : FOO := (arr := [(arr := [1, 2, 3, 4, 5]), (arr := [1, 2, 3, 4, 5])], idx := 0);

                foo_invalid_0   : FOO := (idx := 0, arr := ((arr := (1, 2, 3, 4, 5)), (arr := (1, 2, 3, 4, 5))));
                foo_invalid_1   : FOO := (idx := 0, arr := ((arr := (1, 2, 3, 4, 5)), (arr := (1, 2, 3, 4, 5))));
            END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
#[ignore = "Needs to be re-checked"]
fn exceeding_size_structs() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE Foo : STRUCT
            idx: DINT;
            arr : ARRAY[1..2] OF Bar;
        END_STRUCT END_TYPE

        TYPE Bar : STRUCT
            arr : ARRAY[1..2] OF DINT;
        END_STRUCT END_TYPE

        FUNCTION main : DINT
            VAR
                arr_a : Foo := (
                    idx := 1,
                    arr := [(arr := [1, 2]), (arr := [3, 4]), (arr := [5, 6])]          // Invalid, because the outter `arr` can only store 2 elements
                );

                arr_b : ARRAY[1..2] OF Foo := (
                    [idx := 2, arr := [(arr := [1, 2, 3]),  (arr := [4, 5])]],          // Invalid because of the first inner `arr`
                    [idx := 3, arr := [(arr := [1, 2]),     (arr := [3, 4, 5])]],       // Invalid because of the second inner `arr`
                );

                arr_c : ARRAY[1..2] OF Foo := (                                         // Invalid because only 2 elements can be stored, but 3 are provided
                    (idx := 4, arr := [(arr := [1, 2, 3]),  (arr := [4, 5])]),          // Invalid because of the first inner `arr`
                    (idx := 5, arr := [(arr := [1, 2]),     (arr := [3, 4, 5])]),       // Invalid because of the second inner `arr`
                    (idx := 6, arr := [(arr := 2(0)),       (arr := 4(0))]),            // Invalid ebcause of the second inner `arr`
                );
            END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics)
}

#[test]
fn assignment_multiplied_statement() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
            VAR
                arr_1d : ARRAY[1..5] OF DINT := [6(0)];

                arr_2d : ARRAY[1..2, 1..5] OF DINT := [11(0)];
                arr_2d_nested : ARRAY[1..2] OF ARRAY[1..5] OF DINT := [11(0)];

                arr_3d : ARRAY[1..2, 1..2, 1..2] OF DINT := [9(0)];
                arr_3d_nested : ARRAY[1..2] OF ARRAY[1..2] OF ARRAY[1..2] OF DINT := [9(0)];
            END_VAR

            // Valid
            arr_1d := [5(0)];
            arr_2d := [10(0)];
            arr_2d_nested := [10(0)];
            arr_3d = [8(0)];
            arr_3d_nested := [8(0)];

            // Invalid
            arr_1d := [6(0)];
            arr_2d := [11(0)];
            arr_2d_nested := [11(0)];
            arr_3d := [9(0)];
            arr_3d_nested := [9(0)];
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn parenthesized_struct_initializers() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE foo : STRUCT
            idx : DINT;
            val : DINT;
        END_STRUCT END_TYPE

        FUNCTION main : DINT
            VAR
                foo_valid : ARRAY[1..2] OF foo := [(idx := 0, val := 0), (idx := 1, val := 1)];
                foo_invalid_a : ARRAY[1..2] OF foo := [idx := 0, val := 0, idx := 1, val := 1];     // Both initializers missing parens
                foo_invalid_b : ARRAY[1..2] OF foo := [idx := 0, val := 0, (idx := 1, val := 1)];   // First initializer missing parens
                foo_invalid_c : ARRAY[1..2] OF foo := [(idx := 0, val := 0), idx := 1, val := 1];   // Second initializer missing parens
                foo_invalid_d : ARRAY[1..2] OF foo := [idx := 0];
            END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn array_assignment_function_call() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION foo : ARRAY [0..3] OF USINT
            foo[0] := 0;
            foo[1] := 1;
            foo[2] := 2;
            foo[3] := 3;
        END_FUNCTION

        FUNCTION main : DINT
            VAR
                arr                 : ARRAY[0..3] OF USINT;
                arr_incorrect_size  : ARRAY[0..1] OF USINT;
            END_VAR

            arr                 := foo(); // We don't want a `... must be wrapped by []` error here
            arr_incorrect_size  := foo(); // We want a invalid size array error here
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn validate_ranges() {
    let diagnostics = parse_and_validate_buffered(
        r"
        FUNCTION foo
            VAR
                arr_A : ARRAY[1..-5] OF DINT;
                arr_B : ARRAY[1..5] OF ARRAY[1..-10] OF DINT;
                arr_C : ARRAY[1..-5] OF ARRAY[1..-10] OF DINT;
                arr_D : ARRAY[1..5, 1..-5] OF DINT;
            END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E097]: Invalid range `1..-5`, did you mean `-5..1`?
      ┌─ <internal>:4:17
      │
    4 │                 arr_A : ARRAY[1..-5] OF DINT;
      │                 ^^^^^ Invalid range `1..-5`, did you mean `-5..1`?

    error[E097]: Invalid range `1..-10`, did you mean `-10..1`?
      ┌─ <internal>:5:17
      │
    5 │                 arr_B : ARRAY[1..5] OF ARRAY[1..-10] OF DINT;
      │                 ^^^^^ Invalid range `1..-10`, did you mean `-10..1`?

    error[E097]: Invalid range `1..-5`, did you mean `-5..1`?
      ┌─ <internal>:6:17
      │
    6 │                 arr_C : ARRAY[1..-5] OF ARRAY[1..-10] OF DINT;
      │                 ^^^^^ Invalid range `1..-5`, did you mean `-5..1`?

    error[E097]: Invalid range `1..-10`, did you mean `-10..1`?
      ┌─ <internal>:6:17
      │
    6 │                 arr_C : ARRAY[1..-5] OF ARRAY[1..-10] OF DINT;
      │                 ^^^^^ Invalid range `1..-10`, did you mean `-10..1`?

    error[E097]: Invalid range `1..-5`, did you mean `-5..1`?
      ┌─ <internal>:7:17
      │
    7 │                 arr_D : ARRAY[1..5, 1..-5] OF DINT;
      │                 ^^^^^ Invalid range `1..-5`, did you mean `-5..1`?
    ");
}

#[test]
fn fewer_elements_1d() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            full    : ARRAY[1..5] OF DINT := [1, 2, 3, 4, 5];
            partial : ARRAY[1..5] OF DINT := [1, 2, 3];
            one     : ARRAY[1..5] OF DINT := [1];
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn fewer_elements_2d() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            flat_full    : ARRAY[1..2, 1..3] OF DINT := [1, 2, 3, 4, 5, 6];
            flat_partial : ARRAY[1..2, 1..3] OF DINT := [1, 2, 3];
            flat_one     : ARRAY[1..2, 1..3] OF DINT := [1];

            nested_full    : ARRAY[1..2] OF ARRAY[1..3] OF DINT := [[1, 2, 3], [4, 5, 6]];
            nested_partial : ARRAY[1..2] OF ARRAY[1..3] OF DINT := [[1, 2, 3]];
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn fewer_elements_structs() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE FOO : STRUCT
            idx : DINT;
        END_STRUCT END_TYPE

        FUNCTION main : DINT
        VAR
            full    : ARRAY[1..3] OF FOO := [(idx := 1), (idx := 2), (idx := 3)];
            partial : ARRAY[1..3] OF FOO := [(idx := 1)];
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn fewer_elements_multiplied() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            full    : ARRAY[1..5] OF DINT := [5(0)];
            partial : ARRAY[1..5] OF DINT := [3(0)];
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics);
}

// --- TYPE-level array initialization validation ---

#[test]
fn type_level_too_many_elements() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE arraytype : ARRAY [1..5] OF INT := [1,2,3,4,5,6,7,8,9,10];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_fewer_elements() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE arraytype : ARRAY [1..5] OF INT := [1,2];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_exact_elements() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE arraytype : ARRAY [1..5] OF INT := [1,2,3,4,5];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn type_level_composed_array_too_many() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE baseArray : ARRAY [1..10] OF INT := [1,2,3,4,5,6,7,8,9,10];
        END_TYPE

        TYPE inherited_toomany : ARRAY [1..10] OF baseArray := [1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_composed_array_fewer() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE baseArray : ARRAY [1..10] OF INT := [1,2,3,4,5,6,7,8,9,10];
        END_TYPE

        TYPE inherited_tooless : ARRAY [1..10] OF baseArray := [1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_array_of_array_too_many() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE toomany : ARRAY [1..10] OF ARRAY [1..10] OF INT := [1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_array_of_array_fewer() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE tooless : ARRAY [1..10] OF ARRAY [1..10] OF INT := [1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10,
                                            1,2,3,4,5,6,7,8,9,10];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_repetition_too_many() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE arraytype : ARRAY [1..5] OF INT := [6(0)];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_repetition_fewer() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE arraytype : ARRAY [1..5] OF INT := [3(0)];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_derived_array_too_many() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE userArrayType : ARRAY [1..5] OF INT := [1,2,3,4,5];
        END_TYPE

        TYPE derivedArrayType : userArrayType;
        END_TYPE

        TYPE derived_derived : ARRAY [1..2] OF derivedArrayType := [1,2,3,4,5,6,7,8,9,10,11];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_derived_array_fewer() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE userArrayType : ARRAY [1..5] OF INT := [1,2,3,4,5];
        END_TYPE

        TYPE derivedArrayType : userArrayType;
        END_TYPE

        TYPE derived_derived : ARRAY [1..2] OF derivedArrayType := [1,2,3,4,5,6,7,8,9];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_struct_array_too_many() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE myStruct : STRUCT
            first : INT;
            second : BOOL;
        END_STRUCT END_TYPE

        TYPE arraytype : ARRAY [1..2] OF myStruct := [(first := 5, second := FALSE), (first := 10, second := TRUE), (first := 15, second := FALSE)];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn type_level_struct_array_fewer() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE myStruct : STRUCT
            first : INT;
            second : BOOL;
        END_STRUCT END_TYPE

        TYPE arraytype : ARRAY [1..5] OF myStruct := [(first := 5, second := FALSE)];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics);
}

#[test]
fn fewer_elements_in_type_and_derived_variable() {
    let diagnostics = parse_and_validate_buffered(
        "
        PROGRAM PLC_PRG
            VAR CONSTANT
                x : INT := 0;
            END_VAR
            VAR
                a : userArrayType := [x,x];
            END_VAR
        END_PROGRAM

        TYPE userArrayType : ARRAY [1..5] OF INT := [1,2,4,5];
        END_TYPE
        ",
    );

    assert_snapshot!(diagnostics, @"
    warning[E127]: Fewer initial values for array `a` than expected. Expected 5, found 2.
      ┌─ <internal>:7:38
      │
    7 │                 a : userArrayType := [x,x];
      │                                      ^^^^^ Fewer initial values for array `a` than expected. Expected 5, found 2.

    warning[E127]: Fewer initial values for array `userArrayType` than expected. Expected 5, found 4.
       ┌─ <internal>:11:53
       │
    11 │         TYPE userArrayType : ARRAY [1..5] OF INT := [1,2,4,5];
       │                                                     ^^^^^^^^^ Fewer initial values for array `userArrayType` than expected. Expected 5, found 4.
    ");
}

#[test]
fn array_access_through_type_alias_is_valid() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE SomeStruct : STRUCT
            field4 : USINT;
        END_STRUCT END_TYPE

        TYPE SomeArray : ARRAY[1..2] OF SomeStruct; END_TYPE
        TYPE MyAlias : SomeArray; END_TYPE
        TYPE MyDoubleAlias : MyAlias; END_TYPE

        PROGRAM prg
        VAR
            x : MyAlias;
            y : MyDoubleAlias;
        END_VAR
            x[1].field4 := 5;
            x[2].field4 := 10;
            y[1].field4 := 15;
            y[2].field4 := 20;
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics, @"");
}

#[test]
fn access_through_type_alias_of_by_reference_variable_is_valid() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE SomeStruct : STRUCT
            field : INT;
        END_STRUCT END_TYPE

        TYPE SomeArray : ARRAY[1..2] OF INT; END_TYPE
        TYPE ArrayAlias : SomeArray; END_TYPE
        TYPE StructAlias : SomeStruct; END_TYPE

        FUNCTION func
        VAR_OUTPUT
            out_array : ArrayAlias;
            out_struct : StructAlias;
        END_VAR
        VAR_IN_OUT
            in_out_array : ArrayAlias;
            in_out_struct : StructAlias;
        END_VAR
        VAR_INPUT {ref}
            in_array : ArrayAlias;
            in_struct : StructAlias;
        END_VAR
        VAR
            reference_array : REFERENCE TO ArrayAlias;
            reference_struct : REFERENCE TO StructAlias;
        END_VAR
            out_array[1] := in_array[1];
            out_struct.field := in_struct.field;
            in_out_array[1] := 1;
            in_out_struct.field := 1;
            reference_array[1] := 1;
            reference_struct.field := 1;
        END_FUNCTION

        FUNCTION_BLOCK fb
        VAR_IN_OUT
            in_out_array : ArrayAlias;
            in_out_struct : StructAlias;
        END_VAR
            in_out_array[1] := 1;
            in_out_struct.field := 1;
        END_FUNCTION_BLOCK
        ",
    );

    assert_snapshot!(&diagnostics, @"");
}

#[test]
fn array_alias_with_struct_initializers_is_valid() {
    let diagnostics = parse_and_validate_buffered(
        "
        TYPE SomeStruct : STRUCT
            field4 : USINT;
        END_STRUCT END_TYPE

        TYPE SomeArray : ARRAY[1..2] OF SomeStruct; END_TYPE
        TYPE MySomeArrayWInit : SomeArray := [(field4 := 2), (field4 := 2)]; END_TYPE

        PROGRAM prg
        VAR
            x : MySomeArrayWInit;
        END_VAR
            x[1].field4 := 3;
            x[2].field4 := 4;
        END_PROGRAM
        ",
    );

    assert_snapshot!(&diagnostics, @"");
}

#[test]
fn oversized_array_warning() {
    let diagnostics = parse_and_validate_buffered(
        "
        FUNCTION main : DINT
        VAR
            huge : ARRAY[1..5, 2345324..3333333, -1..1, 10..100, 33..55, -1..1, -1..1, -1..1] OF DINT;
            ok   : ARRAY[1..1000] OF DINT;
        END_VAR
        END_FUNCTION
        ",
    );

    assert_snapshot!(diagnostics, @r"
    error[E130]: Array `huge` has 837_501_496_650 elements which exceeds the maximum supported array size of UDINT#4_294_967_295 elements.
      ┌─ <internal>:4:13
      │
    4 │             huge : ARRAY[1..5, 2345324..3333333, -1..1, 10..100, 33..55, -1..1, -1..1, -1..1] OF DINT;
      │             ^^^^ Array `huge` has 837_501_496_650 elements which exceeds the maximum supported array size of UDINT#4_294_967_295 elements.
    ");
}

/// Nested struct initializers are lowered into a constructor before validation runs, so this
/// case only reproduces through the driver-backed helper; `parse_and_validate_buffered` above
/// validates the raw AST and never sees the lowered form.
#[test]
fn nested_struct_array_initializers_are_accepted_after_lowering() {
    let diagnostics = test_utils::parse_and_validate_buffered(
        r#"
        TYPE
        InnerStruct : STRUCT
            value : DWORD;
        END_STRUCT;

        StructArray : STRUCT
            arr : ARRAY[0..2] OF InnerStruct;
        END_STRUCT;
        END_TYPE

        FUNCTION main
        VAR
            varArr : ARRAY[0..2] OF StructArray := [
                (arr := [(value := 1000), (value := 3000), (value := 7000)]),
                (arr := [(value := 2000), (value := 4000), (value := 8000)]),
                (arr := [(value := 3000), (value := 5000), (value := 9000)])
            ];
        END_VAR
        END_FUNCTION
        "#,
    );

    assert_snapshot!(diagnostics, @"");
}

#[test]
fn nested_struct_array_initializers_without_parens_are_reported_after_lowering() {
    let diagnostics = test_utils::parse_and_validate_buffered(
        r#"
        TYPE
        InnerStruct : STRUCT
            value : DWORD;
        END_STRUCT;

        StructArray : STRUCT
            arr : ARRAY[0..2] OF InnerStruct;
        END_STRUCT;
        END_TYPE

        FUNCTION main
        VAR
            varArr : ARRAY[0..2] OF StructArray := [
                (arr := [value := 1000, value := 3000, value := 7000])
            ];
        END_VAR
        END_FUNCTION
        "#,
    );

    assert_snapshot!(diagnostics, @r"
    error[E043]: Struct initializers within arrays have to be wrapped by `()`
       ┌─ <internal>:15:26
       │
    15 │                 (arr := [value := 1000, value := 3000, value := 7000])
       │                          ^^^^^^^^^^^^^ Struct initializers within arrays have to be wrapped by `()`

    error[E043]: Struct initializers within arrays have to be wrapped by `()`
       ┌─ <internal>:15:41
       │
    15 │                 (arr := [value := 1000, value := 3000, value := 7000])
       │                                         ^^^^^^^^^^^^^ Struct initializers within arrays have to be wrapped by `()`

    error[E043]: Struct initializers within arrays have to be wrapped by `()`
       ┌─ <internal>:15:56
       │
    15 │                 (arr := [value := 1000, value := 3000, value := 7000])
       │                                                        ^^^^^^^^^^^^^ Struct initializers within arrays have to be wrapped by `()`
    ");
}

#[test]
fn array_bound_outside_of_dint_is_reported() {
    // GIVEN arrays with a bound that a DINT does not hold, as a literal and as a constant
    // WHEN they are validated
    let diagnostics = parse_and_validate_buffered(
        r"
        VAR_GLOBAL CONSTANT
            big : LINT := 4294967300;
        END_VAR

        VAR_GLOBAL
            above : ARRAY[2147483647..2147483648] OF BYTE;
            far_above : ARRAY[4294967296..4294967300] OF BYTE;
            by_constant : ARRAY[0..1, 0..big] OF BYTE;
            lowest : ARRAY[-2147483648..-2147483647] OF BYTE;
        END_VAR
        ",
    );

    // THEN each such array is an error, the bounds of `lowest` are values of a DINT
    assert_snapshot!(diagnostics, @"
    warning[E039]: This will overflow for type DINT
      ┌─ <internal>:7:39
      │
    7 │             above : ARRAY[2147483647..2147483648] OF BYTE;
      │                                       ^^^^^^^^^^ This will overflow for type DINT

    warning[E039]: This will overflow for type DINT
      ┌─ <internal>:8:31
      │
    8 │             far_above : ARRAY[4294967296..4294967300] OF BYTE;
      │                               ^^^^^^^^^^ This will overflow for type DINT

    warning[E039]: This will overflow for type DINT
      ┌─ <internal>:8:43
      │
    8 │             far_above : ARRAY[4294967296..4294967300] OF BYTE;
      │                                           ^^^^^^^^^^ This will overflow for type DINT

    warning[E039]: This will overflow for type DINT
      ┌─ <internal>:9:42
      │
    9 │             by_constant : ARRAY[0..1, 0..big] OF BYTE;
      │                                          ^^^ This will overflow for type DINT

    error[E097]: Invalid range, a bound of an array must be a value of the type DINT
      ┌─ <internal>:7:13
      │
    7 │             above : ARRAY[2147483647..2147483648] OF BYTE;
      │             ^^^^^ Invalid range, a bound of an array must be a value of the type DINT

    error[E097]: Invalid range, a bound of an array must be a value of the type DINT
      ┌─ <internal>:8:13
      │
    8 │             far_above : ARRAY[4294967296..4294967300] OF BYTE;
      │             ^^^^^^^^^ Invalid range, a bound of an array must be a value of the type DINT

    error[E097]: Invalid range, a bound of an array must be a value of the type DINT
      ┌─ <internal>:9:13
      │
    9 │             by_constant : ARRAY[0..1, 0..big] OF BYTE;
      │             ^^^^^^^^^^^ Invalid range, a bound of an array must be a value of the type DINT
    ");
}
