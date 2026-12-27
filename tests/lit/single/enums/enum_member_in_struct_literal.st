// RUN: %COMPILE %s && %RUN | %CHECK %s

// A bare name in a structure literal keeps the default binding: the name before `:=` is a member of
// the structure, not a variable of the POU or a parameter of the called POU with the same name. This
// holds in a body and in an array literal.
TYPE FanMode : (Off, Idle, Full);
END_TYPE

TYPE S : STRUCT
    a : DINT;
END_STRUCT
END_TYPE

TYPE SE : STRUCT
    a : FanMode;
END_STRUCT
END_TYPE

TYPE SA : STRUCT
    arr : ARRAY[0..1] OF S;
END_STRUCT
END_TYPE

VAR_GLOBAL CONSTANT
    Idle : DINT := 300;
END_VAR

FUNCTION setM : DINT
VAR_INPUT
    m : FanMode;
END_VAR
    setM := m;
END_FUNCTION

FUNCTION takeS : DINT
VAR_INPUT
    a : FanMode;
    s : S;
END_VAR
    takeS := s.a;
END_FUNCTION

FUNCTION takeArr : DINT
VAR_INPUT
    a : FanMode;
    arr : ARRAY[0..1] OF S;
END_VAR
    takeArr := arr[1].a;
END_FUNCTION

FUNCTION takeEnumArr : DINT
VAR_INPUT
    a : DINT;
    arr : ARRAY[0..1] OF SE;
END_VAR
    takeEnumArr := arr[1].a;
END_FUNCTION

FUNCTION_BLOCK ArrTaker
VAR_INPUT
    arr : ARRAY[0..1] OF S;
END_VAR
END_FUNCTION_BLOCK

FUNCTION arrayOfLiterals : DINT
VAR
    lm : FanMode;
    inst : ArrTaker;
    o : SA;
END_VAR
    // CHECK: array argument 1
    printf('array argument %d$N', takeArr(a := Full, arr := [(a := Idle), (a := Idle)]));
    inst(arr := [(a := Idle), (a := Idle)]);
    // CHECK: array function block argument 1
    printf('array function block argument %d$N', inst.arr[1].a);
    o := (arr := [(a := Idle), (a := Idle)]);
    // CHECK: array in a literal 1
    printf('array in a literal %d$N', o.arr[1].a);
    // CHECK: positional enum array argument 1
    printf('positional enum array argument %d$N', takeEnumArr(5, [(a := Idle), (a := Idle)]));
END_FUNCTION

FUNCTION_BLOCK Taker
VAR_INPUT
    a : FanMode;
    s : S;
END_VAR
    METHOD takeS : DINT
    VAR_INPUT
        a : FanMode;
        s : S;
    END_VAR
        takeS := s.a;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION sameNamedLocal : DINT
VAR
    lm : FanMode;
    a : DINT;
    s : S;
END_VAR
    s := (a := Idle);
    // CHECK: same-named local 1
    printf('same-named local %d$N', s.a);
END_FUNCTION

FUNCTION main : DINT
VAR
    inst : Taker;
    s : S;
END_VAR
    arrayOfLiterals();
    sameNamedLocal();

    // CHECK: positional array argument 300
    printf('positional array argument %d$N', takeArr(Full, [(a := Idle), (a := Idle)]));
    // CHECK: function argument 300
    printf('function argument %d$N', takeS(a := Full, s := (a := Idle)));
    inst(a := Full, s := (a := Idle));
    // CHECK: function block argument 300
    printf('function block argument %d$N', inst.s.a);
    // CHECK: method argument 300
    printf('method argument %d$N', inst.takeS(a := Full, s := (a := Idle)));

    s := (a := setM(m := Idle));
    // CHECK: call in a literal 1
    printf('call in a literal %d$N', s.a);
END_FUNCTION
