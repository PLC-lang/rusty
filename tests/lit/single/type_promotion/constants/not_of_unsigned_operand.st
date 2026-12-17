// RUN: %COMPILE %s && %RUN | %CHECK %s
// XFAIL: *
// The NOT of an unsigned value has the size of its operand, in a constant as in a statement.
VAR_GLOBAL CONSTANT
    mask : BYTE := 16#0F;
    cu : USINT := 200;
    big : UDINT := 4000000000;

    // Operand types
    not_byte : LINT := NOT BYTE#0;
    not_word : LINT := NOT WORD#0;
    not_dword : LINT := NOT DWORD#0;
    not_usint : LINT := NOT USINT#0;
    not_udint : LINT := NOT UDINT#0;
    not_lword : ULINT := NOT LWORD#0;

    // Operands that are constants or expressions
    not_mask : LINT := NOT mask;
    not_cu : LINT := NOT cu;
    not_big : LINT := NOT big;
    not_of_or : LINT := NOT (BYTE#1 OR BYTE#2);
    not_of_sum : LINT := NOT (WORD#1 + BYTE#2);
    not_of_not : LINT := NOT NOT BYTE#1;

    // Operations on the result
    not_plus_one : LINT := (NOT BYTE#0) + 1;
    not_negated : LINT := -(NOT BYTE#0);
    not_halved : LINT := (NOT BYTE#0) / 2;
    not_and : LINT := (NOT BYTE#0) AND 16#1FF;
    not_xor : LINT := (NOT BYTE#0) XOR BYTE#1;
    lword_halved : LINT := (NOT LWORD#0) / 2;
    not_is_positive : BOOL := (NOT BYTE#0) > 0;
    not_is_255 : BOOL := (NOT BYTE#0) = 255;

    // Signed and BOOL operands
    not_sint : LINT := NOT SINT#0;
    not_dint : LINT := NOT DINT#5;
    not_literal : LINT := NOT 0;
    not_true : BOOL := NOT TRUE;
END_VAR

FUNCTION main : DINT
    VAR
        zero : BYTE := 0;
        statement : LINT;
    END_VAR

    statement := NOT zero;
    printf('statement NOT BYTE 0 = %lld$N', statement);             // CHECK: statement NOT BYTE 0 = 255

    printf('NOT BYTE#0 = %lld$N', not_byte);                        // CHECK-NEXT: NOT BYTE#0 = 255
    printf('NOT WORD#0 = %lld$N', not_word);                        // CHECK-NEXT: NOT WORD#0 = 65535
    printf('NOT DWORD#0 = %lld$N', not_dword);                      // CHECK-NEXT: NOT DWORD#0 = 4294967295
    printf('NOT USINT#0 = %lld$N', not_usint);                      // CHECK-NEXT: NOT USINT#0 = 255
    printf('NOT UDINT#0 = %lld$N', not_udint);                      // CHECK-NEXT: NOT UDINT#0 = 4294967295
    printf('NOT LWORD#0 = %llu$N', not_lword);                      // CHECK-NEXT: NOT LWORD#0 = 18446744073709551615

    printf('NOT BYTE constant 16#0F = %lld$N', not_mask);           // CHECK-NEXT: NOT BYTE constant 16#0F = 240
    printf('NOT USINT constant 200 = %lld$N', not_cu);              // CHECK-NEXT: NOT USINT constant 200 = 55
    printf('NOT UDINT constant 4000000000 = %lld$N', not_big);      // CHECK-NEXT: NOT UDINT constant 4000000000 = 294967295
    printf('NOT (BYTE#1 OR BYTE#2) = %lld$N', not_of_or);           // CHECK-NEXT: NOT (BYTE#1 OR BYTE#2) = 252
    printf('NOT (WORD#1 + BYTE#2) = %lld$N', not_of_sum);           // CHECK-NEXT: NOT (WORD#1 + BYTE#2) = 65532
    printf('NOT NOT BYTE#1 = %lld$N', not_of_not);                  // CHECK-NEXT: NOT NOT BYTE#1 = 1

    printf('(NOT BYTE#0) + 1 = %lld$N', not_plus_one);              // CHECK-NEXT: (NOT BYTE#0) + 1 = 256
    printf('-(NOT BYTE#0) = %lld$N', not_negated);                  // CHECK-NEXT: -(NOT BYTE#0) = -255
    printf('(NOT BYTE#0) / 2 = %lld$N', not_halved);                // CHECK-NEXT: (NOT BYTE#0) / 2 = 127
    printf('(NOT BYTE#0) AND 16#1FF = %lld$N', not_and);            // CHECK-NEXT: (NOT BYTE#0) AND 16#1FF = 255
    printf('(NOT BYTE#0) XOR BYTE#1 = %lld$N', not_xor);            // CHECK-NEXT: (NOT BYTE#0) XOR BYTE#1 = 254
    printf('(NOT LWORD#0) / 2 = %lld$N', lword_halved);             // CHECK-NEXT: (NOT LWORD#0) / 2 = 9223372036854775807
    printf('(NOT BYTE#0) > 0 = %d$N', not_is_positive);             // CHECK-NEXT: (NOT BYTE#0) > 0 = 1
    printf('(NOT BYTE#0) = 255 = %d$N', not_is_255);                // CHECK-NEXT: (NOT BYTE#0) = 255 = 1

    printf('NOT SINT#0 = %lld$N', not_sint);                        // CHECK-NEXT: NOT SINT#0 = -1
    printf('NOT DINT#5 = %lld$N', not_dint);                        // CHECK-NEXT: NOT DINT#5 = -6
    printf('NOT 0 = %lld$N', not_literal);                          // CHECK-NEXT: NOT 0 = -1
    printf('NOT TRUE = %d$N', not_true);                            // CHECK-NEXT: NOT TRUE = 0
END_FUNCTION
