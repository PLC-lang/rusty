// RUN: not %PLC --check --error-format clang %s 2>&1 | %CHECK %s
// The initial value of a function's local is assigned in its body, so the bare name binds by the type of
// the variable, and the checks see that binding: here `Idle` is the global 2, which is no BOOL value, and
// `Running` is a global that is no constant, which an initial value cannot read.
TYPE Mode : (Off, Idle, Running);
END_TYPE

VAR_GLOBAL CONSTANT
    Idle : DINT := 2;
END_VAR

VAR_GLOBAL
    Running : DINT := 5;
END_VAR

FUNCTION main : DINT
VAR
    m : Mode;
    // CHECK: {{.*}}.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}: error[E037]: Invalid assignment: cannot assign the value 2 to 'BOOL'
    b : BOOL := Idle;
END_VAR
END_FUNCTION

FUNCTION mutable : DINT
VAR
    m : Mode;
    // CHECK: {{.*}}.st:[[@LINE+1]]:{{[0-9]+}}:{{.*}}: error[E033]: Unresolved constant `x` variable: `Running` is no const reference
    x : DINT := Running;
END_VAR
END_FUNCTION
