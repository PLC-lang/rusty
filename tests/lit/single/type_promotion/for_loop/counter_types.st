// RUN: %COMPILE %s && %RUN | %CHECK %s
// Counters of every type that fits in a LINT end at their end value, also an unsigned counter with a signed step.
TYPE Color : (Red, Green, Blue); END_TYPE

FUNCTION main : DINT
    VAR
        ud : UDINT;
        c : Color;
        n : DINT;
        after : LINT;
    END_VAR

    n := 0;
    FOR ud := 2400000000 TO 2000000000 BY -100000000 DO
        n := n + 1;
        IF n > 100 THEN EXIT; END_IF
    END_FOR
    after := ud;
    printf('UDINT 2400000000 TO 2000000000 BY -100000000 = %d, after = %lld$N', n, after);
    // CHECK: UDINT 2400000000 TO 2000000000 BY -100000000 = 5, after = 1900000000

    n := 0;
    FOR c := Red TO Blue DO
        n := n + 1;
        IF n > 100 THEN EXIT; END_IF
    END_FOR
    printf('Color Red TO Blue = %d$N', n);                                       // CHECK-NEXT: Color Red TO Blue = 3
END_FUNCTION
