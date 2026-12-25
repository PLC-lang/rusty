// RUN: %COMPILE %s && %RUN | %CHECK %s
// Each call of a function block builds a struct of its own for a variable length array argument.
// Two instances that one call statement binds to two arrays keep their own array.
FUNCTION_BLOCK Reader
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR

    METHOD first : DINT
        first := values[LOWER_BOUND(values, 1)];
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        rows : ARRAY[0..1] OF ARRAY[1..2] OF DINT := [[1, 2], [3, 4]];
        readers : ARRAY[0..1] OF Reader;
        i : DINT;
    END_VAR

    FOR i := 0 TO 1 DO
        readers[i](values := rows[i]);
    END_FOR

    printf('%d %d$N', readers[0].first(), readers[1].first());
    // CHECK: 1 3
END_FUNCTION
