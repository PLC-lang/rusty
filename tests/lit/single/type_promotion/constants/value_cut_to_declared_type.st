// RUN: %COMPILE %s && %RUN | %CHECK %s
// A constant value that is outside the range of its declared type is cut to that type.
TYPE Percent : SINT(-100..100); END_TYPE

VAR_GLOBAL CONSTANT
    dint_of_udint_sum : DINT := UDINT#4294967295 + UDINT#1;
    byte_of_byte_sum : BYTE := BYTE#255 + BYTE#1;
    udint_of_negative : UDINT := DINT#-1;
    sint_of_literal : SINT := 200;
    int_of_word : INT := WORD#40000;
    dint_of_udint : DINT := UDINT#4294967295;
    subrange_of_literal : Percent := 300;

    // A constant that reads a cut constant reads the cut value
    lint_of_int : LINT := int_of_word;
    lint_of_dint : LINT := dint_of_udint;
    lint_of_subrange : LINT := subrange_of_literal;
END_VAR

FUNCTION main : DINT
    printf('DINT := UDINT#4294967295 + UDINT#1 = %d$N', dint_of_udint_sum); // CHECK: DINT := UDINT#4294967295 + UDINT#1 = 0
    printf('BYTE := BYTE#255 + BYTE#1 = %d$N', byte_of_byte_sum);           // CHECK-NEXT: BYTE := BYTE#255 + BYTE#1 = 0
    printf('UDINT := DINT#-1 = %u$N', udint_of_negative);                   // CHECK-NEXT: UDINT := DINT#-1 = 4294967295
    printf('SINT := 200 = %d$N', sint_of_literal);                          // CHECK-NEXT: SINT := 200 = -56
    printf('INT := WORD#40000 = %d$N', int_of_word);                        // CHECK-NEXT: INT := WORD#40000 = -25536
    printf('DINT := UDINT#4294967295 = %d$N', dint_of_udint);               // CHECK-NEXT: DINT := UDINT#4294967295 = -1
    printf('SINT(-100..100) := 300 = %d$N', subrange_of_literal);            // CHECK-NEXT: SINT(-100..100) := 300 = 44
    printf('LINT := INT constant of WORD#40000 = %lld$N', lint_of_int);     // CHECK-NEXT: LINT := INT constant of WORD#40000 = -25536
    printf('LINT := DINT constant of UDINT#4294967295 = %lld$N', lint_of_dint);
    // CHECK-NEXT: LINT := DINT constant of UDINT#4294967295 = -1
    printf('LINT := SINT(-100..100) constant of 300 = %lld$N', lint_of_subrange);
    // CHECK-NEXT: LINT := SINT(-100..100) constant of 300 = 44
END_FUNCTION
