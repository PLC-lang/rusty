// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A temporary variable is not a field of its function block, so the message gives no other spelling.

FUNCTION scale
END_FUNCTION

FUNCTION_BLOCK Scaler
END_FUNCTION_BLOCK

FUNCTION_BLOCK Machine
    VAR_TEMP
        scale: Scaler;
    END_VAR

    // CHECK: {{.*}}warning[E167]: `scale` is ambiguous. It is defined as `Machine.scale` and as the function `scale`
    scale();
END_FUNCTION_BLOCK
