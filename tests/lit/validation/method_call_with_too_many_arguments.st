// RUN: not %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A method call with more arguments than the method has parameters is rejected.

FUNCTION_BLOCK Counter
    METHOD take
        VAR_INPUT
            a, b: DINT;
        END_VAR
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        counter: Counter;
    END_VAR

    // CHECK: {{.*}}error[E032]: this POU takes 2 arguments but 3 arguments were supplied
    counter.take(1, 2, 3);
END_FUNCTION
