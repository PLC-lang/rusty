// RUN: %COMPILE %s && %RUN | %CHECK %s
// A positional call of a function block passes the inherited parameters first, in the order of
// their declaration, and binds each argument to the function block that declares the parameter.
// This also applies to the positional arguments of a call that names its other arguments.
FUNCTION_BLOCK Grand
    VAR_INPUT
        a : DINT;
    END_VAR
    VAR_IN_OUT
        value : DINT;
    END_VAR
    VAR_OUTPUT
        doubled : DINT;
    END_VAR

    value := value + a;
    doubled := value * 2;
END_FUNCTION_BLOCK

FUNCTION_BLOCK Parent EXTENDS Grand
    VAR_INPUT
        b : DINT;
    END_VAR
    VAR_IN_OUT
        other : DINT;
    END_VAR

    SUPER^(a := a, value := value);
    other := other + b;
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Parent
    VAR_INPUT
        c : DINT;
    END_VAR

    SUPER^(a := a, value := value, b := b, other := other);
    printf('a=%d b=%d c=%d$N', a, b, c);
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        child : Child;
        x : DINT := 10;
        y : DINT := 20;
        doubled : DINT;
    END_VAR

    child(1, x, doubled, 2, y, 3);
    // CHECK: a=1 b=2 c=3
    printf('x=%d y=%d doubled=%d$N', x, y, doubled);
    // CHECK: x=11 y=22 doubled=22

    child(a := 5, value := x, doubled => doubled, b := 6, other := y, c := 7);
    // CHECK: a=5 b=6 c=7
    printf('x=%d y=%d doubled=%d$N', x, y, doubled);
    // CHECK: x=16 y=28 doubled=32

    child(4, x, doubled => doubled, b := 2, other := y, c := 9);
    // CHECK: a=4 b=2 c=9
    printf('x=%d y=%d doubled=%d$N', x, y, doubled);
    // CHECK: x=20 y=30 doubled=40
END_FUNCTION
