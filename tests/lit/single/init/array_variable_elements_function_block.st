// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that an array of a FUNCTION_BLOCK can take its initial elements from
// other variables of the same function block, for every place an instance can
// live in.
FUNCTION_BLOCK fb
VAR_INPUT
    in : DINT := 3;
END_VAR
VAR_OUTPUT
    out : DINT := 4;
END_VAR
VAR
    x : DINT := 42;
    arr_mult : ARRAY[0..1] OF DINT := [2(x)];
    arr_list : ARRAY[0..2] OF DINT := [x, in, out];
    arr_expr : ARRAY[0..1] OF DINT := [x + in, 2 * out];
END_VAR
VAR_TEMP
    arr_temp : ARRAY[0..1] OF DINT := [x, in];
END_VAR
METHOD sum : DINT
VAR
    local : DINT := 100;
    arr_local : ARRAY[0..2] OF DINT := [local, x, in];
END_VAR
    sum := arr_local[0] + arr_local[1] + arr_local[2];
END_METHOD

    // A temporary array is initialized on every call, with the values of that call
    printf('temp %d %d$N', arr_temp[0], arr_temp[1]);
END_FUNCTION_BLOCK

FUNCTION_BLOCK outer
VAR
    inner : fb;
END_VAR
END_FUNCTION_BLOCK

VAR_GLOBAL
    global_fb : fb;
END_VAR

PROGRAM prog
VAR
    member_fb : fb;
    nested_fb : outer;
    array_fb : ARRAY[0..1] OF fb;
END_VAR
END_PROGRAM

FUNCTION print : DINT
VAR_IN_OUT
    instance : fb;
END_VAR
    printf('%d %d|%d %d %d|%d %d$N',
        instance.arr_mult[0], instance.arr_mult[1],
        instance.arr_list[0], instance.arr_list[1], instance.arr_list[2],
        instance.arr_expr[0], instance.arr_expr[1]);
END_FUNCTION

FUNCTION main : DINT
VAR
    stack_fb : fb;
END_VAR
    print(global_fb);          // CHECK: 42 42|42 3 4|45 8
    print(prog.member_fb);     // CHECK: 42 42|42 3 4|45 8
    print(prog.nested_fb.inner); // CHECK: 42 42|42 3 4|45 8
    print(prog.array_fb[0]);   // CHECK: 42 42|42 3 4|45 8
    print(prog.array_fb[1]);   // CHECK: 42 42|42 3 4|45 8
    print(stack_fb);           // CHECK: 42 42|42 3 4|45 8

    // The body and the method read the current values of the instance
    stack_fb.x := 1;
    stack_fb(in := 2);                    // CHECK: temp 1 2
    printf('%d$N', stack_fb.sum());       // CHECK: 103
    main := 0;
END_FUNCTION
