// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that an array of a PROGRAM can take its initial elements from other
// variables of the same program.
PROGRAM prog
VAR_INPUT
    in : DINT := 3;
END_VAR
VAR_OUTPUT
    out : DINT := 4;
    arr_out : ARRAY[0..1] OF DINT := [in, out];
END_VAR
VAR
    x : DINT := 42;
    y : DINT := 7;
    zero : DINT;
    arr_mult : ARRAY[0..2] OF DINT := [3(x)];
    arr_list : ARRAY[0..3] OF DINT := [x, y, x, y];
    arr_mixed : ARRAY[0..3] OF DINT := [1, 2(x), y];
    arr_zero : ARRAY[0..1] OF DINT := [2(zero)];
    arr_expr : ARRAY[0..2] OF DINT := [x + 1, -y, x * y - in];
    arr_mult_expr : ARRAY[0..1] OF DINT := [2(x + y)];
    arr_blocks : ARRAY[0..1] OF DINT := [in, out];
END_VAR
END_PROGRAM

FUNCTION main : DINT
    // Multiplied: all get the value of x
    printf('%d %d %d$N', prog.arr_mult[0], prog.arr_mult[1], prog.arr_mult[2]);  // CHECK: 42 42 42

    // Expression list: alternating x and y
    printf('%d %d %d %d$N', prog.arr_list[0], prog.arr_list[1], prog.arr_list[2], prog.arr_list[3]);  // CHECK: 42 7 42 7

    // Literals, a multiplied segment and a single variable
    printf('%d %d %d %d$N', prog.arr_mixed[0], prog.arr_mixed[1], prog.arr_mixed[2], prog.arr_mixed[3]);  // CHECK: 1 42 42 7

    // A variable without an initializer is zero
    printf('%d %d$N', prog.arr_zero[0], prog.arr_zero[1]);  // CHECK: 0 0

    // Expressions over variables
    printf('%d %d %d$N', prog.arr_expr[0], prog.arr_expr[1], prog.arr_expr[2]);  // CHECK: 43 -7 291
    printf('%d %d$N', prog.arr_mult_expr[0], prog.arr_mult_expr[1]);  // CHECK: 49 49

    // Inputs and outputs as elements, in a VAR and in a VAR_OUTPUT array
    printf('%d %d$N', prog.arr_blocks[0], prog.arr_blocks[1]);  // CHECK: 3 4
    printf('%d %d$N', prog.arr_out[0], prog.arr_out[1]);  // CHECK: 3 4

    // The elements are copies, later writes to the variable do not change them
    prog.x := 1;
    printf('%d$N', prog.arr_mult[0]);  // CHECK: 42
    main := 0;
END_FUNCTION
