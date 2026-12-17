// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A call by a plain name resolves to the global program, not to the method of that name.

PROGRAM step
END_PROGRAM

FUNCTION_BLOCK Sequence
    METHOD step
    END_METHOD

    METHOD run
        // CHECK: {{.*}}warning[E167]: `step` is ambiguous. It is defined as `Sequence.step` and as the program `step`. Use `THIS^.step` to call the member
        step();
    END_METHOD
END_FUNCTION_BLOCK
