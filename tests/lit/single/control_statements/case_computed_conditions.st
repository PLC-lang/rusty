// RUN: %COMPILE %s && %RUN | %CHECK %s
// A computed CASE condition selects the branch of the value that the validation compares: a NOT has the size of
// its operand, a negative result of two unsigned operands has the value of the type of the operation, and an
// operation has its full value, as in the initial value of a constant.
VAR_GLOBAL CONSTANT
    full : LINT := UDINT#4294967295 + UDINT#1;
END_VAR

FUNCTION pick : DINT
VAR_INPUT
    small : BYTE;
    wide : LINT;
END_VAR
VAR
    byNot, byRange, byFullValue : DINT;
END_VAR
    CASE small OF
        0..1:                   byNot := 1;
        (NOT BYTE#0)..BYTE#255: byNot := 2;
    END_CASE

    CASE wide OF
        0..(UDINT#0 - UDINT#1): byRange := 1;
        4294967296:             byRange := 2;
    END_CASE

    CASE wide OF
        UDINT#4294967295 + UDINT#1:                             byFullValue := 1;
        0:                                                      byFullValue := 2;
        (DINT#-2147483647 - 2)..DINT#-2147483647:               byFullValue := 3;
        (UDINT#4294967295 + UDINT#2)..(full + UDINT#10):        byFullValue := 4;
    END_CASE

    printf('%d %d %d$N', byNot, byRange, byFullValue);
END_FUNCTION

FUNCTION main : DINT
    pick(BYTE#255, LINT#4294967295);    // CHECK: 2 1 0
    pick(BYTE#1, LINT#4294967296);      // CHECK-NEXT: 1 2 1
    pick(BYTE#254, LINT#-1);            // CHECK-NEXT: 0 0 0
    pick(BYTE#0, LINT#0);               // CHECK-NEXT: 1 1 2
    pick(BYTE#0, LINT#4294967300);      // CHECK-NEXT: 1 0 4
    pick(BYTE#0, LINT#-2147483649);     // CHECK-NEXT: 1 0 3
END_FUNCTION
