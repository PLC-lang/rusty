// RUN: %COMPILE %s && %RUN | %CHECK %s

// A call through an interface, a reference, THIS^ or to a method of the same function block passes
// the instance first. A bare name among positional and named arguments binds by the type of its own
// parameter, not by the type of the parameter before it.
TYPE FanMode : (Off, Idle, Full);
END_TYPE

VAR_GLOBAL
    Idle : DINT := 300;
END_VAR

INTERFACE IFan
    METHOD inOut : DINT
    VAR_IN_OUT
        b : DINT;
    END_VAR
    VAR_INPUT
        a : FanMode;
        c : DINT;
    END_VAR
    END_METHOD

    METHOD dintFirst : DINT
    VAR_INPUT
        a : DINT;
        b : FanMode;
        c : DINT;
    END_VAR
    END_METHOD
END_INTERFACE

FUNCTION_BLOCK Fan IMPLEMENTS IFan
    METHOD inOut : DINT
    VAR_IN_OUT
        b : DINT;
    END_VAR
    VAR_INPUT
        a : FanMode;
        c : DINT;
    END_VAR
        b := b + 1;
        inOut := a * 100000 + b * 10 + c;
    END_METHOD

    METHOD dintFirst : DINT
    VAR_INPUT
        a : DINT;
        b : FanMode;
        c : DINT;
    END_VAR
        dintFirst := a * 1000 + b * 10 + c;
    END_METHOD

    METHOD callSelf : DINT
        // CHECK: this in-out 3015, global 301
        printf('this in-out %d, global %d$N', THIS^.inOut(Idle, Off, c := 5), Idle);
        Idle := 300;
        // CHECK: same block in-out 3015, global 301
        printf('same block in-out %d, global %d$N', inOut(Idle, Off, c := 5), Idle);
        Idle := 300;
        // CHECK: this dint first 300015
        printf('this dint first %d$N', THIS^.dintFirst(Idle, Idle, c := 5));
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    inst : Fan;
    itf : IFan;
    ref : REF_TO Fan;
END_VAR
    inst.callSelf();
    Idle := 300;
    itf := inst;
    ref := REF(inst);

    // CHECK: interface in-out 3015, global 301
    printf('interface in-out %d, global %d$N', itf.inOut(Idle, Off, c := 5), Idle);
    Idle := 300;
    // CHECK: reference in-out 3015, global 301
    printf('reference in-out %d, global %d$N', ref^.inOut(Idle, Off, c := 5), Idle);
    Idle := 300;
    // CHECK: interface dint first 300015
    printf('interface dint first %d$N', itf.dintFirst(Idle, Idle, c := 5));
END_FUNCTION
