// RUN: %COMPILE %s && %RUN | %CHECK %s
// A function block receives a variable length array VAR_IN_OUT with the bounds and the data of
// the array the caller passed. The body, a method, an action, and a child block access it. The
// array can be a member or a VAR_IN_OUT of the calling function block.
FUNCTION_BLOCK Parent
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR

    METHOD first : DINT
        first := values[LOWER_BOUND(values, 1)];
    END_METHOD

    printf('body %d..%d$N', LOWER_BOUND(values, 1), UPPER_BOUND(values, 1));
    values[UPPER_BOUND(values, 1)] := 40;
END_FUNCTION_BLOCK

ACTION Parent.double
    values[LOWER_BOUND(values, 1)] := values[LOWER_BOUND(values, 1)] * 2;
END_ACTION

FUNCTION_BLOCK Child EXTENDS Parent
    printf('child %d$N', values[UPPER_BOUND(values, 1)]);
END_FUNCTION_BLOCK

FUNCTION_BLOCK Grid
    VAR_IN_OUT
        cells : ARRAY[*, *] OF INT;
    END_VAR

    printf('grid %d..%d, %d..%d$N', LOWER_BOUND(cells, 1), UPPER_BOUND(cells, 1), LOWER_BOUND(cells, 2), UPPER_BOUND(cells, 2));
    cells[LOWER_BOUND(cells, 1), UPPER_BOUND(cells, 2)] := 5;
END_FUNCTION_BLOCK

FUNCTION_BLOCK Caller
    VAR
        own : ARRAY[10..12] OF DINT := [1, 2, 3];
        callee : Parent;
    END_VAR
    VAR_IN_OUT
        passed : ARRAY[5..6] OF DINT;
    END_VAR

    callee(own);
    printf('%d %d$N', callee.first(), own[12]);
    callee(passed);
    printf('%d$N', callee.first());
END_FUNCTION_BLOCK

VAR_GLOBAL
    shared : ARRAY[-1..1] OF DINT := [7, 8, 9];
END_VAR

FUNCTION main
    VAR
        parent : Parent;
        child : Child;
        grid : Grid;
        local : ARRAY[2..5] OF DINT := [1, 2, 3, 4];
        table : ARRAY[0..1, 3..4] OF INT;
        caller : Caller;
        pair : ARRAY[5..6] OF DINT := [50, 60];
    END_VAR

    parent(local);
    // CHECK: body 2..5
    printf('%d %d$N', parent.first(), local[5]);
    // CHECK: 1 40

    parent.double(local);
    printf('%d %d$N', parent.first(), local[2]);
    // CHECK: 2 2

    parent(values := shared);
    // CHECK: body -1..1
    printf('%d %d$N', parent.first(), shared[1]);
    // CHECK: 7 40

    child(values := local);
    // CHECK: child 40
    printf('%d$N', child.first());
    // CHECK: 2

    grid(table);
    // CHECK: grid 0..1, 3..4
    printf('%d$N', table[0, 4]);
    // CHECK: 5

    caller(passed := pair);
    // CHECK: body 10..12
    // CHECK: 1 40
    // CHECK: body 5..6
    // CHECK: 50
    printf('%d$N', pair[6]);
    // CHECK: 40
END_FUNCTION
