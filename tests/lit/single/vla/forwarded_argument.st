// RUN: %COMPILE %s && %RUN | %CHECK %s
// A POU can pass its variable length array parameter on to a parameter of another POU. The callee
// sees the bounds and the elements of the original array.
FUNCTION sum : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
    VAR
        i : DINT;
    END_VAR

    FOR i := LOWER_BOUND(values, 1) TO UPPER_BOUND(values, 1) DO
        sum := sum + values[i];
    END_FOR
END_FUNCTION

FUNCTION sum_and_clear_last : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR

    sum_and_clear_last := sum(values);
    values[UPPER_BOUND(values, 1)] := 0;
END_FUNCTION

FUNCTION by_value : DINT
    VAR_INPUT
        values : ARRAY[*] OF DINT;
    END_VAR

    by_value := sum(values);
END_FUNCTION

FUNCTION_BLOCK Parent
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
    VAR
        total : DINT;
    END_VAR

    METHOD first : DINT
        first := values[LOWER_BOUND(values, 1)];
    END_METHOD

    total := sum(values);
    printf('parent %d..%d %d$N', LOWER_BOUND(values, 1), UPPER_BOUND(values, 1), total);
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Parent
    SUPER^(values := values);
    printf('child %d$N', total);
END_FUNCTION_BLOCK

FUNCTION into_block : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
    VAR
        parent : Parent;
    END_VAR

    parent(values);
    into_block := parent.total;
END_FUNCTION

FUNCTION use_stack : DINT
    VAR
        noise : ARRAY[0..63] OF LINT;
        i : DINT;
    END_VAR

    FOR i := 0 TO 63 DO
        noise[i] := 16#1111111111111111;
    END_FOR
    use_stack := i;
END_FUNCTION

FUNCTION main
    VAR
        local : ARRAY[2..5] OF DINT := [1, 2, 3, 4];
        child : Child;
    END_VAR

    printf('%d %d$N', sum_and_clear_last(local), local[5]);
    // CHECK: 10 0

    printf('%d$N', by_value(local));
    // CHECK: 6

    child(values := local);
    // CHECK: parent 2..5 6
    // CHECK: child 6

    // the body of the child has returned, the parameter still describes the array of this caller
    use_stack();
    printf('%d$N', child.first());
    // CHECK: 1

    printf('%d$N', into_block(local));
    // CHECK: parent 2..5 6
    // CHECK: 6
END_FUNCTION
