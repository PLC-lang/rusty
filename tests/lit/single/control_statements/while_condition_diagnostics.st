// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK %s
// A WHILE condition is validated as written, not as the negated guard that the loop desugarer generates.
FUNCTION main : DINT
    VAR
        z : STRING;
        n : DINT;
    END_VAR

    // CHECK: {{.*}}.st:[[@LINE+1]]:11:{{.*}}: error[E094]: Expected a boolean, got `STRING`
    WHILE z DO END_WHILE
    WHILE 0 DO END_WHILE
    WHILE 1 DO n := n + 1; EXIT; END_WHILE
END_FUNCTION

// CHECK-NOT: E151
// CHECK-NOT: warning
