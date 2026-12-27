// RUN: %COMPILE %s --check --error-format clang 2>&1 | %CHECK %s
// A call by a plain name resolves to the built-in function, not to the inherited method of that name.

FUNCTION_BLOCK Base
    METHOD add
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Base
    METHOD run
        // CHECK: {{.*}}warning[E167]: `add` is ambiguous. It is defined as `Base.add` and as the built-in function `ADD`. Use `THIS^.add` to call the member
        add(10, 20);
    END_METHOD
END_FUNCTION_BLOCK
