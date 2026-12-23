// RUN: %COMPILE %s && %RUN | %CHECK %s

// Every argument of a generic function, also of a built-in one, keeps the default binding of a bare
// name: with a variable of an enum type in the POU, the member of that enum. The binding does not change when the call is
// replaced with the function for the concrete type.
TYPE FanMode : (Off, Idle, Full);
END_TYPE

VAR_GLOBAL
    Idle : DINT := 300;
END_VAR

FUNCTION main : DINT
VAR
    lm : FanMode;
END_VAR
    // CHECK: positional 1, named 1, mixed 1
    printf('positional %d, named %d, mixed %d$N', LIMIT(0, Idle, 1000), LIMIT(MIN := 0, IN := Idle, MAX := 1000), LIMIT(0, MAX := 1000, IN := Idle));
    // CHECK: variadic 1
    printf('variadic %d$N', MAX(0, Idle));
    // CHECK: builtin 20, 2
    printf('builtin %d, %d$N', MUX(K := Idle, 10, 20, 30), SHL(IN := 1, N := Idle));
END_FUNCTION
