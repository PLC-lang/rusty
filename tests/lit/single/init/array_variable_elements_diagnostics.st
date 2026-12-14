// RUN: not %PLC --check --error-format clang %s 2>&1 | %CHECK %s
// An array initializer with variable elements is assigned in a constructor. Its element count,
// its element types and the names in it are validated like those of a constant initializer.
VAR_GLOBAL
    g : DINT := 4;
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:40:{{.*}}: error[E043]: Too many initial values for array `garr_many`. Expected 2, found 40.
    garr_many : ARRAY[0..1] OF DINT := [40(g)];
END_VAR

PROGRAM prog
VAR
    x : DINT := 5;
    s : STRING := 'abc';
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:40:{{.*}}: error[E043]: Too many initial values for array `list_many`. Expected 2, found 3.
    list_many : ARRAY[0..1] OF DINT := [x, x, x];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:44:{{.*}}: error[E043]: Too many initial values for array `repeated_many`. Expected 2, found 4.
    repeated_many : ARRAY[0..1] OF DINT := [4(x)];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:47:{{.*}}: error[E043]: Too many initial values for array `refs_many`. Expected 2, found 3.
    refs_many : ARRAY[0..1] OF REF_TO DINT := [3(REF(x))];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:39:{{.*}}: warning[E127]: Fewer initial values for array `list_few` than expected. Expected 4, found 2.
    list_few : ARRAY[0..3] OF DINT := [x, 2];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:39:{{.*}}: error[E037]: Invalid assignment: cannot assign 'STRING' to 'DINT'
    text : ARRAY[0..1] OF DINT := [x, s];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:47:{{.*}}: error[E037]: Invalid assignment: cannot assign 'STRING' to 'DINT'
    repeated_text : ARRAY[0..2] OF DINT := [3(s)];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:47:{{.*}}: error[E037]: Invalid assignment: cannot assign 'STRING' to 'DINT'
    looped_text : ARRAY[1..40] OF DINT := [40(s)];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:55:{{.*}}: error[E043]: Too many initial values for array `row_many`. Expected 2, found 3.
    row_many : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[x, 1, 2], [2, x]];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:54:{{.*}}: warning[E127]: Fewer initial values for array `row_few` than expected. Expected 3, found 2.
    row_few : ARRAY[0..1] OF ARRAY[0..2] OF DINT := [[x, 1], [2, x, 3]];
END_VAR
END_PROGRAM

FUNCTION_BLOCK fb
VAR_IN_OUT
    in_out : DINT;
END_VAR
VAR_TEMP
    temporary : DINT;
END_VAR
VAR
    x : DINT := 5;
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:40:{{.*}}: error[E043]: Too many initial values for array `list_many`. Expected 2, found 3.
    list_many : ARRAY[0..1] OF DINT := [x, x, x + 1];
    // A constructor has no access to a variable that is not stored in the instance
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:46:{{.*}}: error[E048]: Could not resolve reference to in_out
    from_in_out : ARRAY[0..1] OF DINT := [x, in_out];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:44:{{.*}}: error[E048]: Could not resolve reference to temporary
    from_temp : ARRAY[0..1] OF DINT := [x, temporary];
END_VAR
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    x : DINT := 5;
    s : STRING := 'abc';
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:41:{{.*}}: error[E043]: Too many initial values for array `local_many`. Expected 2, found 3.
    local_many : ARRAY[0..1] OF DINT := [x, x, x];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:45:{{.*}}: error[E037]: Invalid assignment: cannot assign 'STRING' to 'DINT'
    local_text : ARRAY[0..1] OF DINT := [x, s];
    assigned : ARRAY[0..1] OF DINT;
END_VAR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:17:{{.*}}: error[E043]: Too many initial values for array `assigned`. Expected 2, found 3.
    assigned := [x, x, x];
END_FUNCTION
