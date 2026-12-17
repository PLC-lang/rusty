// RUN: %COMPILE %s && %RUN | %CHECK %s
// XFAIL: *
// An LREAL constant that is initialized from a REAL value is read as an LREAL.
VAR_GLOBAL CONSTANT
    tenth : REAL := 0.1;
    wide : LREAL := tenth;
    wide_literal : LREAL := REAL#0.1;
    wide_negation : LREAL := -tenth;
END_VAR

FUNCTION main : DINT
    VAR
        copy : LREAL;
    END_VAR

    copy := wide;
    printf('copy of LREAL := REAL constant 0.1 = %.17g$N', copy);   // CHECK: copy of LREAL := REAL constant 0.1 = 0.10000000000000001
    printf('LREAL := REAL constant 0.1 = %.17g$N', wide);           // CHECK-NEXT: LREAL := REAL constant 0.1 = 0.10000000000000001
    printf('LREAL := REAL#0.1 = %.17g$N', wide_literal);            // CHECK-NEXT: LREAL := REAL#0.1 = 0.10000000000000001
    printf('LREAL := -REAL constant 0.1 = %.17g$N', wide_negation); // CHECK-NEXT: LREAL := -REAL constant 0.1 = -0.10000000000000001
END_FUNCTION
