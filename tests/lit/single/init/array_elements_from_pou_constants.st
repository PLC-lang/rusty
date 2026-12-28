// RUN: %COMPILE %s && %RUN | %CHECK %s
// The array initializers of a program or function block can use the constants of that POU and of
// the function blocks that it extends, as element values and as repeat counts.

VAR_GLOBAL CONSTANT
    GLOBAL_COUNT : DINT := 2;
END_VAR

VAR_GLOBAL
    global_value : DINT := 4;
END_VAR

FUNCTION_BLOCK Parent
VAR CONSTANT
    PARENT_COUNT : DINT := 2;
    PARENT_VALUE : DINT := 8;
END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Parent
VAR CONSTANT
    COUNT : DINT := 2;
    VALUE : DINT := 5;
END_VAR
VAR
    values : ARRAY[0..1] OF DINT := [VALUE, VALUE * 2];
    repeated : ARRAY[0..1] OF DINT := [2(VALUE)];
    counted : ARRAY[0..1] OF DINT := [(COUNT)(VALUE)];
    inherited : ARRAY[0..1] OF DINT := [PARENT_VALUE, PARENT_VALUE + VALUE];
    by_inherited_count : ARRAY[0..1] OF DINT := [(PARENT_COUNT)(VALUE + 1)];
    by_global_count : ARRAY[0..1] OF DINT := [(GLOBAL_COUNT)(VALUE + 2)];
END_VAR
END_FUNCTION_BLOCK

PROGRAM prog
VAR CONSTANT
    COUNT : DINT := 3;
    VALUE : DINT := 7;
END_VAR
VAR
    values : ARRAY[0..1] OF DINT := [VALUE, VALUE + 1];
    counted : ARRAY[0..3] OF DINT := [(COUNT)(VALUE), 1];
    // A global variable is not part of the instance, the constructor can read it
    from_global : ARRAY[0..1] OF DINT := [2(global_value)];
END_VAR
VAR_TEMP
    // A temporary array is initialized in the body, where the instance is in scope
    from_instance : ARRAY[0..1] OF DINT := [values[0], values[1] + 1];
END_VAR
    printf('temp: %d %d$N', from_instance[0], from_instance[1]);
END_PROGRAM

VAR_GLOBAL
    global_instance : Child;
END_VAR

FUNCTION print : DINT
VAR_IN_OUT
    c : Child;
END_VAR
    printf('values: %d %d$N', c.values[0], c.values[1]);
    printf('repeated: %d %d$N', c.repeated[0], c.repeated[1]);
    printf('counted: %d %d$N', c.counted[0], c.counted[1]);
    printf('inherited: %d %d$N', c.inherited[0], c.inherited[1]);
    printf('inherited count: %d %d$N', c.by_inherited_count[0], c.by_inherited_count[1]);
    printf('global count: %d %d$N', c.by_global_count[0], c.by_global_count[1]);
END_FUNCTION

FUNCTION main : DINT
VAR
    stack_instance : Child;
END_VAR
    // CHECK: values: 5 10
    // CHECK: repeated: 5 5
    // CHECK: counted: 5 5
    // CHECK: inherited: 8 13
    // CHECK: inherited count: 6 6
    // CHECK: global count: 7 7
    print(stack_instance);

    // CHECK: values: 5 10
    // CHECK: repeated: 5 5
    // CHECK: counted: 5 5
    // CHECK: inherited: 8 13
    // CHECK: inherited count: 6 6
    // CHECK: global count: 7 7
    print(global_instance);

    // CHECK: program: 7 8 | 7 7 7 1 | 4 4
    printf('program: %d %d | %d %d %d %d | %d %d$N', prog.values[0], prog.values[1],
        prog.counted[0], prog.counted[1], prog.counted[2], prog.counted[3],
        prog.from_global[0], prog.from_global[1]);

    // CHECK: temp: 7 9
    prog();
    main := 0;
END_FUNCTION
