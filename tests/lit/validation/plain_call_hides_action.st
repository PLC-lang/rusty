// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A call by a plain name resolves to the global function, not to the action of that name.

FUNCTION reset
END_FUNCTION

FUNCTION_BLOCK Counter
    // CHECK: {{.*}}warning[E167]: `reset` is ambiguous. It is defined as `Counter.reset` and as the function `reset`. Use `THIS^.reset` to call the member
    reset();
END_FUNCTION_BLOCK

ACTIONS Counter
    ACTION reset
    END_ACTION
END_ACTIONS
