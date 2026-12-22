// RUN: %COMPILE %s && %RUN | %CHECK %s
// A computed CASE condition selects the branch of the value that the validation compares: a NOT has the size of
// its operand, and a negative result of two unsigned operands has the value of the type of the operation.
FUNCTION pick : DINT
VAR_INPUT
    small : BYTE;
    wide : LINT;
END_VAR
VAR
    byNot, byRange : DINT;
END_VAR
    CASE small OF
        0..1:                   byNot := 1;
        (NOT BYTE#0)..BYTE#255: byNot := 2;
    END_CASE

    CASE wide OF
        0..(UDINT#0 - UDINT#1): byRange := 1;
        4294967296:             byRange := 2;
    END_CASE

    printf('%d %d$N', byNot, byRange);
END_FUNCTION

FUNCTION main : DINT
    pick(BYTE#255, LINT#4294967295);    // CHECK: 2 1
    pick(BYTE#1, LINT#4294967296);      // CHECK-NEXT: 1 2
    pick(BYTE#254, LINT#-1);            // CHECK-NEXT: 0 0
END_FUNCTION
