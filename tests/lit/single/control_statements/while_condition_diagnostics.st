// RUN: not %PLC --check --error-format clang %s 2>&1 | %CHECK %s
// The bare compiler runs without the lit error config, which ignores warning E096.
// A WHILE condition is validated as written, not as the negated guard that the loop desugarer generates.
FUNCTION main : DINT
    VAR
        x : BOOL;
        y : DINT;
        z : STRING;
        n : DINT;
    END_VAR

    // An integer condition is a warning, any other type that is not a BOOL an error
    // CHECK: {{.*}}.st:[[@LINE+1]]:11:{{.*}}: warning[E096]: Expected a boolean, got `DINT`, consider adding an `=` or `<>` operator for better clarity
    WHILE y DO END_WHILE
    // CHECK: {{.*}}.st:[[@LINE+1]]:11:{{.*}}: error[E094]: Expected a boolean, got `STRING`
    WHILE z DO END_WHILE

    // These are OK
    WHILE 0 DO END_WHILE
    WHILE 1 DO n := n + 1; EXIT; END_WHILE
    WHILE x DO END_WHILE
    WHILE (0 < 1) DO EXIT; END_WHILE
    WHILE (y < 0) DO END_WHILE
    WHILE ((1 = 2) = 3) DO END_WHILE
END_FUNCTION

// CHECK-NOT: E151
// CHECK-NOT: warning
