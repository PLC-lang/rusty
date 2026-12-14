// RUN: rm -f %t.out
// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK %s
// RUN: test ! -e %t.out

// A constructor cannot read the instance in an array literal. An array initializer of a program
// or function block variable that reads a variable of the same POU is rejected; constants are
// permitted.

TYPE Point : STRUCT
    x, y : DINT;
END_STRUCT END_TYPE

FUNCTION twice : DINT
VAR_INPUT
    value : DINT;
END_VAR
    twice := value * 2;
END_FUNCTION

FUNCTION_BLOCK Parent
VAR
    inherited : DINT := 3;
END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK Child EXTENDS Parent
VAR_INPUT
    input : DINT := 4;
END_VAR
VAR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:44:{{.*}}error[E033]: Unresolved constant `from_input` variable: `input` is no const reference
    from_input : ARRAY[0..1] OF DINT := [2(input)];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:46:{{.*}}error[E033]: Unresolved constant `from_parent` variable: `inherited` is no const reference
    from_parent : ARRAY[0..1] OF DINT := [1, inherited];
END_VAR
END_FUNCTION_BLOCK

PROGRAM prog
VAR
    count : DINT := 5;
    point : Point := (x := 1, y := 2);
    source : ARRAY[0..1] OF DINT := [8, 9];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:42:{{.*}}error[E033]: Unresolved constant `repeated` variable: `count` is no const reference
    repeated : ARRAY[0..1] OF DINT := [2(count)];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:38:{{.*}}error[E033]: Unresolved constant `listed` variable: `count` is no const reference
    listed : ARRAY[0..1] OF DINT := [count, 1];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:45:{{.*}}error[E033]: Unresolved constant `expression` variable: `count` is no const reference
    expression : ARRAY[0..1] OF DINT := [1, count + 1];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:46:{{.*}}error[E033]: Unresolved constant `argument` variable: `count` is no const reference
    argument : ARRAY[0..1] OF DINT := [twice(count), 1];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:52:{{.*}}error[E033]: Unresolved constant `address` variable: `count` is no const reference
    address : ARRAY[0..1] OF REF_TO DINT := [2(REF(count))];
    // CHECK-DAG: {{.*}}.st:[[@LINE+2]]:38:{{.*}}error[E033]: Unresolved constant `member` variable: `point` is no const reference
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:47:{{.*}}error[E033]: Unresolved constant `member` variable: `source` is no const reference
    member : ARRAY[0..1] OF DINT := [point.x, source[1]];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:56:{{.*}}error[E033]: Unresolved constant `in_struct` variable: `count` is no const reference
    in_struct : ARRAY[0..0] OF Point := [(x := 1, y := count)];
END_VAR
END_PROGRAM

FUNCTION main : DINT
    main := 0;
END_FUNCTION
