// RUN: %COMPILE %s && %RUN | %CHECK %s
// An array initializer that reads a variable is rejected only where a constructor of this unit
// assigns it. Inputs of functions and methods, external function blocks, and initializers that
// fold to a constant are not checked.

{external}
FUNCTION_BLOCK Library
VAR
    size : DINT;
    sizes : ARRAY[0..1] OF DINT := [size, size];
END_VAR
END_FUNCTION_BLOCK

FUNCTION sum : DINT
VAR_INPUT
    start : DINT;
    values : ARRAY[0..1] OF DINT := [start, start];
END_VAR
    sum := start + values[0] + values[1];
END_FUNCTION

FUNCTION_BLOCK Block
VAR
    offset : DINT := 3;
END_VAR
METHOD first : DINT
VAR_INPUT
    start : DINT;
    values : ARRAY[0..1] OF DINT := [offset, start];
END_VAR
    first := values[0] + offset;
END_METHOD
END_FUNCTION_BLOCK

PROGRAM prog
VAR
    flag : BOOL := TRUE;
    // The right operand is never evaluated, the initializer is the constant `[FALSE, TRUE]`
    folded : ARRAY[0..1] OF BOOL := [FALSE AND_THEN flag, TRUE OR_ELSE flag];
END_VAR
END_PROGRAM

FUNCTION main : DINT
VAR
    values : ARRAY[0..1] OF DINT := [10, 20];
    block : Block;
END_VAR
    // CHECK: function input: 35
    printf('function input: %d$N', sum(5, values));
    // CHECK: method input: 13
    printf('method input: %d$N', block.first(5, values));
    // CHECK: folded: 0 1
    printf('folded: %d %d$N', prog.folded[0], prog.folded[1]);
    main := 0;
END_FUNCTION
