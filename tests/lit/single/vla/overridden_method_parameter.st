// RUN: %COMPILE %s && %RUN | %CHECK %s
// The declarations of a method in an interface, in a base, and in a child each give a variable
// length array parameter a type name of its own. The signatures agree when the element type and
// the number of dimensions agree.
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
        VAR
            i : DINT;
        END_VAR

        FOR i := LOWER_BOUND(values, 1) TO UPPER_BOUND(values, 1) DO
            total := total + values[i];
        END_FOR
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK Doubling EXTENDS Base
    METHOD total : DINT
        VAR_IN_OUT
            values : ARRAY[*] OF DINT;
        END_VAR

        total := SUPER^.total(values) * 2;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        triple : ARRAY[2..4] OF DINT := [4, 5, 6];
        base : Base;
        doubling : Doubling;
        summing : Summing;
    END_VAR

    summing := base;
    printf('%d$N', summing.total(triple));
    // CHECK: 15

    summing := doubling;
    printf('%d$N', summing.total(triple));
    // CHECK: 30
END_FUNCTION
