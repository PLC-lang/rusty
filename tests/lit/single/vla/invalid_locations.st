// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK %s
// RUN: not %COMPILE --error-format clang %s 2>&1 | grep -c "error\[" | FileCheck-21 --check-prefix=COUNT %s

// COUNT: 7

// A Variable Length Array borrows the array of a caller. A return value and an element of an
// array have no caller that passes an array.

TYPE AnyLength : ARRAY[*] OF DINT; END_TYPE

// CHECK-DAG: {{.*}}.st:[[@LINE+1]]:20:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as a return type
FUNCTION returns : ARRAY[*] OF DINT
END_FUNCTION

// CHECK-DAG: {{.*}}.st:[[@LINE+1]]:26:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as a return type
FUNCTION returns_named : AnyLength
END_FUNCTION

// CHECK-DAG: {{.*}}.st:[[@LINE+1]]:40:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as a return type
{external} FUNCTION returns_external : ARRAY[*] OF DINT
END_FUNCTION

INTERFACE Returning
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:22:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as a return type
    METHOD returns : ARRAY[*] OF DINT
    END_METHOD
END_INTERFACE

FUNCTION_BLOCK Block
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:22:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as a return type
    METHOD returns : ARRAY[*] OF DINT
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION elements : DINT
    VAR_IN_OUT
        // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:17:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as elements of an array
        fixed : ARRAY[0..1] OF ARRAY[*] OF DINT;
        // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:20:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as elements of an array
        variable : ARRAY[*] OF AnyLength;
    END_VAR
END_FUNCTION

FUNCTION main : DINT
END_FUNCTION
