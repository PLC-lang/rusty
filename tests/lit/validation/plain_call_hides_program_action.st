// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// In a program the action is called with the name of the program in front of it.

FUNCTION reset
END_FUNCTION

PROGRAM Counter
    // CHECK: {{.*}}warning[E167]: `reset` is ambiguous. It is defined as `Counter.reset` and as the function `reset`. Use `Counter.reset` to call the member
    reset();
END_PROGRAM

ACTIONS Counter
    ACTION reset
    END_ACTION
END_ACTIONS
