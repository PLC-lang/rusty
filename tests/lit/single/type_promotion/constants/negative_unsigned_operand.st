// RUN: %COMPILE %s && %RUN | %CHECK %s
// A negative result of unsigned operands that is an operand of another operation keeps its mathematical value.
VAR_GLOBAL CONSTANT
    five : UDINT := 5;
    ten : UDINT := 10;

    sum : UDINT := five - ten + 20;
    parenthesized : LINT := (UDINT#1 - UDINT#2) + 5;
    elements : ARRAY[0..1] OF LINT := [(five - ten + ten) / 5, UDINT#1 - UDINT#2 + UDINT#2];
END_VAR

TYPE Level : (low := (five - ten + ten) / 5, high := five - ten + 7); END_TYPE

VAR_GLOBAL
    variable_elements : ARRAY[0..1] OF UDINT := [(five - ten + ten) / 5, five - ten + 7];
    sized : ARRAY[0..(five - ten + ten) / 5] OF BYTE;
END_VAR

FUNCTION main : DINT
    VAR
        level : Level;
    END_VAR

    printf('UDINT 5 - UDINT 10 + 20 = %u$N', sum);                          // CHECK: UDINT 5 - UDINT 10 + 20 = 15
    printf('(UDINT#1 - UDINT#2) + 5 = %lld$N', parenthesized);              // CHECK-NEXT: (UDINT#1 - UDINT#2) + 5 = 4
    printf('constant elements = %lld, %lld$N', elements[0], elements[1]);   // CHECK-NEXT: constant elements = 1, 1
    printf('variable elements = %u, %u$N', variable_elements[0], variable_elements[1]);
    // CHECK-NEXT: variable elements = 1, 2
    printf('array bound gives a size of %u$N', SIZEOF(sized));              // CHECK-NEXT: array bound gives a size of 2
    level := low;
    printf('enum value low = %d$N', level);                                 // CHECK-NEXT: enum value low = 1
    level := high;
    printf('enum value high = %d$N', level);                                // CHECK-NEXT: enum value high = 2
END_FUNCTION
