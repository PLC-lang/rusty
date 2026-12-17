// RUN: %COMPILE %s && %RUN | %CHECK %s
// XFAIL: *
// The NOT of an unsigned value has the size of its operand in each declaration that can hold a constant expression.
TYPE MyByte : BYTE; END_TYPE

VAR_GLOBAL CONSTANT
    alias_zero : MyByte := 0;
    not_alias : LINT := NOT alias_zero;

    // Declared types other than LINT
    in_word : WORD := NOT BYTE#0;
    in_udint : UDINT := NOT BYTE#0;
    in_dint : DINT := NOT BYTE#0;
    in_lreal : LREAL := NOT BYTE#0;
    byte_of_literal : BYTE := NOT 16#0F;
    word_of_literal : WORD := NOT 16#0F;

    // Array elements and array bounds
    elements : ARRAY[0..1] OF LINT := [NOT BYTE#0, NOT WORD#0];
    last_index : DINT := NOT BYTE#16#FC;
END_VAR

VAR_GLOBAL
    variable_elements : ARRAY[0..1] OF LINT := [NOT BYTE#0, NOT WORD#0];
    sized : ARRAY[0..last_index] OF BYTE;
END_VAR

FUNCTION_BLOCK Holder
    VAR CONSTANT
        member_not : LINT := NOT BYTE#0;
    END_VAR

    printf('function block constant = %lld$N', member_not);
END_FUNCTION_BLOCK

FUNCTION main : DINT
    VAR CONSTANT
        local_not : LINT := NOT BYTE#0;
    END_VAR
    VAR
        holder : Holder;
    END_VAR

    printf('NOT of alias of BYTE = %lld$N', not_alias);             // CHECK: NOT of alias of BYTE = 255
    printf('WORD := NOT BYTE#0 = %d$N', in_word);                   // CHECK-NEXT: WORD := NOT BYTE#0 = 255
    printf('UDINT := NOT BYTE#0 = %u$N', in_udint);                 // CHECK-NEXT: UDINT := NOT BYTE#0 = 255
    printf('DINT := NOT BYTE#0 = %d$N', in_dint);                   // CHECK-NEXT: DINT := NOT BYTE#0 = 255
    printf('LREAL := NOT BYTE#0 = %.1f$N', in_lreal);               // CHECK-NEXT: LREAL := NOT BYTE#0 = 255.0
    printf('BYTE := NOT 16#0F = %d$N', byte_of_literal);            // CHECK-NEXT: BYTE := NOT 16#0F = 240
    printf('WORD := NOT 16#0F = %d$N', word_of_literal);            // CHECK-NEXT: WORD := NOT 16#0F = 65520
    printf('constant array = %lld, %lld$N', elements[0], elements[1]);
    // CHECK-NEXT: constant array = 255, 65535
    printf('variable array = %lld, %lld$N', variable_elements[0], variable_elements[1]);
    // CHECK-NEXT: variable array = 255, 65535
    printf('array with last index NOT BYTE#16#FC has %d bytes$N', SIZEOF(sized));
    // CHECK-NEXT: array with last index NOT BYTE#16#FC has 4 bytes
    printf('local constant = %lld$N', local_not);                   // CHECK-NEXT: local constant = 255
    holder();                                                       // CHECK-NEXT: function block constant = 255
END_FUNCTION
