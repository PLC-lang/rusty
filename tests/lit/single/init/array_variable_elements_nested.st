// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that the initializer of an array of arrays can read variables at every nesting level.
TYPE Row : ARRAY[0..1] OF DINT; END_TYPE

TYPE Holder : STRUCT
    rows : ARRAY[0..1] OF Row;
END_STRUCT
END_TYPE

FUNCTION_BLOCK fb
VAR
    x : DINT := 5;
    all_variable : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[x, 1], [2, x]];
    constant_row : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[x, 1], [3, 4]];
    repeated : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [2([x, x + 1])];
    looped : ARRAY[0..39] OF ARRAY[1..40] OF DINT := [40([40(x)])];
    three_levels : ARRAY[0..1] OF ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[[x, 1], [2, x]], [[3, x], [x, 4]]];
    aliased : ARRAY[0..1] OF Row := [[x, 1], [2, x]];
    two_dimensions : ARRAY[0..1] OF ARRAY[0..1, 0..1] OF DINT := [[x, 1, 2, 3], [4(x)]];
    holder : Holder;
END_VAR

METHOD assign
    holder.rows := [[x + 1, 1], [2, x + 2]];
    all_variable[1] := [x * 2, x * 3];
END_METHOD
END_FUNCTION_BLOCK

VAR_GLOBAL
    g : DINT := 4;
    global_rows : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[g, 1], [2, g + 1]];
END_VAR

FUNCTION main : DINT
VAR
    y : DINT := 7;
    local : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[y, 1], [2, y]];
    f : fb;
END_VAR
    printf('%d %d %d %d$N', f.all_variable[0][0], f.all_variable[0][1], f.all_variable[1][0], f.all_variable[1][1]);  // CHECK: 5 1 2 5
    printf('%d %d %d %d$N', f.constant_row[0][0], f.constant_row[0][1], f.constant_row[1][0], f.constant_row[1][1]);  // CHECK: 5 1 3 4
    printf('%d %d %d %d$N', f.repeated[0][0], f.repeated[0][1], f.repeated[1][0], f.repeated[1][1]);  // CHECK: 5 6 5 6
    printf('%d %d %d %d$N', f.looped[0][1], f.looped[0][40], f.looped[39][1], f.looped[39][40]);  // CHECK: 5 5 5 5
    printf('%d %d %d %d$N', f.three_levels[0][0][0], f.three_levels[0][0][1], f.three_levels[0][1][0], f.three_levels[0][1][1]);  // CHECK: 5 1 2 5
    printf('%d %d %d %d$N', f.three_levels[1][0][0], f.three_levels[1][0][1], f.three_levels[1][1][0], f.three_levels[1][1][1]);  // CHECK: 3 5 5 4
    printf('%d %d %d %d$N', f.aliased[0][0], f.aliased[0][1], f.aliased[1][0], f.aliased[1][1]);  // CHECK: 5 1 2 5
    printf('%d %d %d %d$N', f.two_dimensions[0][0, 0], f.two_dimensions[0][0, 1], f.two_dimensions[0][1, 0], f.two_dimensions[0][1, 1]);  // CHECK: 5 1 2 3
    printf('%d %d %d %d$N', f.two_dimensions[1][0, 0], f.two_dimensions[1][0, 1], f.two_dimensions[1][1, 0], f.two_dimensions[1][1, 1]);  // CHECK: 5 5 5 5
    printf('%d %d %d %d$N', global_rows[0][0], global_rows[0][1], global_rows[1][0], global_rows[1][1]);  // CHECK: 4 1 2 5
    printf('%d %d %d %d$N', local[0][0], local[0][1], local[1][0], local[1][1]);  // CHECK: 7 1 2 7

    // Assignments in a body, to a member of a struct and to one row
    f.assign();
    printf('%d %d %d %d$N', f.holder.rows[0][0], f.holder.rows[0][1], f.holder.rows[1][0], f.holder.rows[1][1]);  // CHECK: 6 1 2 7
    printf('%d %d %d %d$N', f.all_variable[0][0], f.all_variable[0][1], f.all_variable[1][0], f.all_variable[1][1]);  // CHECK: 5 1 10 15
    main := 0;
END_FUNCTION
