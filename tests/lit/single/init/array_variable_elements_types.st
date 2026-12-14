// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that variable elements in the array initializer of a PROGRAM work for
// every element type and every kind of element expression.
TYPE Point : STRUCT
    x : DINT;
    y : DINT;
END_STRUCT
END_TYPE

TYPE Holder : STRUCT
    count : DINT;
    values : ARRAY[0..1] OF DINT;
END_STRUCT
END_TYPE

TYPE Wide : LINT; END_TYPE

// A struct member is not the constant that has its name
VAR_GLOBAL CONSTANT
    x : DINT := 98;
    y : DINT := 99;
END_VAR

PROGRAM prog
VAR CONSTANT
    CS : STRING := 'const';
    CR : REAL := 1.5;
END_VAR
VAR
    i : DINT := 5;
    small : SINT := -3;
    r : REAL := 2.5;
    s : STRING := 'hello';
    b : BOOL := TRUE;
    pt : Point := (x := 1, y := 2);
    source : ARRAY[0..1] OF DINT := [11, 12];
    arr_real : ARRAY[0..2] OF REAL := [r, CR, r + CR];
    arr_string : ARRAY[0..1] OF STRING := [s, CS];
    arr_bool : ARRAY[0..2] OF BOOL := [b, NOT b, i > 3];
    arr_widened : ARRAY[0..1] OF LINT := [i, small];
    arr_struct : ARRAY[0..1] OF Point := [(x := i, y := 9), (x := 3, y := i + 1)];
    arr_from_struct : ARRAY[0..1] OF DINT := [pt.x, pt.y];
    arr_from_array : ARRAY[0..1] OF DINT := [source[1], source[i - 5]];
    arr_ref : ARRAY[0..1] OF REF_TO DINT := [REF(i), REF(pt.y)];
    holder : Holder := (count := i, values := [2(i)]);
    wide : SINT := 1;
    arr_cast : ARRAY[0..1] OF LINT := [Wide#3000000000, wide];
END_VAR
END_PROGRAM

FUNCTION main : DINT
    printf('%.1f %.1f %.1f$N', prog.arr_real[0], prog.arr_real[1], prog.arr_real[2]);  // CHECK: 2.5 1.5 4.0
    printf('%s %s$N', REF(prog.arr_string[0]), REF(prog.arr_string[1]));  // CHECK: hello const
    printf('%d %d %d$N', prog.arr_bool[0], prog.arr_bool[1], prog.arr_bool[2]);  // CHECK: 1 0 1
    printf('%lld %lld$N', prog.arr_widened[0], prog.arr_widened[1]);  // CHECK: 5 -3

    // Struct elements whose members read variables
    printf('%d %d %d %d$N', prog.arr_struct[0].x, prog.arr_struct[0].y, prog.arr_struct[1].x, prog.arr_struct[1].y);  // CHECK: 5 9 3 6

    // Elements read from a struct member and from an array element
    printf('%d %d$N', prog.arr_from_struct[0], prog.arr_from_struct[1]);  // CHECK: 1 2
    printf('%d %d$N', prog.arr_from_array[0], prog.arr_from_array[1]);  // CHECK: 12 11

    // References point to the variables of the program
    prog.i := 50;
    printf('%d %d$N', prog.arr_ref[0]^, prog.arr_ref[1]^);  // CHECK: 50 2

    // An array member of a struct literal
    printf('%d %d %d$N', prog.holder.count, prog.holder.values[0], prog.holder.values[1]);  // CHECK: 5 5 5

    // A typed cast keeps its type when a variable has the same name
    printf('%lld %lld$N', prog.arr_cast[0], prog.arr_cast[1]);  // CHECK: 3000000000 1
    main := 0;
END_FUNCTION
