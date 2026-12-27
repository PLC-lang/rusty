// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A call by a plain name resolves to the global function, not to the instance of that name whose
// type is an alias of a function block.

FUNCTION scale
END_FUNCTION

FUNCTION_BLOCK Scaler
END_FUNCTION_BLOCK

TYPE ScalerAlias: Scaler; END_TYPE

FUNCTION main
    VAR
        scale: ScalerAlias;
    END_VAR

    // CHECK: {{.*}}warning[E167]: `scale` is ambiguous. It is defined as `main.scale` and as the function `scale`
    scale();
END_FUNCTION
