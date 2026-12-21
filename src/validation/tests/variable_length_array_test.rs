use crate::test_utils::tests::parse_and_validate_buffered;
use insta::assert_snapshot;

static SOURCE: &str = "
    <POU_TYPE> fn : DINT
        VAR_<VAR_TYPE>
            arr : ARRAY[*] OF DINT;
        END_VAR
    END_<POU_TYPE>

    FUNCTION main : DINT
        VAR
            local : ARRAY[-5..5] OF DINT;
        END_VAR

        fn(local);
    END_FUNCTION
";

#[test]
fn variable_length_array_defined_as_a_global_variable() {
    let src = "
        VAR_GLOBAL
            arr : ARRAY[*] OF DINT;
        END_VAR
    ";

    assert_snapshot!(parse_and_validate_buffered(src));
}

mod functions {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use crate::validation::tests::variable_length_array_test::SOURCE;
    use insta::assert_snapshot;

    #[test]
    fn variable_length_array_function_with_input_output_and_inout() {
        let function = SOURCE.replace("<POU_TYPE>", "FUNCTION");
        assert!(parse_and_validate_buffered(&function.replace("<VAR_TYPE>", "INPUT {ref}")).is_empty());
        assert!(parse_and_validate_buffered(&function.replace("<VAR_TYPE>", "OUTPUT")).is_empty());
        assert!(parse_and_validate_buffered(&function.replace("<VAR_TYPE>", "IN_OUT")).is_empty());
    }

    #[test]
    fn variable_length_array_function_input() {
        let function = SOURCE.replace("<POU_TYPE>", "FUNCTION");
        assert_snapshot!(parse_and_validate_buffered(&function.replace("<VAR_TYPE>", "INPUT")));
    }
}

mod program {
    use crate::{
        test_utils::tests::parse_and_validate_buffered, validation::tests::variable_length_array_test::SOURCE,
    };
    use insta::assert_snapshot;

    #[test]
    fn variable_length_array_program_input() {
        let program = SOURCE.replace("<POU_TYPE>", "PROGRAM");
        let program_input = parse_and_validate_buffered(&program.replace("<VAR_TYPE>", "INPUT"));
        assert_snapshot!(program_input);
    }

    #[test]
    fn variable_length_array_program_input_ref() {
        let program = SOURCE.replace("<POU_TYPE>", "PROGRAM");
        let program_input = parse_and_validate_buffered(&program.replace("<VAR_TYPE>", "INPUT {ref}"));
        assert_snapshot!(program_input);
    }

    #[test]
    fn variable_length_array_program_output() {
        let program = SOURCE.replace("<POU_TYPE>", "PROGRAM");
        let program_output = parse_and_validate_buffered(&program.replace("<VAR_TYPE>", "OUTPUT"));
        assert_snapshot!(program_output);
    }

    #[test]
    fn variable_length_array_program_inout() {
        let program = SOURCE.replace("<POU_TYPE>", "PROGRAM");
        let program_inout = parse_and_validate_buffered(&program.replace("<VAR_TYPE>", "IN_OUT"));
        assert_snapshot!(program_inout);
    }
}

mod structs {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn variable_length_array_struct_member() {
        let diagnostics = parse_and_validate_buffered(
            r#"
            TYPE AnyLength : ARRAY[*] OF DINT; END_TYPE

            TYPE Named : STRUCT
                count : DINT;
                direct : ARRAY[*] OF DINT;
                initialized : ARRAY[*] OF DINT := [1, 2];
                through_type : AnyLength;
            END_STRUCT END_TYPE

            FUNCTION_BLOCK Holder
            VAR
                inline : STRUCT values : ARRAY[*] OF DINT; END_STRUCT;
            END_VAR
            END_FUNCTION_BLOCK
            "#,
        );

        assert_snapshot!(diagnostics, @r"
        error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
          ┌─ <internal>:6:17
          │
        6 │                 direct : ARRAY[*] OF DINT;
          │                 ^^^^^^ Variable Length Arrays are not allowed to be defined as members of a struct

        error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
          ┌─ <internal>:7:17
          │
        7 │                 initialized : ARRAY[*] OF DINT := [1, 2];
          │                 ^^^^^^^^^^^ Variable Length Arrays are not allowed to be defined as members of a struct

        error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
          ┌─ <internal>:8:17
          │
        8 │                 through_type : AnyLength;
          │                 ^^^^^^^^^^^^ Variable Length Arrays are not allowed to be defined as members of a struct

        error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
           ┌─ <internal>:13:33
           │
        13 │                 inline : STRUCT values : ARRAY[*] OF DINT; END_STRUCT;
           │                                 ^^^^^^ Variable Length Arrays are not allowed to be defined as members of a struct
        ");
    }

    #[test]
    fn variable_length_array_struct_member_access() {
        let diagnostics = parse_and_validate_buffered(
            r#"
            TYPE Named : STRUCT
                direct : ARRAY[*] OF DINT;
            END_STRUCT END_TYPE

            FUNCTION main : DINT
            VAR
                named : Named;
            END_VAR
                named.direct[0] := 1;
                main := named.direct[0];
            END_FUNCTION
            "#,
        );

        assert_snapshot!(diagnostics, @r"
        error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
          ┌─ <internal>:3:17
          │
        3 │                 direct : ARRAY[*] OF DINT;
          │                 ^^^^^^ Variable Length Arrays are not allowed to be defined as members of a struct
        ");
    }
}

mod invalid_location_with_access {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn variable_length_array_is_reported_when_a_body_accesses_it() {
        let diagnostics = parse_and_validate_buffered(
            r#"
            VAR_GLOBAL
                global : ARRAY[*] OF DINT;
            END_VAR

            PROGRAM prog
            VAR
                in_program : ARRAY[*] OF DINT;
            END_VAR
                in_program[0] := global[0];
            END_PROGRAM

            FUNCTION_BLOCK fb
            VAR
                in_block : ARRAY[*] OF DINT;
            END_VAR
                in_block[0] := global[0];
            END_FUNCTION_BLOCK
            "#,
        );

        assert_snapshot!(diagnostics, @r"
        error[E044]: Variable Length Arrays are not allowed to be defined inside a Program
          ┌─ <internal>:8:17
          │
        8 │                 in_program : ARRAY[*] OF DINT;
          │                 ^^^^^^^^^^ Variable Length Arrays are not allowed to be defined inside a Program

        error[E044]: Variable Length Arrays are not allowed to be defined as Local variables inside a FunctionBlock
           ┌─ <internal>:15:17
           │
        15 │                 in_block : ARRAY[*] OF DINT;
           │                 ^^^^^^^^ Variable Length Arrays are not allowed to be defined as Local variables inside a FunctionBlock

        error[E044]: VLAs can not be defined as global variables
          ┌─ <internal>:3:17
          │
        3 │                 global : ARRAY[*] OF DINT;
          │                 ^^^^^^ VLAs can not be defined as global variables
        ");
    }
}

mod function_blocks {
    use crate::test_utils::tests::parse_and_validate_buffered;

    #[test]
    fn variable_length_array_inout_is_accessible_outside_of_the_body() {
        let diagnostics = parse_and_validate_buffered(
            r#"
            FUNCTION_BLOCK Parent
            VAR_IN_OUT
                arr : ARRAY[*] OF DINT;
            END_VAR
                METHOD first : DINT
                    first := arr[0];
                END_METHOD
            END_FUNCTION_BLOCK

            ACTION Parent.reset
                arr[0] := 0;
            END_ACTION

            FUNCTION_BLOCK Child EXTENDS Parent
                arr[1] := 1;
            END_FUNCTION_BLOCK
            "#,
        );

        assert!(diagnostics.is_empty(), "{diagnostics}");
    }
}

mod access {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn variable_length_array_access() {
        let diagnostics = parse_and_validate_buffered(
            "
            FUNCTION fn : DINT
                VAR_INPUT {ref}
                    arr : ARRAY[*] OF DINT;
                END_VAR

                arr[0]      := 1;
                arr[0, 0]   := 1; // This should fail (arr is defined as a 1D array)
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    local_a : ARRAY[0..10] OF DINT;
                    local_b : ARRAY[0..5, 5..10] OF DINT;
                END_VAR

                fn(local_a);
                fn(local_b); // This call should fail, because we expect a 1D array
            END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn variable_length_array_incompatible_datatypes() {
        let diagnostics = parse_and_validate_buffered(
            "
            FUNCTION fn : DINT
                VAR_INPUT {ref}
                    arr : ARRAY[*] OF DINT;
                END_VAR
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    local_int       : ARRAY[0..10] OF INT;
                    local_float     : ARRAY[0..10] OF REAL;
                    local_string    : ARRAY[0..10] OF STRING;
                END_VAR

                fn(local_int);
                fn(local_float);
                fn(local_string);
            END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }
}

mod assignment {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn function_calls() {
        let diagnostics = parse_and_validate_buffered(
            "
            FUNCTION fn : DINT
                VAR_TEMP
                    a : ARRAY[0..10] OF DINT;
                END_VAR

                VAR_IN_OUT
                    vla : ARRAY[*] OF DINT;
                END_VAR

                // Invalid
                a   := vla;
                vla := a;
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    arr : ARRAY[0..1] OF DINT;
                END_VAR

                // Valid (fn.vla <- main.arr assignment)
                fn(arr);
            END_FUNCTION
            ",
        );

        assert_snapshot!(diagnostics);
    }
}

mod arguments {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn element_types_with_the_same_representation_are_valid() {
        let diagnostics = parse_and_validate_buffered(
            "
            TYPE Text : STRING[255]; END_TYPE

            FUNCTION texts : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF STRING[255];
                END_VAR
            END_FUNCTION

            FUNCTION rows : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF ARRAY[0..1] OF DINT;
                END_VAR
            END_FUNCTION

            FUNCTION targets : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF REF_TO DINT;
                END_VAR
            END_FUNCTION

            FUNCTION numbers : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF DINT;
                END_VAR
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    inline : ARRAY[0..3] OF STRING[255];
                    aliased : ARRAY[0..3] OF Text;
                    matrix : ARRAY[4..5] OF ARRAY[0..1] OF DINT;
                    pointers : ARRAY[0..1] OF REF_TO DINT;
                    ranged : ARRAY[0..1] OF DINT(0..10);
                END_VAR

                texts(inline);
                texts(aliased);
                rows(matrix);
                targets(pointers);
                numbers(ranged);
            END_FUNCTION
            ",
        );

        assert!(diagnostics.is_empty(), "{diagnostics}");
    }

    #[test]
    fn element_types_with_a_different_representation_are_invalid() {
        let diagnostics = parse_and_validate_buffered(
            "
            TYPE Color : (red, green); END_TYPE

            FUNCTION texts : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF STRING[255];
                END_VAR
            END_FUNCTION

            FUNCTION rows : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF ARRAY[0..1] OF DINT;
                END_VAR
            END_FUNCTION

            FUNCTION numbers : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF DINT;
                END_VAR
            END_FUNCTION

            FUNCTION main : DINT
                VAR
                    short : ARRAY[0..1] OF STRING[10];
                    wide : ARRAY[0..1] OF WSTRING[255];
                    long_rows : ARRAY[0..1] OF ARRAY[0..2] OF DINT;
                    colors : ARRAY[0..1] OF Color;
                END_VAR

                texts(short);
                texts(wide);
                rows(long_rows);
                numbers(colors);
            END_FUNCTION
            ",
        );

        assert_snapshot!(diagnostics, @r"
        error[E037]: Invalid assignment: cannot assign 'ARRAY[0..1] OF STRING[10]' to 'ARRAY[*] OF STRING[255]'
           ┌─ <internal>:30:23
           │
        30 │                 texts(short);
           │                       ^^^^^ Invalid assignment: cannot assign 'ARRAY[0..1] OF STRING[10]' to 'ARRAY[*] OF STRING[255]'

        error[E037]: Invalid assignment: cannot assign 'ARRAY[0..1] OF WSTRING[255]' to 'ARRAY[*] OF STRING[255]'
           ┌─ <internal>:31:23
           │
        31 │                 texts(wide);
           │                       ^^^^ Invalid assignment: cannot assign 'ARRAY[0..1] OF WSTRING[255]' to 'ARRAY[*] OF STRING[255]'

        error[E037]: Invalid assignment: cannot assign 'ARRAY[0..1] OF ARRAY[0..2] OF DINT' to 'ARRAY[*] OF ARRAY[0..1] OF DINT'
           ┌─ <internal>:32:22
           │
        32 │                 rows(long_rows);
           │                      ^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..1] OF ARRAY[0..2] OF DINT' to 'ARRAY[*] OF ARRAY[0..1] OF DINT'

        error[E037]: Invalid assignment: cannot assign 'ARRAY[0..1] OF Color' to 'ARRAY[*] OF DINT'
           ┌─ <internal>:33:25
           │
        33 │                 numbers(colors);
           │                         ^^^^^^ Invalid assignment: cannot assign 'ARRAY[0..1] OF Color' to 'ARRAY[*] OF DINT'
        ");
    }

    #[test]
    fn variable_length_array_is_forwarded_to_a_matching_parameter() {
        let diagnostics = parse_and_validate_buffered(
            "
            FUNCTION numbers : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF DINT;
                END_VAR
            END_FUNCTION

            FUNCTION_BLOCK Block
                VAR_IN_OUT
                    values : ARRAY[*] OF DINT;
                END_VAR
            END_FUNCTION_BLOCK

            FUNCTION forward : DINT
                VAR_IN_OUT
                    values : ARRAY[*] OF DINT;
                    ints : ARRAY[*] OF INT;
                    grid : ARRAY[*, *] OF DINT;
                END_VAR
                VAR
                    block : Block;
                END_VAR

                // Valid
                numbers(values);
                block(values := values);

                // Invalid
                numbers(ints);
                numbers(grid);
                block(values := ints);
            END_FUNCTION
            ",
        );

        assert_snapshot!(diagnostics, @r"
        error[E037]: Invalid assignment: cannot assign 'ARRAY[*] OF INT' to 'ARRAY[*] OF DINT'
           ┌─ <internal>:29:25
           │
        29 │                 numbers(ints);
           │                         ^^^^ Invalid assignment: cannot assign 'ARRAY[*] OF INT' to 'ARRAY[*] OF DINT'

        error[E037]: Invalid assignment: cannot assign 'ARRAY[*, *] OF DINT' to 'ARRAY[*] OF DINT'
           ┌─ <internal>:30:25
           │
        30 │                 numbers(grid);
           │                         ^^^^ Invalid assignment: cannot assign 'ARRAY[*, *] OF DINT' to 'ARRAY[*] OF DINT'

        error[E037]: Invalid assignment: cannot assign 'ARRAY[*] OF INT' to 'ARRAY[*] OF DINT'
           ┌─ <internal>:31:23
           │
        31 │                 block(values := ints);
           │                       ^^^^^^^^^^^^^^ Invalid assignment: cannot assign 'ARRAY[*] OF INT' to 'ARRAY[*] OF DINT'
        ");
    }
}

mod invalid_locations {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn variable_length_array_return_type() {
        let diagnostics = parse_and_validate_buffered(
            "
            TYPE AnyLength : ARRAY[*] OF DINT; END_TYPE

            FUNCTION inline : ARRAY[*] OF DINT
            END_FUNCTION

            FUNCTION named : AnyLength
            END_FUNCTION

            FUNCTION_BLOCK Block
                METHOD returns : ARRAY[*] OF DINT
                END_METHOD
            END_FUNCTION_BLOCK
            ",
        );

        assert_snapshot!(diagnostics, @r"
        error[E044]: Variable Length Arrays are not allowed to be defined as a return type
          ┌─ <internal>:4:31
          │
        4 │             FUNCTION inline : ARRAY[*] OF DINT
          │                               ^^^^^^^^^^^^^^^^ Variable Length Arrays are not allowed to be defined as a return type

        error[E044]: Variable Length Arrays are not allowed to be defined as a return type
          ┌─ <internal>:7:30
          │
        7 │             FUNCTION named : AnyLength
          │                              ^^^^^^^^^ Variable Length Arrays are not allowed to be defined as a return type

        error[E044]: Variable Length Arrays are not allowed to be defined as a return type
           ┌─ <internal>:11:34
           │
        11 │                 METHOD returns : ARRAY[*] OF DINT
           │                                  ^^^^^^^^^^^^^^^^ Variable Length Arrays are not allowed to be defined as a return type
        ");
    }

    #[test]
    fn variable_length_array_as_array_element() {
        let diagnostics = parse_and_validate_buffered(
            "
            TYPE AnyLength : ARRAY[*] OF DINT; END_TYPE
            TYPE Rows : ARRAY[0..1] OF AnyLength; END_TYPE

            FUNCTION elements : DINT
                VAR_IN_OUT
                    fixed : ARRAY[0..1] OF ARRAY[*] OF DINT;
                    variable : ARRAY[*] OF AnyLength;
                END_VAR
            END_FUNCTION
            ",
        );

        assert_snapshot!(diagnostics, @r"
        error[E044]: Variable Length Arrays are not allowed to be defined as elements of an array
          ┌─ <internal>:3:18
          │
        3 │             TYPE Rows : ARRAY[0..1] OF AnyLength; END_TYPE
          │                  ^^^^ Variable Length Arrays are not allowed to be defined as elements of an array

        error[E044]: Variable Length Arrays are not allowed to be defined as elements of an array
          ┌─ <internal>:7:29
          │
        7 │                     fixed : ARRAY[0..1] OF ARRAY[*] OF DINT;
          │                             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ Variable Length Arrays are not allowed to be defined as elements of an array

        error[E044]: Variable Length Arrays are not allowed to be defined as elements of an array
          ┌─ <internal>:8:32
          │
        8 │                     variable : ARRAY[*] OF AnyLength;
          │                                ^^^^^^^^^^^^^^^^^^^^^ Variable Length Arrays are not allowed to be defined as elements of an array
        ");
    }
}

mod overrides {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn overridden_method_with_the_same_variable_length_array_parameter_is_valid() {
        let diagnostics = parse_and_validate_buffered(
            "
            INTERFACE Summing
                METHOD total : DINT
                    VAR_IN_OUT
                        values : ARRAY[*] OF DINT;
                    END_VAR
                END_METHOD
            END_INTERFACE

            FUNCTION_BLOCK Base IMPLEMENTS Summing
                METHOD total : DINT
                    VAR_IN_OUT
                        values : ARRAY[*] OF DINT;
                    END_VAR
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK Child EXTENDS Base
                METHOD total : DINT
                    VAR_IN_OUT
                        values : ARRAY[*] OF DINT;
                    END_VAR
                END_METHOD
            END_FUNCTION_BLOCK
            ",
        );

        assert!(diagnostics.is_empty(), "{diagnostics}");
    }

    #[test]
    fn overridden_method_with_a_different_variable_length_array_parameter_is_invalid() {
        let diagnostics = parse_and_validate_buffered(
            "
            FUNCTION_BLOCK Base
                METHOD total : DINT
                    VAR_IN_OUT
                        values : ARRAY[*] OF DINT;
                        grid : ARRAY[*] OF DINT;
                    END_VAR
                END_METHOD
            END_FUNCTION_BLOCK

            FUNCTION_BLOCK Child EXTENDS Base
                METHOD total : DINT
                    VAR_IN_OUT
                        values : ARRAY[*] OF INT;
                        grid : ARRAY[*, *] OF DINT;
                    END_VAR
                END_METHOD
            END_FUNCTION_BLOCK
            ",
        );

        assert_snapshot!(diagnostics, @r"
        error[E112]: Derived methods with conflicting signatures, parameters do not match:
           ┌─ <internal>:12:24
           │
        12 │                 METHOD total : DINT
           │                        ^^^^^ Derived methods with conflicting signatures, parameters do not match:

        note[E118]: Parameter `values` has conflicting type declarations:
           ┌─ <internal>:5:25
           │
         5 │                         values : ARRAY[*] OF DINT;
           │                         ------ see also
           ·
        12 │                 METHOD total : DINT
           │                        ----- see also

        note[E118]: Type `DINT` declared in `Base.total` but `Child.total` declared type `INT`
           ┌─ <internal>:3:24
           │
         3 │                 METHOD total : DINT
           │                        ----- see also
           ·
        12 │                 METHOD total : DINT
           │                        ----- see also

        note[E118]: Parameter `grid` has conflicting type declarations:
           ┌─ <internal>:6:25
           │
         6 │                         grid : ARRAY[*] OF DINT;
           │                         ---- see also
           ·
        12 │                 METHOD total : DINT
           │                        ----- see also

        note[E118]: Type `__Base.total_grid` declared in `Base.total` but `Child.total` declared type `__Child.total_grid`
           ┌─ <internal>:3:24
           │
         3 │                 METHOD total : DINT
           │                        ----- see also
           ·
        12 │                 METHOD total : DINT
           │                        ----- see also
        ");
    }
}

mod naming {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn two_identical_vlas_in_same_pou_arent_duplicated_in_symbol_map() {
        let diag = parse_and_validate_buffered(
            r#"
        FUNCTION foo : INT
        VAR_INPUT{ref}
            vla1 : ARRAY[ * , * ] OF INT;
            vla2 : ARRAY[ * , * ] OF INT;
        END_VAR
        END_FUNCTION

        FUNCTION bar : DINT
        VAR_INPUT{ref}
            vla1 : ARRAY[ * , * ] OF LINT;
            vla2 : ARRAY[ * , * ] OF SINT;
            vla3 : ARRAY[ * , *, * ] OF SINT;
        END_VAR
        END_FUNCTION
    "#,
        );

        assert_eq!(diag.len(), 0);
    }

    #[test]
    fn global_vla_does_not_cause_name_conflict() {
        let diag = parse_and_validate_buffered(
            r#"
        VAR_GLOBAL
            vla : ARRAY[*, *] OF DINT;
        END_VAR

        FUNCTION foo : DINT
        VAR_IN_OUT
            arr : ARRAY[*, *] OF DINT;
        END_VAR
        END_FUNCTION
    "#,
        );
        assert_snapshot!(diag);
    }
}

mod builtins {
    use crate::test_utils::tests::parse_and_validate_buffered;
    use insta::assert_snapshot;

    #[test]
    fn builtins_called_with_invalid_type() {
        let diagnostics = parse_and_validate_buffered(
            "
        FUNCTION main : DINT
        VAR CONSTANT
            MY_CONST : DINT := 10;
        END_VAR
        VAR
            arr : ARRAY[0..1] OF DINT;
            duration: TIME;
        END_VAR
            LOWER_BOUND(arr, MY_CONST + 1);
            LOWER_BOUND(duration, 1);
            LOWER_BOUND('i am a string', 1);

            UPPER_BOUND(arr, MY_CONST + 1);
            UPPER_BOUND(duration, 1);
            UPPER_BOUND('i am a string', 1);
        END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn builtins_called_with_invalid_index() {
        let diagnostics = parse_and_validate_buffered(
            "
        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..1] OF DINT;
        END_VAR
            foo(arr);
        END_FUNCTION

        TYPE MyType : INT; END_TYPE

        FUNCTION foo : DINT
        VAR_IN_OUT
            vla: ARRAY[*] OF DINT;
        END_VAR
        VAR
            x: MyType := 1;
        END_VAR
            LOWER_BOUND(vla, 3.1415); // invalid
            LOWER_BOUND(vla, TIME#3s); // invalid
            LOWER_BOUND(vla, 0); // index out of bounds

            UPPER_BOUND(vla, 3.1415); // invalid
            UPPER_BOUND(vla, TIME#3s); // invalid
            UPPER_BOUND(vla, 0); // index out of bounds

            UPPER_BOUND(vla, vla[LOWER_BOUND(vla, INT#1)]); // valid
        END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn builtins_called_with_aliased_type() {
        let diagnostics = parse_and_validate_buffered(
            "
        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..1] OF DINT;
        END_VAR
            foo(arr);
        END_FUNCTION

        TYPE MyType : INT; END_TYPE

        FUNCTION foo : DINT
        VAR_IN_OUT
            vla: ARRAY[*] OF DINT;
        END_VAR
        VAR
            x: MyType := 1;
        END_VAR

            LOWER_BOUND(vla, x); // valid
            UPPER_BOUND(vla, MyType#1); // valid
        END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }

    #[test]
    fn builtins_called_with_invalid_number_of_params() {
        let diagnostics = parse_and_validate_buffered(
            "
        FUNCTION main : DINT
        VAR
            arr : ARRAY[0..1] OF DINT;
        END_VAR
            foo(arr);
        END_FUNCTION

        FUNCTION foo : DINT
        VAR_IN_OUT
            vla: ARRAY[*] OF DINT;
        END_VAR
            LOWER_BOUND();
            LOWER_BOUND(vla);
            LOWER_BOUND(1);
            LOWER_BOUND(vla, 1, 2, 3);

            UPPER_BOUND();
            UPPER_BOUND(vla);
            UPPER_BOUND(1);
            UPPER_BOUND(vla, 1, 2, 3);
        END_FUNCTION
        ",
        );

        assert_snapshot!(diagnostics);
    }
}
