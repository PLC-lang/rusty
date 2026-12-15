// RUN: %COMPILE %s && %RUN | %CHECK %s
// An array initializer is rejected only for a name that the constructor of this unit cannot
// resolve. Inputs of functions and methods, external function blocks, initializers that fold to
// a constant, and names that resolve to a type, a function or a global are accepted.

TYPE Color : (RED := 1, GREEN, BLUE); END_TYPE

TYPE Point : STRUCT
    x, y : DINT;
END_STRUCT END_TYPE

VAR_GLOBAL CONSTANT
    COUNT : DINT := 2;
END_VAR

VAR_GLOBAL
    global_color : Color := BLUE;
    global_value : DINT := 4;
END_VAR

FUNCTION twice : DINT
VAR_INPUT
    value : DINT;
END_VAR
    twice := value * 2;
END_FUNCTION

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
    // These variables have the names of a type and of a function; the initializers do not read them
    color : Color := RED;
    point : Point;
    twice : DINT := 1;
    colors : ARRAY[0..1] OF Color := [Color.GREEN, global_color];
    sizes : ARRAY[0..1] OF DINT := [SIZEOF(Point), 2];
    doubled : ARRAY[0..1] OF DINT := [twice(global_value), 3];
    // A repeat count from a global constant is resolved in the constructor
    pointers : ARRAY[0..1] OF REF_TO DINT := [(COUNT)(0)];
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
    // CHECK: type and function names: 2 3 | 8 2 | 8 3
    printf('type and function names: %d %d | %d %d | %d %d$N', prog.colors[0], prog.colors[1],
        prog.sizes[0], prog.sizes[1], prog.doubled[0], prog.doubled[1]);
    // CHECK: pointers: 1 1
    printf('pointers: %d %d$N', prog.pointers[0] = 0, prog.pointers[1] = 0);
    main := 0;
END_FUNCTION
