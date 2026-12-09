// RUN: %COMPILE %s && %RUN | %CHECK %s
// XFAIL: *
// For a LINT counter, a next value past the type's limit wraps before the end test and the loop goes on.
FUNCTION main : DINT
    VAR
        l : LINT;
        n : DINT;
    END_VAR

    n := 0;
    FOR l := 9223372036854775800 TO 9223372036854775807 BY 5 DO
        n := n + 1;
        IF n > 1000 THEN EXIT; END_IF
    END_FOR
    printf('LINT 9223372036854775800 TO 9223372036854775807 BY 5 = %d$N', n);  // CHECK: LINT 9223372036854775800 TO 9223372036854775807 BY 5 = 2
END_FUNCTION
