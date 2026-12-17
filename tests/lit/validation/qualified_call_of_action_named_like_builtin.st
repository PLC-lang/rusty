// RUN: %COMPILE %s && %RUN | %CHECK %s
// A qualified call of an action named like a built-in function is not checked against the
// parameters of the built-in function.

FUNCTION_BLOCK Counter
END_FUNCTION_BLOCK

ACTIONS Counter
    ACTION sub
        printf('action sub$N');
    END_ACTION
END_ACTIONS

FUNCTION main: DINT
    VAR
        counter: Counter;
    END_VAR

    counter.sub(); // CHECK: action sub
END_FUNCTION
