// RUN: %COMPILE %s && %RUN | %CHECK %s
// A CASE condition reads the constant of a function block through an instance. A global reference and an element of
// an array name the instance, also when a type has the name of the instance.
TYPE Instance : (LIMIT := 9); END_TYPE

VAR_GLOBAL
    instance : Fb;
    instances : ARRAY[0..1] OF Fb;
END_VAR

FUNCTION_BLOCK Fb
VAR CONSTANT
    LIMIT : DINT := 1;
END_VAR
END_FUNCTION_BLOCK

FUNCTION pick : DINT
VAR_INPUT
    selector : DINT;
END_VAR
    CASE selector OF
        .instance.LIMIT:            pick := 1;
        instances[0].LIMIT + 1:     pick := 2;
        9:                          pick := 3;
    END_CASE
END_FUNCTION

FUNCTION main : DINT
    printf('%d %d %d$N', pick(1), pick(2), pick(9));    // CHECK: 1 2 3
END_FUNCTION
