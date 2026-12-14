// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that an array literal with variable elements can be assigned inside
// the body of every control statement.
FUNCTION main : DINT
VAR
    x : DINT := 5;
    i : DINT;
    arr : ARRAY[0..1] OF DINT;
    filled : ARRAY[1..40] OF DINT;
END_VAR
    IF x > 0 THEN
        arr := [x, x + 1];
    END_IF
    printf('if: %d %d$N', arr[0], arr[1]);  // CHECK: if: 5 6

    IF x < 0 THEN
        arr := [0, 0];
    ELSIF x = 5 THEN
        arr := [x + 10, x];
    ELSE
        arr := [0, 0];
    END_IF
    printf('elsif: %d %d$N', arr[0], arr[1]);  // CHECK: elsif: 15 5

    IF x < 0 THEN
        arr := [0, 0];
    ELSE
        arr := [2(x + 20)];
    END_IF
    printf('else: %d %d$N', arr[0], arr[1]);  // CHECK: else: 25 25

    CASE x OF
        5: arr := [x, x * 2];
    ELSE
        arr := [0, 0];
    END_CASE
    printf('case: %d %d$N', arr[0], arr[1]);  // CHECK: case: 5 10

    CASE x OF
        1: arr := [0, 0];
    ELSE
        arr := [x * 3, x];
    END_CASE
    printf('case else: %d %d$N', arr[0], arr[1]);  // CHECK: case else: 15 5

    FOR i := 1 TO 3 DO
        arr := [i, x + i];
    END_FOR
    printf('for: %d %d$N', arr[0], arr[1]);  // CHECK: for: 3 8

    i := 0;
    WHILE i < 2 DO
        i := i + 1;
        arr := [i, i + x];
    END_WHILE
    printf('while: %d %d$N', arr[0], arr[1]);  // CHECK: while: 2 7

    REPEAT
        i := i + 1;
        arr := [i, i - x];
    UNTIL i >= 4
    END_REPEAT
    printf('repeat: %d %d$N', arr[0], arr[1]);  // CHECK: repeat: 4 -1

    // A repeat count that becomes a generated loop, nested in two statements
    IF x > 0 THEN
        FOR i := 1 TO 2 DO
            filled := [40(x + i)];
        END_FOR
    END_IF
    printf('nested: %d %d$N', filled[1], filled[40]);  // CHECK: nested: 7 7
    main := 0;
END_FUNCTION
