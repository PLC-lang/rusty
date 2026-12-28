// RUN: %COMPILE %s && %RUN | %CHECK %s
// A direct access on a constant is a constant value, so it is valid as the bound of an array, as
// the size of a string, as the element of an array initializer and as a CASE condition.

VAR_GLOBAL CONSTANT
    LIMITS : DWORD := 16#00140203;
END_VAR

VAR_GLOBAL
    values : ARRAY[LIMITS.%B0..LIMITS.%W1] OF DINT;
    text : STRING[LIMITS.%B2];
END_VAR

FUNCTION main : DINT
VAR
    elements : ARRAY[0..LIMITS.%B0] OF BYTE := [LIMITS.%B0, LIMITS.%B2, 2(LIMITS.%B1)];
END_VAR
    // CHECK: sizes 72 21
    printf('sizes %d %d$N', SIZEOF(values), SIZEOF(text));
    // CHECK: elements 3 20 2 2
    printf('elements %d %d %d %d$N', elements[0], elements[1], elements[2], elements[3]);

    // CHECK: condition 20
    CASE 20 OF
        LIMITS.%W0: printf('condition 515$N');
        LIMITS.%W1: printf('condition 20$N');
    END_CASE
END_FUNCTION
