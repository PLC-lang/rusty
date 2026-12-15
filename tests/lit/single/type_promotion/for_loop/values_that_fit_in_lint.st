// RUN: %PLC --check --error-format clang %s 2>&1 | %CHECK --allow-empty %s
// The bare compiler runs without the lit error config, so no diagnostic is ignored.
// Counter, start, end and step values that fit in a LINT report no diagnostic.
TYPE Color : (Red, Green, Blue); END_TYPE
TYPE Small : INT(0..10); END_TYPE

// A generic POU's body is not compiled; its concrete implementations are checked as POUs
FUNCTION count<T : ANY_INT> : DINT
    VAR_INPUT
        lo : T;
        hi : T;
    END_VAR
    VAR
        i : T;
    END_VAR
    FOR i := lo TO hi DO count := count + 1; END_FOR
END_FUNCTION

FUNCTION count__DINT : DINT
    VAR_INPUT
        lo : DINT;
        hi : DINT;
    END_VAR
    VAR
        i : DINT;
    END_VAR
    FOR i := lo TO hi DO count__DINT := count__DINT + 1; END_FOR
END_FUNCTION

FUNCTION main : DINT
    VAR
        d : DINT;
        ud : UDINT;
        l : LINT;
        bt : BYTE;
        c : Color;
        s : Small;
    END_VAR

    FOR d := 0 TO ud BY bt DO END_FOR
    FOR l := ud TO d DO END_FOR
    FOR c := Red TO Blue DO END_FOR
    FOR s := 0 TO 10 DO END_FOR

    // A FOR loop does not report conversion warnings for its counter, start and end values
    FOR ud := 0 TO 10 DO END_FOR
    FOR d := 0 TO ud DO END_FOR

    main := count(DINT#1, DINT#3);
END_FUNCTION

// CHECK-NOT: {{.*}}error{{.*}}
// CHECK-NOT: {{.*}}warning{{.*}}
