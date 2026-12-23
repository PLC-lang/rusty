// RUN: %COMPILE %s && %RUN | %CHECK %s

// A bare name passed to a parameter or assigned to a variable binds by the target's type. For an enum
// target it is the enum's member, also when a global variable or another enum's member has the same
// name. A variable of the POU, of its function block or of a base function block wins over the member.
// For a target of another type it is the variable in scope (a field of the function block, else the
// global variable), also when a local variable of the enum type makes the member visible.
TYPE FanMode : (Off, Idle, Full);
END_TYPE

TYPE PumpMode : (Stop, Run, Idle := 7);
END_TYPE

TYPE Valve : (Shut, Open, Stop := 9);
END_TYPE

VAR_GLOBAL
    Idle : DINT := 300;
    gm : FanMode;
END_VAR

FUNCTION setM : DINT
VAR_INPUT
    m : FanMode;
END_VAR
    setM := m;
END_FUNCTION

FUNCTION setD : DINT
VAR_INPUT
    d : DINT;
END_VAR
    setD := d;
END_FUNCTION

FUNCTION setP : DINT
VAR_INPUT
    p : PumpMode;
END_VAR
    setP := p;
END_FUNCTION

FUNCTION setV : DINT
VAR_INPUT
    v : Valve;
END_VAR
    setV := v;
END_FUNCTION

FUNCTION_BLOCK FB
VAR_INPUT
    m : FanMode;
END_VAR
END_FUNCTION_BLOCK

FUNCTION withoutFanModeVariable : DINT
VAR
    inst : FB;
END_VAR
    // CHECK: positional 1, named 1
    printf('positional %d, named %d$N', setM(Idle), setM(m := Idle));

    inst(Idle);
    // CHECK: fb positional 1
    printf('fb positional %d$N', inst.m);
    inst.m := Off;
    inst(m := Idle);
    // CHECK: fb named 1
    printf('fb named %d$N', inst.m);

    gm := Idle;
    // CHECK: global assignment 1
    printf('global assignment %d$N', gm);

    // CHECK: other enum 7, no global 9
    printf('other enum %d, no global %d$N', setP(Idle), setV(Stop));
END_FUNCTION

FUNCTION withFanModeVariable : DINT
VAR
    lm : FanMode;
END_VAR
    // CHECK: dint parameter 300
    printf('dint parameter %d$N', setD(Idle));

    lm := Idle;
    // CHECK: local assignment 1
    printf('local assignment %d$N', lm);
    IF lm = Idle THEN
        // CHECK: comparison binds to the member
        printf('comparison binds to the member$N');
    END_IF
END_FUNCTION

FUNCTION byReference : DINT
VAR_IN_OUT
    io : DINT;
END_VAR
VAR_OUTPUT
    o : DINT;
END_VAR
VAR
    lm : FanMode;
END_VAR
    io := Idle;
    o := Idle;
END_FUNCTION

FUNCTION localVariable : DINT
VAR
    Idle : DINT := 55;
END_VAR
    // CHECK: local variable 55
    printf('local variable %d$N', setM(Idle));
END_FUNCTION

FUNCTION_BLOCK Owner
VAR
    Idle : DINT := 42;
END_VAR
    METHOD fieldInMethod : DINT
    VAR
        lm : FanMode;
        d : DINT;
    END_VAR
        d := Idle;
        // CHECK: field in method 42, 42
        printf('field in method %d, %d$N', setD(Idle), d);
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK TypedField
VAR
    Idle : FanMode := Full;
END_VAR
    METHOD fieldOfTargetType : DINT
    VAR
        lp : PumpMode;
    END_VAR
        // CHECK: field of target type 2
        printf('field of target type %d$N', setM(Idle));
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    o : Owner;
    t : TypedField;
    io : DINT;
    out : DINT;
END_VAR
    withoutFanModeVariable();
    withFanModeVariable();
    localVariable();
    o.fieldInMethod();
    t.fieldOfTargetType();
    byReference(io, o => out);
    // CHECK: by reference 300, 300
    printf('by reference %d, %d$N', io, out);
END_FUNCTION
