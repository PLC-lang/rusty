// RUN: %COMPILE %s && %RUN | %CHECK %s
// A negative result of unsigned operands in the initializer of a variable has the value that it has in a statement.
// In an array element, only the last operation has that value.
VAR_GLOBAL
    difference : UDINT := UDINT#0 - UDINT#1;
    quotient : LINT := (UDINT#0 - UDINT#1) / UDINT#2;
    remainder : LINT := (UDINT#0 - UDINT#1) MOD UDINT#10;
    negation : LINT := -(UDINT#0 - UDINT#1);
    is_greater : BOOL := (UDINT#0 - UDINT#1) > UDINT#0;
    elements : ARRAY[0..1] OF LINT := [UDINT#0 - UDINT#1, UDINT#3 - UDINT#5];
END_VAR

FUNCTION main : DINT
    VAR
        local_quotient : LINT := (UDINT#0 - UDINT#1) / UDINT#2;
        statement : LINT;
    END_VAR

    statement := (UDINT#0 - UDINT#1) / UDINT#2;
    printf('statement (UDINT#0 - UDINT#1) / UDINT#2 = %lld$N', statement);  // CHECK: statement (UDINT#0 - UDINT#1) / UDINT#2 = 2147483647
    printf('UDINT := UDINT#0 - UDINT#1 = %u$N', difference);                // CHECK-NEXT: UDINT := UDINT#0 - UDINT#1 = 4294967295
    printf('(UDINT#0 - UDINT#1) / UDINT#2 = %lld$N', quotient);             // CHECK-NEXT: (UDINT#0 - UDINT#1) / UDINT#2 = 2147483647
    printf('(UDINT#0 - UDINT#1) MOD UDINT#10 = %lld$N', remainder);         // CHECK-NEXT: (UDINT#0 - UDINT#1) MOD UDINT#10 = 5
    printf('-(UDINT#0 - UDINT#1) = %lld$N', negation);                      // CHECK-NEXT: -(UDINT#0 - UDINT#1) = -4294967295
    printf('(UDINT#0 - UDINT#1) > UDINT#0 is %d$N', is_greater);            // CHECK-NEXT: (UDINT#0 - UDINT#1) > UDINT#0 is 1
    printf('array elements = %lld, %lld$N', elements[0], elements[1]);      // CHECK-NEXT: array elements = 4294967295, 4294967294
    printf('local variable = %lld$N', local_quotient);                      // CHECK-NEXT: local variable = 2147483647
END_FUNCTION
