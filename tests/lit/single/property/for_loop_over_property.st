// RUN: %COMPILE %s && %RUN | %CHECK %s
// A property can be the counter, the end value or the step of a FOR loop, also when it is read through a method
// table: without a qualifier inside its function block, through THIS^, an interface, a pointer or a reference.
INTERFACE itf
    PROPERTY_GET limit : DINT
    END_PROPERTY
END_INTERFACE

FUNCTION_BLOCK fb IMPLEMENTS itf
VAR
    small_value : USINT;
    current : DINT;
END_VAR
    PROPERTY_GET limit : DINT
        limit := 6;
    END_PROPERTY

    PROPERTY_GET stride : DINT
        stride := 2;
    END_PROPERTY

    PROPERTY_GET small : USINT
        small := small_value;
    END_PROPERTY
    PROPERTY_SET small : USINT
        small_value := small;
    END_PROPERTY

    PROPERTY_GET counter : DINT
        counter := current;
    END_PROPERTY
    PROPERTY_SET counter : DINT
        current := counter;
    END_PROPERTY

    METHOD inside : DINT
        FOR counter := 0 TO 6 BY stride DO
            inside := inside + 1;
        END_FOR
        FOR THIS^.counter := 0 TO THIS^.limit BY THIS^.stride DO
            inside := inside + 1;
        END_FOR
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main : DINT
    VAR
        f : fb;
        i : itf;
        pf : REF_TO fb;
        rf : REFERENCE TO fb;
        k : DINT;
        n : DINT;
    END_VAR

    n := 0;
    FOR f.small := 10 TO 1 BY -3 DO
        n := n + 1;
        IF n > 100 THEN EXIT; END_IF
    END_FOR
    printf('USINT property 10 TO 1 BY -3 = %d, after = %d$N', n, f.small);
    // CHECK: USINT property 10 TO 1 BY -3 = 4, after = 254

    n := 0;
    FOR k := 0 TO f.limit BY f.stride DO
        n := n + 1;
        IF n > 100 THEN EXIT; END_IF
    END_FOR
    printf('DINT 0 TO limit BY stride = %d$N', n);
    // CHECK-NEXT: DINT 0 TO limit BY stride = 4

    printf('inside the function block = %d$N', f.inside());
    // CHECK-NEXT: inside the function block = 8

    i := f;
    pf := REF(f);
    rf REF= f;
    n := 0;
    FOR k := 0 TO i.limit DO n := n + 1; END_FOR
    FOR k := 0 TO pf^.limit BY pf^.stride DO n := n + 1; END_FOR
    FOR k := 0 TO rf.limit BY rf.stride DO n := n + 1; END_FOR
    printf('interface, pointer and reference = %d$N', n);
    // CHECK-NEXT: interface, pointer and reference = 15
END_FUNCTION
