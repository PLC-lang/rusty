// RUN: %COMPILE %s && %RUN | %CHECK %s
// A named variable length array type that no parameter uses still compiles.
TYPE AnyLength : ARRAY[*] OF DINT; END_TYPE
TYPE Used : ARRAY[*] OF DINT; END_TYPE

FUNCTION last : DINT
    VAR_IN_OUT
        values : Used;
    END_VAR

    last := values[UPPER_BOUND(values, 1)];
END_FUNCTION

FUNCTION main
    VAR
        pair : ARRAY[1..2] OF DINT := [1, 5];
    END_VAR

    printf('%d$N', last(pair));
    // CHECK: 5
END_FUNCTION
