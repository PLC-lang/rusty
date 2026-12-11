// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that variable elements in the array initializer of a PROGRAM work for
// every array shape and every segment form of the initializer.
PROGRAM prog
VAR CONSTANT
    C : DINT := 7;
END_VAR
VAR
    x : DINT := 5;
    y : DINT := 6;
    arr_offset : ARRAY[-2..0] OF DINT := [x, y, C];
    arr_partial : ARRAY[0..3] OF DINT := [x, y];
    arr_partial_mult : ARRAY[0..3] OF DINT := [2(x)];
    arr_segments : ARRAY[0..5] OF DINT := [2(x), C, 2(y), 1];
    arr_multi_dim : ARRAY[0..1, 0..1] OF DINT := [x, C, 2(y)];
    arr_loop : ARRAY[1..40] OF DINT := [40(x)];
    arr_loop_segment : ARRAY[1..40] OF DINT := [y, 38(x + C), y];
    arr_loop_multi_dim : ARRAY[0..5, 0..5] OF DINT := [36(y)];
END_VAR
END_PROGRAM

FUNCTION main : DINT
    printf('%d %d %d$N', prog.arr_offset[-2], prog.arr_offset[-1], prog.arr_offset[0]);  // CHECK: 5 6 7

    // Elements without a value stay zero
    printf('%d %d %d %d$N', prog.arr_partial[0], prog.arr_partial[1], prog.arr_partial[2], prog.arr_partial[3]);  // CHECK: 5 6 0 0
    printf('%d %d %d %d$N', prog.arr_partial_mult[0], prog.arr_partial_mult[1], prog.arr_partial_mult[2], prog.arr_partial_mult[3]);  // CHECK: 5 5 0 0

    printf('%d %d %d %d %d %d$N', prog.arr_segments[0], prog.arr_segments[1], prog.arr_segments[2], prog.arr_segments[3], prog.arr_segments[4], prog.arr_segments[5]);  // CHECK: 5 5 7 6 6 1

    // Multi-dimensional arrays fill in row-major order
    printf('%d %d %d %d$N', prog.arr_multi_dim[0, 0], prog.arr_multi_dim[0, 1], prog.arr_multi_dim[1, 0], prog.arr_multi_dim[1, 1]);  // CHECK: 5 7 6 6

    // Large multipliers are initialized by a loop
    printf('%d %d %d$N', prog.arr_loop[1], prog.arr_loop[20], prog.arr_loop[40]);  // CHECK: 5 5 5
    printf('%d %d %d %d$N', prog.arr_loop_segment[1], prog.arr_loop_segment[2], prog.arr_loop_segment[39], prog.arr_loop_segment[40]);  // CHECK: 6 12 12 6
    printf('%d %d %d$N', prog.arr_loop_multi_dim[0, 0], prog.arr_loop_multi_dim[2, 3], prog.arr_loop_multi_dim[5, 5]);  // CHECK: 6 6 6
    main := 0;
END_FUNCTION
