// RUN: %COMPILE %s && %RUN | %CHECK %s
// Array initializers read the variables of the function blocks that their function block extends.

FUNCTION_BLOCK Grandparent
VAR
    from_grandparent : DINT := 5;
END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK Parent EXTENDS Grandparent
VAR
    from_parent : DINT := 11;
    unset       : DINT;
END_VAR
VAR_INPUT
    parent_input : DINT := 3;
END_VAR
VAR_OUTPUT
    parent_output : DINT := 4;
END_VAR
VAR CONSTANT
    PARENT_COUNT : DINT := 2;
    PARENT_VALUE : DINT := 8;
END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Parent
VAR
    own        : DINT := 21;
    list       : ARRAY[0..3] OF DINT := [own, from_parent, unset, from_parent + own];
    multiplied : ARRAY[0..1] OF DINT := [2(from_parent)];
    distant    : ARRAY[0..1] OF DINT := [from_grandparent, from_grandparent + from_parent];
    looped     : ARRAY[0..39] OF DINT := [40(from_parent)];
    blocks     : ARRAY[0..2] OF DINT := [parent_input, parent_output, PARENT_VALUE];
    counted    : ARRAY[0..1] OF DINT := [(PARENT_COUNT)(parent_input)];
END_VAR

METHOD print_from_body
VAR
    assigned : ARRAY[0..1] OF DINT;
END_VAR
    assigned := [from_parent, from_grandparent];
    printf('body: %d %d$N', assigned[0], assigned[1]);
    assigned := [SUPER^.from_parent + 1, SUPER^.unset];
    printf('super: %d %d$N', assigned[0], assigned[1]);
END_METHOD
END_FUNCTION_BLOCK

VAR_GLOBAL
    global_instance : Child;
END_VAR

FUNCTION main : DINT
VAR
    stack_instance : Child;
END_VAR
    // CHECK: stack list: 21 11 0 32
    printf('stack list: %d %d %d %d$N', stack_instance.list[0], stack_instance.list[1], stack_instance.list[2], stack_instance.list[3]);
    // CHECK: stack multiplied: 11 11
    printf('stack multiplied: %d %d$N', stack_instance.multiplied[0], stack_instance.multiplied[1]);
    // CHECK: stack distant: 5 16
    printf('stack distant: %d %d$N', stack_instance.distant[0], stack_instance.distant[1]);
    // CHECK: stack looped: 11 11
    printf('stack looped: %d %d$N', stack_instance.looped[0], stack_instance.looped[39]);
    // CHECK: stack blocks: 3 4 8
    printf('stack blocks: %d %d %d$N', stack_instance.blocks[0], stack_instance.blocks[1], stack_instance.blocks[2]);
    // CHECK: stack counted: 3 3
    printf('stack counted: %d %d$N', stack_instance.counted[0], stack_instance.counted[1]);

    // CHECK: global list: 21 11 0 32
    printf('global list: %d %d %d %d$N', global_instance.list[0], global_instance.list[1], global_instance.list[2], global_instance.list[3]);
    // CHECK: global multiplied: 11 11
    printf('global multiplied: %d %d$N', global_instance.multiplied[0], global_instance.multiplied[1]);
    // CHECK: global distant: 5 16
    printf('global distant: %d %d$N', global_instance.distant[0], global_instance.distant[1]);
    // CHECK: global looped: 11 11
    printf('global looped: %d %d$N', global_instance.looped[0], global_instance.looped[39]);
    // CHECK: global blocks: 3 4 8
    printf('global blocks: %d %d %d$N', global_instance.blocks[0], global_instance.blocks[1], global_instance.blocks[2]);
    // CHECK: global counted: 3 3
    printf('global counted: %d %d$N', global_instance.counted[0], global_instance.counted[1]);

    // CHECK: body: 11 5
    // CHECK: super: 12 0
    stack_instance.print_from_body();
    main := 0;
END_FUNCTION
