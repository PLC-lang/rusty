use crate::codegen::test_utils::codegen;
use plc_util::filtered_assert_snapshot;

#[test]
fn const_variables_default_value_compile_time_evaluation() {
    // GIVEN some Iconstants index used as initializers
    let ir = codegen(
        "
        TYPE myEnum : (a,b,c); END_TYPE
        VAR_GLOBAL CONSTANT
            false_bool      : BOOL;
            zero_int        : INT;
            zero_real       : LREAL;
            empty_string    : STRING;
            null_ptr        : POINTER TO INT;
            zero_enum       : myEnum;
        END_VAR
        ",
    );
    filtered_assert_snapshot!(ir);
}

#[test]
fn const_enum_variable_default_value_compile_time_evaluation() {
    // GIVEN an enum with its first value using a const-initializer
    let ir = codegen(
        "

        VAR_GLOBAL CONSTANT
            me          : MyEnum;
            THREE       : INT := 3;
        END_VAR

        TYPE MyEnum       :       (a := THREE, b, c); END_TYPE
        ",
    );

    // me should be three
    filtered_assert_snapshot!(ir);
}

#[test]
fn default_values_are_transitive_for_range_types() {
    // GIVEN a range type that inherits the default value from its referenced type
    let src = codegen(
        "
        TYPE MyINT : INT := 7; END_TYPE

        TYPE MyRange : MyINT(1..10); END_TYPE

        VAR_GLOBAL
            a : MyINT;
            b : MyRange;
        END_VAR

        VAR_GLOBAL CONSTANT
            aa : MyINT;
            bb : MyRange;
            cc : INT := bb + aa;
        END_VAR
        ",
    );

    // THEN we expect the default value to be considered transitively
    // a & b should be 7, cc should be 14
    filtered_assert_snapshot!(src);
}
