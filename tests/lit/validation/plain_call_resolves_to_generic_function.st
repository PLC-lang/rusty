// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A call by a plain name resolves to the generic library function, not to the method of that name.

FUNCTION_BLOCK TextBuffer
    METHOD len
    END_METHOD

    METHOD run
        // CHECK: {{.*}}warning[E167]: `len` is ambiguous. It is defined as `TextBuffer.len` and as the function `LEN`. Use `THIS^.len` to call the member
        len('abc');
    END_METHOD
END_FUNCTION_BLOCK
