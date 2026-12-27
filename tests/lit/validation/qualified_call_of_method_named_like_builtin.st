// RUN: %COMPILE %s && %RUN | %CHECK %s
// A qualified call of a method named like a built-in function is checked against the parameters of
// the method, not against the ones of the built-in function.

FUNCTION_BLOCK Counter
    METHOD add: DINT
        VAR_INPUT
            in: DINT;
        END_VAR

        add := in + 1;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main: DINT
    VAR
        counter: Counter;
    END_VAR

    printf('%d$N', counter.add(10)); // CHECK: 11
END_FUNCTION
