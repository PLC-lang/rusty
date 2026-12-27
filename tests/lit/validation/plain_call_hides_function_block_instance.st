// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A call by a plain name resolves to the global function, not to the function block instance of
// that name. A variable of a function has no qualified name, so the message gives no other spelling.

FUNCTION scale
END_FUNCTION

FUNCTION_BLOCK Scaler
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        scale: Scaler;
    END_VAR

    // CHECK: {{.*}}warning[E167]: `scale` is ambiguous. It is defined as `main.scale` and as the function `scale`
    scale();
END_FUNCTION
