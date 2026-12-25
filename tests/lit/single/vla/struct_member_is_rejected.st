// RUN: rm -f %t.out
// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK %s
// RUN: test ! -e %t.out
// RUN: not %COMPILE --error-format clang %s 2>&1 | grep -c "error\[" | FileCheck-21 --check-prefix=COUNT %s

// COUNT: 4

// A struct has no caller that passes an array, so a Variable Length Array cannot be a member of
// a struct. This applies to a named struct, to a struct defined in a variable block, to a member
// with an initializer, and to a member that is declared through a named type.

TYPE AnyLength : ARRAY[*] OF DINT; END_TYPE

TYPE Named : STRUCT
    count : DINT;
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:5:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
    direct : ARRAY[*] OF DINT;
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:5:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
    initialized : ARRAY[*] OF DINT := [1, 2];
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:5:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
    through_type : AnyLength;
END_STRUCT END_TYPE

FUNCTION_BLOCK Holder
VAR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:21:{{.*}}error[E044]: Variable Length Arrays are not allowed to be defined as members of a struct
    inline : STRUCT values : ARRAY[*] OF DINT; END_STRUCT;
END_VAR
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    named : Named;
END_VAR
    named.direct[0] := 1;
    main := named.direct[0];
END_FUNCTION
