// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK %s
// RUN: not %COMPILE --error-format clang %s 2>&1 | grep -c "error\[" | FileCheck-21 --check-prefix=COUNT %s

// COUNT: 5

// The callee accesses the elements of the argument with the element type of its parameter, so
// both element types must have the same representation and the same number of dimensions.

FUNCTION texts : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF STRING[255];
    END_VAR
END_FUNCTION

FUNCTION numbers : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
END_FUNCTION

FUNCTION forward : DINT
    VAR_IN_OUT
        ints : ARRAY[*] OF INT;
        grid : ARRAY[*, *] OF DINT;
    END_VAR

    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:13:{{.*}}error[E037]: Invalid assignment: cannot assign 'ARRAY[*] OF INT' to 'ARRAY[*] OF DINT'
    numbers(ints);
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:13:{{.*}}error[E037]: Invalid assignment: cannot assign 'ARRAY[*, *] OF DINT' to 'ARRAY[*] OF DINT'
    numbers(grid);
END_FUNCTION

TYPE Color : (red, green); END_TYPE

FUNCTION main : DINT
    VAR
        short : ARRAY[0..1] OF STRING[10];
        wide : ARRAY[0..1] OF WSTRING[255];
        colors : ARRAY[0..1] OF Color;
    END_VAR

    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:11:{{.*}}error[E037]: Invalid assignment: cannot assign 'ARRAY[0..1] OF STRING[10]' to 'ARRAY[*] OF STRING[255]'
    texts(short);
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:11:{{.*}}error[E037]: Invalid assignment: cannot assign 'ARRAY[0..1] OF WSTRING[255]' to 'ARRAY[*] OF STRING[255]'
    texts(wide);
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:13:{{.*}}error[E037]: Invalid assignment: cannot assign 'ARRAY[0..1] OF Color' to 'ARRAY[*] OF DINT'
    numbers(colors);
END_FUNCTION
