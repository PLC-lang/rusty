// RUN: %COMPILE %s && %RUN | %CHECK %s
// Arithmetic on bit strings passed to ANY_BIT retains the bit strings' width,
// wherever the bit-string operand sits in the expression.
FUNCTION main : DINT
VAR
    x : DWORD := DWORD#16#12345678;
    b : BYTE := BYTE#16#A5;
    b2 : BYTE := BYTE#16#5A;
    w : WORD := WORD#16#1234;
END_VAR
    // CHECK: 297031288
    printf('%u$N', ROL(ROR(x, 23) - 1, 23));
    // CHECK: 157
    printf('%u$N', ROL(ROR(b, 3) - 1, 3));
    // CHECK: 106
    printf('%u$N', ROL(1 - ROR(b, 3), 3));
    // CHECK: 149
    printf('%u$N', ROL(ROR(b, 3) - 1 - 1, 3));
    // CHECK: 255
    printf('%u$N', ROL(ROR(b, 3) + ROR(b2, 3), 3));
    // CHECK: 4652
    printf('%u$N', ROL(ROR(w, 3) - 1, 3));
    // CHECK: 3220
    printf('%u$N', ROL(ROR(w, 3) - ROR(b, 3), 3));
    // CHECK: 0
    printf('%u$N', ROR(ROL(b, 1) MOD 5, 3));
    main := 0;
END_FUNCTION
