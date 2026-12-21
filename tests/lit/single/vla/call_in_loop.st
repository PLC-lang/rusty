// RUN: %PLC -Onone --linker=cc -o %t.out %s && %t.out
// The struct that describes the argument has one stack slot per call site. A call in a loop does
// not take more stack with each iteration, also when the compiler does not optimize.
FUNCTION first : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR

    first := values[LOWER_BOUND(values, 1)];
END_FUNCTION

FUNCTION forward : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
    VAR
        i : DINT;
    END_VAR

    FOR i := 1 TO 2000000 DO
        forward := forward + first(values);
    END_FOR
END_FUNCTION

FUNCTION_BLOCK Reader
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
    VAR_OUTPUT
        last : DINT;
    END_VAR

    last := values[UPPER_BOUND(values, 1)];
END_FUNCTION_BLOCK

FUNCTION main : DINT
    VAR
        pair : ARRAY[1..2] OF DINT := [1, 5];
        i, firsts, lasts : DINT;
        reader : Reader;
    END_VAR

    FOR i := 1 TO 2000000 DO
        firsts := firsts + first(pair);
        reader(values := pair);
        lasts := lasts + reader.last;
    END_FOR

    IF firsts <> 2000000 OR lasts <> 10000000 OR forward(pair) <> 2000000 THEN
        main := 1;
    END_IF
END_FUNCTION
