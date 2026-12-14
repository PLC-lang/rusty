// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that an array literal with variable elements can be the value of a struct literal member.
TYPE Holder : STRUCT
    count : DINT := 3;
    values : ARRAY[0..1] OF DINT := [8, 9];
END_STRUCT
END_TYPE

TYPE Outer : STRUCT
    id : DINT;
    inner : Holder;
    rows : ARRAY[0..1] OF ARRAY[0..1] OF DINT;
END_STRUCT
END_TYPE

FUNCTION_BLOCK fb
VAR
    x : DINT := 5;
    holders : ARRAY[0..1] OF Holder := [(count := x, values := [x, 2]), (count := 1, values := [3, x])];
    only_array : ARRAY[0..1] OF Holder := [(values := [x, 2]), (values := [3, x])];
    looped : ARRAY[0..39] OF Holder := [40((count := x, values := [x, x + 1]))];
    outers : ARRAY[0..1] OF Outer := [(id := x, inner := (count := 1, values := [x, 2]), rows := [[x, 1], [2, x]]), (id := 2)];
    single : Outer;
END_VAR

METHOD assign
    single := (id := x + 1, inner := (values := [x + 2, x + 3]));
END_METHOD
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    y : DINT := 7;
    local : Holder;
    f : fb;
END_VAR
    printf('%d %d %d$N', f.holders[0].count, f.holders[0].values[0], f.holders[0].values[1]);  // CHECK: 5 5 2
    printf('%d %d %d$N', f.holders[1].count, f.holders[1].values[0], f.holders[1].values[1]);  // CHECK: 1 3 5

    // A member that the literal does not name keeps its initial value
    printf('%d %d %d$N', f.only_array[0].count, f.only_array[0].values[0], f.only_array[0].values[1]);  // CHECK: 3 5 2
    printf('%d %d %d$N', f.only_array[1].count, f.only_array[1].values[0], f.only_array[1].values[1]);  // CHECK: 3 3 5
    printf('%d %d %d$N', f.looped[0].count, f.looped[0].values[0], f.looped[0].values[1]);  // CHECK: 5 5 6
    printf('%d %d %d$N', f.looped[39].count, f.looped[39].values[0], f.looped[39].values[1]);  // CHECK: 5 5 6

    // Struct literals in struct literals, and an array of arrays as a member
    printf('%d %d %d %d$N', f.outers[0].id, f.outers[0].inner.count, f.outers[0].inner.values[0], f.outers[0].inner.values[1]);  // CHECK: 5 1 5 2
    printf('%d %d %d %d$N', f.outers[0].rows[0][0], f.outers[0].rows[0][1], f.outers[0].rows[1][0], f.outers[0].rows[1][1]);  // CHECK: 5 1 2 5
    printf('%d %d %d$N', f.outers[1].id, f.outers[1].inner.count, f.outers[1].inner.values[0]);  // CHECK: 2 3 8

    // Assignments in a body
    f.assign();
    printf('%d %d %d %d$N', f.single.id, f.single.inner.count, f.single.inner.values[0], f.single.inner.values[1]);  // CHECK: 6 3 7 8
    local := (count := y, values := [y, y + 1]);
    printf('%d %d %d$N', local.count, local.values[0], local.values[1]);  // CHECK: 7 7 8
    main := 0;
END_FUNCTION
