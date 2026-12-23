// RUN: %COMPILE %s && %RUN | %CHECK %s

// A bare name in a structure literal of an initial or default value keeps the default binding. The
// initial value of a function's local is split into assignments to its members, which bind by the
// member's type, like an assignment in the body.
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
END_VAR
END_FUNCTION_BLOCK

FUNCTION localInitialValue : DINT
VAR
    lm : FanMode;
    s : S := (a := Idle);
END_VAR
    // CHECK: local initial value 300
    printf('local initial value %d$N', s.a);
END_FUNCTION

FUNCTION main : DINT
VAR
    h : Holder;
END_VAR
    localInitialValue();
    // CHECK: initial values 300, 300, 300
    printf('initial values %d, %d, %d$N', gs.m, h.s2.m, defaultValue());
END_FUNCTION
