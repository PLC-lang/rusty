// RUN: not %PLC --check --error-format clang %s 2>&1 | %CHECK %s
// A value selects one CASE branch only: a condition that shares a value with an earlier condition is an error.
FUNCTION main : DINT
    VAR
        x : DINT;
    END_VAR

    CASE x OF
    0:
        main := 1;
    1..9:
        main := 2;
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E078]: Case condition 5 overlaps with case condition 1..9
    5, 10, 20:
        main := 3;
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E078]: Case condition 8..12 overlaps with case condition 1..9
    8..12:
        main := 4;
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E078]: Duplicate condition value: 20. Occurred more than once!
    20:
        main := 5;
    ELSE
        main := 6;
    END_CASE

    // These are OK
    CASE x OF
    0:
        main := 1;
    1..4:
        main := 2;
    5, 10, 20:
        main := 3;
    6..9:
        main := 4;
    END_CASE
END_FUNCTION

// CHECK-NOT: E078
