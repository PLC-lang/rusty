// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that an array initializer can use constants of the POU and global
// constants, alone and together with variables, in every kind of POU.
VAR_GLOBAL CONSTANT
    GC : DINT := 9;
    GN : DINT := 2;
END_VAR

VAR_GLOBAL
    garr_const : ARRAY[0..1] OF DINT := [2(GC)];
    garr_const_mult : ARRAY[0..1] OF DINT := [(GN)(GC + 1)];
END_VAR

PROGRAM prog
VAR CONSTANT
    C : DINT := 7;
    N : DINT := 2;
END_VAR
VAR
    x : DINT := 5;
    arr_local_const : ARRAY[0..1] OF DINT := [2(C)];
    arr_global_const : ARRAY[0..1] OF DINT := [GC, C];
    arr_const_expr : ARRAY[0..1] OF DINT := [2(C + GC + 1)];
    arr_const_and_var : ARRAY[0..2] OF DINT := [C, 2(x)];
    arr_const_var_expr : ARRAY[0..1] OF DINT := [2(C + x)];
    arr_const_mult : ARRAY[0..1] OF DINT := [(N)(77)];
    arr_const_mult_var : ARRAY[0..1] OF DINT := [(N)(x)];
    arr_global_mult_var : ARRAY[0..1] OF DINT := [(GN)(x)];
END_VAR
END_PROGRAM

FUNCTION_BLOCK fb
VAR CONSTANT
    C : DINT := 70;
    N : DINT := 2;
END_VAR
VAR
    x : DINT := 50;
    arr_local_const : ARRAY[0..1] OF DINT := [2(C)];
    arr_const_and_var : ARRAY[0..2] OF DINT := [C, x, GC];
    arr_const_var_expr : ARRAY[0..1] OF DINT := [2(C + x)];
    arr_const_mult_var : ARRAY[0..1] OF DINT := [(N)(x)];
END_VAR
END_FUNCTION_BLOCK

VAR_GLOBAL
    global_fb : fb;
END_VAR

FUNCTION print : DINT
VAR_IN_OUT
    instance : fb;
END_VAR
    printf('%d %d|%d %d %d|%d %d|%d %d$N',
        instance.arr_local_const[0], instance.arr_local_const[1],
        instance.arr_const_and_var[0], instance.arr_const_and_var[1], instance.arr_const_and_var[2],
        instance.arr_const_var_expr[0], instance.arr_const_var_expr[1],
        instance.arr_const_mult_var[0], instance.arr_const_mult_var[1]);
END_FUNCTION

FUNCTION main : DINT
VAR CONSTANT
    C : DINT := 700;
END_VAR
VAR
    x : DINT := 500;
    stack_fb : fb;
    arr_local_const : ARRAY[0..1] OF DINT := [2(C)];
    arr_const_and_var : ARRAY[0..2] OF DINT := [C, x, GC];
    arr_const_var_expr : ARRAY[0..1] OF DINT := [2(C + x)];
END_VAR
    // Global arrays
    printf('%d %d$N', garr_const[0], garr_const[1]);  // CHECK: 9 9
    printf('%d %d$N', garr_const_mult[0], garr_const_mult[1]);  // CHECK: 10 10

    // PROGRAM: constants only
    printf('%d %d$N', prog.arr_local_const[0], prog.arr_local_const[1]);  // CHECK: 7 7
    printf('%d %d$N', prog.arr_global_const[0], prog.arr_global_const[1]);  // CHECK: 9 7
    printf('%d %d$N', prog.arr_const_expr[0], prog.arr_const_expr[1]);  // CHECK: 17 17

    // PROGRAM: constants together with variables
    printf('%d %d %d$N', prog.arr_const_and_var[0], prog.arr_const_and_var[1], prog.arr_const_and_var[2]);  // CHECK: 7 5 5
    printf('%d %d$N', prog.arr_const_var_expr[0], prog.arr_const_var_expr[1]);  // CHECK: 12 12

    // PROGRAM: constants as the multiplier
    printf('%d %d$N', prog.arr_const_mult[0], prog.arr_const_mult[1]);  // CHECK: 77 77
    printf('%d %d$N', prog.arr_const_mult_var[0], prog.arr_const_mult_var[1]);  // CHECK: 5 5
    printf('%d %d$N', prog.arr_global_mult_var[0], prog.arr_global_mult_var[1]);  // CHECK: 5 5

    // FUNCTION_BLOCK: a global instance and a stack instance
    print(global_fb);  // CHECK: 70 70|70 50 9|120 120|50 50
    print(stack_fb);   // CHECK: 70 70|70 50 9|120 120|50 50

    // FUNCTION
    printf('%d %d$N', arr_local_const[0], arr_local_const[1]);  // CHECK: 700 700
    printf('%d %d %d$N', arr_const_and_var[0], arr_const_and_var[1], arr_const_and_var[2]);  // CHECK: 700 500 9
    printf('%d %d$N', arr_const_var_expr[0], arr_const_var_expr[1]);  // CHECK: 1200 1200
    main := 0;
END_FUNCTION
