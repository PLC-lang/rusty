// RUN: not %PLC --check --error-format clang %s 2>&1 | %CHECK %s
// A value selects one CASE branch only: a condition that shares a value with an earlier condition is an error.
FUNCTION main : DINT
    VAR
        x : DINT;
        small : USINT;
        duration : TIME;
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

    // Conditions are compared in the type of the selector: 256 is 0 in a USINT
    CASE small OF
    0:
        main := 1;
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E078]: Duplicate condition value: 0. Occurred more than once!
    256:
        main := 2;
    END_CASE

    CASE duration OF
    T#1s:
        main := 1;
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E078]: Duplicate condition value: 1000. Occurred more than once!
    T#1000ms:
        main := 2;
    END_CASE

    // A range whose start is greater than its end matches no value
    CASE x OF
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E080]: Case condition 9..1 matches no value, its start is greater than its end
    9..1:
        main := 1;
    // A multiplied statement is not a condition, its element is not repeated
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E079]: Invalid case condition!
    4294967295(1):
        main := 2;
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
