// RUN: rm -f %t.out
// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK %s
// RUN: test ! -e %t.out

// A direct access is no constant value when its base or its position is a variable, or when the
// position is outside of the base.

VAR_GLOBAL
    variable : DWORD := 16#DEADBEEF;
    position : DINT := 1;
END_VAR

VAR_GLOBAL CONSTANT
    dw : DWORD := 16#DEADBEEF;
    small : BYTE := 16#12;
    five : DINT := 5;
    negative : DINT := -1;

    // CHECK-DAG: {{.*}}error[E033]: Unresolved constant `variable_base` variable: `variable` is no const reference
    variable_base : WORD := variable.%W1;
    // CHECK-DAG: {{.*}}error[E033]: Unresolved constant `variable_position` variable: `position` is no const reference
    variable_position : WORD := dw.%Wposition;
    // CHECK-DAG: {{.*}}error[E033]: Unresolved constant `beyond_base` variable: Word-Wise access 5 must be in range 0..1
    beyond_base : WORD := dw.%Wfive;
    // CHECK-DAG: {{.*}}error[E033]: Unresolved constant `beyond_chained_base` variable: Byte-Wise access 2 must be in range 0..1
    beyond_chained_base : BYTE := dw.%W1.%B2;
    // CHECK-DAG: {{.*}}error[E033]: Unresolved constant `beyond_typed_literal` variable: Byte-Wise access 2 must be in range 0..1
    beyond_typed_literal : BYTE := WORD#16#FFFF.%B2;
    // CHECK-DAG: {{.*}}error[E033]: Unresolved constant `negative_position` variable: Word-Wise access -1 must be in range 0..1
    negative_position : WORD := dw.%Wnegative;
    // CHECK-DAG: {{.*}}error[E033]: Unresolved constant `base_too_small` variable: Byte-Wise access requires a Numerical type larger than 8 bits
    base_too_small : BYTE := small.%B0;
END_VAR

FUNCTION main : DINT
END_FUNCTION
