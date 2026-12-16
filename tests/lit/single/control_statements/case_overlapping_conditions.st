// RUN: not %PLC --check --error-format clang %s 2>&1 | %CHECK %s
// A value selects one CASE branch only: a condition that shares a value with an earlier condition is an error.
FUNCTION main : DINT
    VAR
        x : DINT;
    END_VAR

    CASE x OF
    1..9:
        main := 1;
    // CHECK: {{.*}}.st:[[@LINE+1]]:5:{{.*}}: error[E078]: Case condition 5 overlaps with case condition 1..9
    5:
        main := 2;
    END_CASE
END_FUNCTION
