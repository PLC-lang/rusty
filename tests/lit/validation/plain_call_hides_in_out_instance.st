// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A call by a plain name resolves to the global function, not to the function block instance of
// that name that is passed by reference.

FUNCTION scale
END_FUNCTION

FUNCTION_BLOCK Scaler
END_FUNCTION_BLOCK

FUNCTION_BLOCK Machine
    VAR_IN_OUT
        scale: Scaler;
    END_VAR

    // CHECK: {{.*}}warning[E167]: `scale` is ambiguous. It is defined as `Machine.scale` and as the function `scale`. Use `THIS^.scale` to call the member
    scale();
END_FUNCTION_BLOCK
