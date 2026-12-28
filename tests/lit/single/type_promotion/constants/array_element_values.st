// RUN: %COMPILE %s && %RUN | %CHECK %s
// An element of an array initializer has the full value of its expression, cut to the type of the element. A negative
// result of unsigned operands in its last operation is cut to the type of that operation. A variable that is no array
// has the value that the expression has in a statement.
VAR_GLOBAL CONSTANT
    big : UDINT := 4000000000;
    five : UDINT := 5;
    ten : UDINT := 10;
END_VAR

VAR_GLOBAL
    sum : LINT := big + big;
    sums : ARRAY[0..0] OF LINT := [big + big];
    quotient : LINT := (five - ten) / five;
    quotients : ARRAY[0..0] OF LINT := [(five - ten) / five];
    literal_operands : ARRAY[0..0] OF LINT := [five - 10];
    bit_strings : ARRAY[0..0] OF LINT := [BYTE#5 - BYTE#10];
    fraction : LREAL := REAL#0.1;
    fractions : ARRAY[0..0] OF LREAL := [REAL#0.1];
END_VAR

FUNCTION main : DINT
    VAR
        statement : LINT;
    END_VAR

    // a result above the range of the operands
    printf('variable big + big = %lld$N', sum);                             // CHECK: variable big + big = 3705032704
    printf('element big + big = %lld$N', sums[0]);                          // CHECK-NEXT: element big + big = 8000000000

    // a negative result as an operand
    printf('variable (five - ten) / five = %lld$N', quotient);              // CHECK-NEXT: variable (five - ten) / five = 858993458
    printf('element (five - ten) / five = %lld$N', quotients[0]);           // CHECK-NEXT: element (five - ten) / five = 4294967295

    // a negative result of the last operation
    statement := five - 10;
    printf('statement five - 10 = %lld$N', statement);                      // CHECK-NEXT: statement five - 10 = 4294967291
    printf('element five - 10 = %lld$N', literal_operands[0]);              // CHECK-NEXT: element five - 10 = 4294967291
    statement := BYTE#5 - BYTE#10;
    printf('statement BYTE#5 - BYTE#10 = %lld$N', statement);               // CHECK-NEXT: statement BYTE#5 - BYTE#10 = 251
    printf('element BYTE#5 - BYTE#10 = %lld$N', bit_strings[0]);            // CHECK-NEXT: element BYTE#5 - BYTE#10 = 251

    // a real keeps the precision of the evaluator
    printf('variable LREAL := REAL#0.1 = %.12f$N', fraction);               // CHECK-NEXT: variable LREAL := REAL#0.1 = 0.100000001490
    printf('element LREAL := REAL#0.1 = %.12f$N', fractions[0]);            // CHECK-NEXT: element LREAL := REAL#0.1 = 0.100000000000
END_FUNCTION
