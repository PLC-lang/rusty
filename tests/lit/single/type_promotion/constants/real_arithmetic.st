// RUN: %COMPILE %s && %RUN | %CHECK %s
// An operation on REAL values in a constant is computed with the precision of an LREAL.
VAR_GLOBAL CONSTANT
    tenth : REAL := 0.1;
    quotient : LREAL := REAL#1.0 / REAL#3.0;
    literal_quotient : LREAL := 1.0 / 3.0;
    sum : LREAL := REAL#0.1 + REAL#0.2;
    constant_sum : LREAL := tenth + tenth;
    integer_sum : LREAL := 16777217 + REAL#0.0;
END_VAR

FUNCTION main : DINT
    printf('REAL#1.0 / REAL#3.0 = %.17g$N', quotient);          // CHECK: REAL#1.0 / REAL#3.0 = 0.33333333333333331
    printf('1.0 / 3.0 = %.17g$N', literal_quotient);            // CHECK-NEXT: 1.0 / 3.0 = 0.33333333333333331
    printf('REAL#0.1 + REAL#0.2 = %.17g$N', sum);               // CHECK-NEXT: REAL#0.1 + REAL#0.2 = 0.30000000000000004
    printf('REAL constant 0.1 + itself = %.17g$N', constant_sum);
    // CHECK-NEXT: REAL constant 0.1 + itself = 0.20000000000000001
    printf('16777217 + REAL#0.0 = %.17g$N', integer_sum);       // CHECK-NEXT: 16777217 + REAL#0.0 = 16777217
END_FUNCTION
