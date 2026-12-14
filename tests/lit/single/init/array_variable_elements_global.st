// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that a global array can take its initial elements from other global
// variables, and that POU arrays can take them from global variables.
VAR_GLOBAL
    g : DINT := 4;
    h : DINT := 6;
    garr_mult : ARRAY[0..1] OF DINT := [2(g)];
    garr_list : ARRAY[0..2] OF DINT := [g, h, 1];
    garr_expr : ARRAY[0..2] OF DINT := [g + h, 2(g * h)];
    garr_loop : ARRAY[1..40] OF DINT := [40(g)];
    garr_body : ARRAY[0..1] OF DINT;
END_VAR

PROGRAM prog
VAR
    h : DINT := 60;
    arr_global : ARRAY[0..1] OF DINT := [2(g)];
    arr_shadow : ARRAY[0..1] OF DINT := [g, h];
END_VAR
END_PROGRAM

FUNCTION main : DINT
VAR
    arr_global : ARRAY[0..1] OF DINT := [g, garr_list[1]];
END_VAR
    printf('%d %d$N', garr_mult[0], garr_mult[1]);  // CHECK: 4 4
    printf('%d %d %d$N', garr_list[0], garr_list[1], garr_list[2]);  // CHECK: 4 6 1
    printf('%d %d %d$N', garr_expr[0], garr_expr[1], garr_expr[2]);  // CHECK: 10 24 24
    printf('%d %d$N', garr_loop[1], garr_loop[40]);  // CHECK: 4 4

    // A program array reads the global, a program variable hides a global of the same name
    printf('%d %d$N', prog.arr_global[0], prog.arr_global[1]);  // CHECK: 4 4
    printf('%d %d$N', prog.arr_shadow[0], prog.arr_shadow[1]);  // CHECK: 4 60

    printf('%d %d$N', arr_global[0], arr_global[1]);  // CHECK: 4 6

    // An assignment in a body lowers a global array target in the same way
    garr_body := [h, arr_global[0]];
    printf('%d %d$N', garr_body[0], garr_body[1]);  // CHECK: 6 4
    main := 0;
END_FUNCTION
