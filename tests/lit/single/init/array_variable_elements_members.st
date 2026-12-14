// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that the elements of an array initializer in a function block can call methods, read
// properties, use THIS and SUPER, pass output arguments and read a bit with a variable index.
FUNCTION_BLOCK Parent
VAR
    pv : DINT := 11;
END_VAR
METHOD parent_value : DINT
    parent_value := pv * 2;
END_METHOD
METHOD shared : DINT
    shared := 1;
END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK Inner
VAR
    v : DINT := 9;
END_VAR
METHOD get : DINT
VAR_INPUT
    offset : DINT;
END_VAR
    get := v + offset;
END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Parent
VAR
    x : DINT := 5;
    inst : Inner;
    flags : DWORD := 16#4;
    bit : DINT := 2;
    out_value : DINT;
    own_call : ARRAY[0..1] OF DINT := [add(x, 1), add(b := 2, a := x)];
    inherited_call : ARRAY[0..1] OF DINT := [parent_value(), SUPER^.parent_value() + 1];
    overridden : ARRAY[0..1] OF DINT := [shared(), SUPER^.shared()];
    member_call : ARRAY[0..1] OF DINT := [inst.get(x), inst.get(offset := 1)];
    this_access : ARRAY[0..2] OF DINT := [THIS^.x, THIS^.add(1, 1), THIS^.pv];
    super_access : ARRAY[0..1] OF DINT := [SUPER^.pv, SUPER^.pv + x];
    bits : ARRAY[0..1] OF BOOL := [flags.%Xbit, flags.%X0];
    with_output : ARRAY[0..1] OF DINT := [split(x, out_value), split(a := 3, o => out_value)];
    prop : ARRAY[0..1] OF DINT := [val, val + 1];
END_VAR
METHOD add : DINT
VAR_INPUT
    a, b : DINT;
END_VAR
    add := a + b;
END_METHOD
METHOD shared : DINT
    shared := 2;
END_METHOD
METHOD split : DINT
VAR_INPUT
    a : DINT;
END_VAR
VAR_OUTPUT
    o : DINT;
END_VAR
    o := a * 3;
    split := a * 2;
END_METHOD
PROPERTY_GET val : DINT
    val := x + 100;
END_PROPERTY
END_FUNCTION_BLOCK

VAR_GLOBAL
    global_instance : Child;
END_VAR

FUNCTION print : DINT
VAR_IN_OUT
    c : Child;
END_VAR
    printf('own: %d %d$N', c.own_call[0], c.own_call[1]);
    printf('inherited: %d %d$N', c.inherited_call[0], c.inherited_call[1]);
    printf('overridden: %d %d$N', c.overridden[0], c.overridden[1]);
    printf('member: %d %d$N', c.member_call[0], c.member_call[1]);
    printf('this: %d %d %d$N', c.this_access[0], c.this_access[1], c.this_access[2]);
    printf('super: %d %d$N', c.super_access[0], c.super_access[1]);
    printf('bits: %d %d$N', c.bits[0], c.bits[1]);
    printf('output: %d %d %d$N', c.with_output[0], c.with_output[1], c.out_value);
    printf('property: %d %d$N', c.prop[0], c.prop[1]);
END_FUNCTION

FUNCTION main : DINT
VAR
    stack_instance : Child;
END_VAR
    // CHECK: own: 6 7
    // CHECK: inherited: 22 23
    // CHECK: overridden: 2 1
    // CHECK: member: 14 10
    // CHECK: this: 5 2 11
    // CHECK: super: 11 16
    // CHECK: bits: 1 0
    // CHECK: output: 10 6 9
    // CHECK: property: 105 106
    print(stack_instance);

    // CHECK: own: 6 7
    // CHECK: inherited: 22 23
    // CHECK: overridden: 2 1
    // CHECK: member: 14 10
    // CHECK: this: 5 2 11
    // CHECK: super: 11 16
    // CHECK: bits: 1 0
    // CHECK: output: 10 6 9
    // CHECK: property: 105 106
    print(global_instance);
    main := 0;
END_FUNCTION
