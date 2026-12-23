// RUN: %COMPILE %s && %RUN | %CHECK %s
// A default that is taken from a constant is a value of the declared type of the default.
VAR_GLOBAL CONSTANT
    cu : USINT := 200;
    negative : LINT := -cu;
    ten : DINT := 10;
END_VAR

TYPE Sample : STRUCT
    wide : LINT := negative;
    fraction : LREAL := ten;
    single : REAL := ten;
    other : DINT;
END_STRUCT END_TYPE

TYPE Offset : LINT := negative; END_TYPE
TYPE Ratio : REAL := ten; END_TYPE

VAR_GLOBAL CONSTANT
    constant_struct : Sample := (other := 1);
END_VAR

VAR_GLOBAL
    structs : ARRAY[0..0] OF Sample := [(other := 1)];
    plain_struct : Sample;
    offset : Offset;
    ratio : Ratio;
END_VAR

FUNCTION wide_input : LINT
    VAR_INPUT
        value : LINT := negative;
    END_VAR

    wide_input := value;
END_FUNCTION

FUNCTION real_input : REAL
    VAR_INPUT
        value : REAL := ten;
    END_VAR

    real_input := value;
END_FUNCTION

FUNCTION lreal_input : LREAL
    VAR_INPUT
        value : LREAL := ten;
    END_VAR

    lreal_input := value;
END_FUNCTION

FUNCTION_BLOCK Reader
    METHOD wide_input : LINT
        VAR_INPUT
            value : LINT := negative;
        END_VAR

        wide_input := value;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main : DINT
    VAR
        reader : Reader;
        local_struct : Sample;
        local_offset : Offset;
        local_ratio : Ratio;
    END_VAR

    // an input without an argument
    printf('function input LINT = %lld$N', wide_input());           // CHECK: function input LINT = -200
    printf('given argument = %lld$N', wide_input(value := negative));   // CHECK-NEXT: given argument = -200
    printf('method input LINT = %lld$N', reader.wide_input());      // CHECK-NEXT: method input LINT = -200
    printf('function input REAL = %f$N', real_input());             // CHECK-NEXT: function input REAL = 10.000000
    printf('function input LREAL = %f$N', lreal_input());           // CHECK-NEXT: function input LREAL = 10.000000

    // members of a struct
    printf('constant struct = %lld, %f, %f$N', constant_struct.wide, constant_struct.fraction, constant_struct.single); // CHECK-NEXT: constant struct = -200, 10.000000, 10.000000
    printf('array of structs = %lld, %f, %f$N', structs[0].wide, structs[0].fraction, structs[0].single);               // CHECK-NEXT: array of structs = -200, 10.000000, 10.000000
    printf('global struct = %lld, %f, %f$N', plain_struct.wide, plain_struct.fraction, plain_struct.single);            // CHECK-NEXT: global struct = -200, 10.000000, 10.000000
    printf('local struct = %lld, %f, %f$N', local_struct.wide, local_struct.fraction, local_struct.single);             // CHECK-NEXT: local struct = -200, 10.000000, 10.000000

    // types with a default
    printf('type LINT = %lld, %lld$N', offset, local_offset);       // CHECK-NEXT: type LINT = -200, -200
    printf('type REAL = %f, %f$N', ratio, local_ratio);             // CHECK-NEXT: type REAL = 10.000000, 10.000000
END_FUNCTION
