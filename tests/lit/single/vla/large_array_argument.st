// RUN: %PLC -Onone -c -o %t.o %s
// The call passes the address of the array. It does not load the array, which the backend cannot
// select for an array of this size when it does not optimize.
FUNCTION first : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR

    first := values[LOWER_BOUND(values, 1)];
END_FUNCTION

FUNCTION_BLOCK Reader
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
END_FUNCTION_BLOCK

VAR_GLOBAL
    large : ARRAY[1..100000] OF DINT;
END_VAR

FUNCTION main : DINT
    VAR
        reader : Reader;
    END_VAR

    reader(large);
    main := first(large);
END_FUNCTION
