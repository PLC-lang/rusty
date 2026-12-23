// RUN: %COMPILE %s && %RUN | %CHECK %s

// A bare name in a structure literal of an initial or default value keeps the default binding. The
// initial value of a function's local is split into assignments to its members, which bind by the
// member's type, like an assignment in the body. The initial value of a variable of an enum type
// in a function block, program or class is the member of that enum.
TYPE FanMode : (Off, Idle, Full);
END_TYPE

TYPE S : STRUCT
    a : DINT;
END_STRUCT
END_TYPE

TYPE S2 : STRUCT
    m : FanMode;
END_STRUCT
END_TYPE

VAR_GLOBAL CONSTANT
    Idle : DINT := 300;
END_VAR

VAR_GLOBAL
    gs : S2 := (m := Idle);
END_VAR

FUNCTION defaultValue : DINT
VAR_INPUT
    d : S2 := (m := Idle);
END_VAR
    defaultValue := d.m;
END_FUNCTION

FUNCTION_BLOCK Holder
VAR
    s2 : S2 := (m := Idle);
    y : FanMode := Idle;
END_VAR
END_FUNCTION_BLOCK

PROGRAM Prg
VAR
    y : FanMode := Idle;
END_VAR
END_PROGRAM

CLASS Cls
VAR
    y : FanMode := Idle;
END_VAR
METHOD get : DINT
    get := y;
END_METHOD
END_CLASS

FUNCTION localInitialValue : DINT
VAR
    lm : FanMode;
    s : S := (a := Idle);
END_VAR
    // CHECK: local initial value 300
    printf('local initial value %d$N', s.a);
END_FUNCTION

FUNCTION qualifiedInitialValue : DINT
VAR
    lm : FanMode;
    x : DINT := FanMode.Idle;
END_VAR
    // CHECK: qualified initial value 1
    printf('qualified initial value %d$N', x);
END_FUNCTION

FUNCTION main : DINT
VAR
    h : Holder;
    c : Cls;
END_VAR
    localInitialValue();
    qualifiedInitialValue();
    // CHECK: initial values 300, 300, 300
    printf('initial values %d, %d, %d$N', gs.m, h.s2.m, defaultValue());
    // CHECK: enum initial values 1, 1, 1
    printf('enum initial values %d, %d, %d$N', h.y, Prg.y, c.get());
END_FUNCTION
