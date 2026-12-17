// RUN: %COMPILE %s && %RUN | %CHECK %s
// An operation in a constant keeps its mathematical value when that value is outside the range of the operand types.
VAR_GLOBAL CONSTANT
    cu : USINT := 200;
    cs : SINT := -1;
    big : UDINT := 4000000000;

    // Sums, differences and products
    byte_sum : LINT := BYTE#255 + BYTE#1;
    udint_sum : LINT := UDINT#4294967295 + UDINT#1;
    dint_sum : LINT := DINT#2147483647 + DINT#1;
    literal_sum : LINT := 2147483647 + 1;
    dint_difference : LINT := DINT#-2147483647 - DINT#2;
    udint_product : LINT := UDINT#65536 * UDINT#65536;
    doubled_constant : LINT := big * 2;

    // Operands of different signedness
    mixed_sum : LINT := UDINT#4000000000 + DINT#-1;
    mixed_difference : LINT := cs - big;

    // Negations
    negated_usint : LINT := -cu;
    negated_udint : LINT := -big;
    negated_minimum : LINT := -(DINT#-2147483647 - 1);

    // Operations on a value outside the range
    doubled_sum : LINT := (BYTE#255 + BYTE#1) * 2;
    halved_sum : LINT := (UDINT#4294967295 + UDINT#1) / UDINT#2;
    sum_remainder : LINT := (UDINT#4294967295 + UDINT#1) MOD 10;
    sum_is_zero : BOOL := (BYTE#255 + BYTE#1) = BYTE#0;
    sum_as_lreal : LREAL := UDINT#4294967295 + UDINT#1;

    // Literals without a type have no sign, their results can be above the LINT range
    ulint_literal_sum : ULINT := 9223372036854775807 + 1;
    ulint_literal_product : ULINT := 2 * 9223372036854775807;
    lword_literal_sum : LWORD := 16#FFFFFFFF00000000 + 16#FF;
    ulint_literal_and_constant : ULINT := 9223372036854775807 + big;
END_VAR

FUNCTION main : DINT
    printf('BYTE#255 + BYTE#1 = %lld$N', byte_sum);                         // CHECK: BYTE#255 + BYTE#1 = 256
    printf('UDINT#4294967295 + UDINT#1 = %lld$N', udint_sum);               // CHECK-NEXT: UDINT#4294967295 + UDINT#1 = 4294967296
    printf('DINT#2147483647 + DINT#1 = %lld$N', dint_sum);                  // CHECK-NEXT: DINT#2147483647 + DINT#1 = 2147483648
    printf('2147483647 + 1 = %lld$N', literal_sum);                         // CHECK-NEXT: 2147483647 + 1 = 2147483648
    printf('DINT#-2147483647 - DINT#2 = %lld$N', dint_difference);          // CHECK-NEXT: DINT#-2147483647 - DINT#2 = -2147483649
    printf('UDINT#65536 * UDINT#65536 = %lld$N', udint_product);            // CHECK-NEXT: UDINT#65536 * UDINT#65536 = 4294967296
    printf('UDINT constant 4000000000 * 2 = %lld$N', doubled_constant);     // CHECK-NEXT: UDINT constant 4000000000 * 2 = 8000000000

    printf('UDINT#4000000000 + DINT#-1 = %lld$N', mixed_sum);               // CHECK-NEXT: UDINT#4000000000 + DINT#-1 = 3999999999
    printf('SINT -1 - UDINT 4000000000 = %lld$N', mixed_difference);        // CHECK-NEXT: SINT -1 - UDINT 4000000000 = -4000000001

    printf('-USINT constant 200 = %lld$N', negated_usint);                  // CHECK-NEXT: -USINT constant 200 = -200
    printf('-UDINT constant 4000000000 = %lld$N', negated_udint);           // CHECK-NEXT: -UDINT constant 4000000000 = -4000000000
    printf('-(DINT#-2147483647 - 1) = %lld$N', negated_minimum);            // CHECK-NEXT: -(DINT#-2147483647 - 1) = 2147483648

    printf('(BYTE#255 + BYTE#1) * 2 = %lld$N', doubled_sum);                // CHECK-NEXT: (BYTE#255 + BYTE#1) * 2 = 512
    printf('(UDINT#4294967295 + UDINT#1) / UDINT#2 = %lld$N', halved_sum);  // CHECK-NEXT: (UDINT#4294967295 + UDINT#1) / UDINT#2 = 2147483648
    printf('(UDINT#4294967295 + UDINT#1) MOD 10 = %lld$N', sum_remainder);  // CHECK-NEXT: (UDINT#4294967295 + UDINT#1) MOD 10 = 6
    printf('(BYTE#255 + BYTE#1) = BYTE#0 is %d$N', sum_is_zero);            // CHECK-NEXT: (BYTE#255 + BYTE#1) = BYTE#0 is 0
    printf('LREAL := UDINT#4294967295 + UDINT#1 = %.1f$N', sum_as_lreal);   // CHECK-NEXT: LREAL := UDINT#4294967295 + UDINT#1 = 4294967296.0

    printf('9223372036854775807 + 1 = %llu$N', ulint_literal_sum);          // CHECK-NEXT: 9223372036854775807 + 1 = 9223372036854775808
    printf('2 * 9223372036854775807 = %llu$N', ulint_literal_product);      // CHECK-NEXT: 2 * 9223372036854775807 = 18446744073709551614
    printf('16#FFFFFFFF00000000 + 16#FF = %llu$N', lword_literal_sum);      // CHECK-NEXT: 16#FFFFFFFF00000000 + 16#FF = 18446744069414584575
    printf('9223372036854775807 + UDINT constant 4000000000 = %llu$N', ulint_literal_and_constant);
    // CHECK-NEXT: 9223372036854775807 + UDINT constant 4000000000 = 9223372040854775807
END_FUNCTION
