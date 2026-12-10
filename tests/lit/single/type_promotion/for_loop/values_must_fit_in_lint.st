// RUN: not %COMPILE --error-format clang %s 2>&1 | %CHECK %s
// The counter, start, end and step of a FOR loop must be integers that fit in a LINT.
INTERFACE itf
    PROPERTY_GET limit : REAL
    END_PROPERTY
END_INTERFACE

FUNCTION_BLOCK fb IMPLEMENTS itf
VAR
    real_value : REAL;
END_VAR
    PROPERTY_GET r : REAL
        r := real_value;
    END_PROPERTY
    PROPERTY_SET r : REAL
        real_value := r;
    END_PROPERTY

    PROPERTY_GET limit : REAL
        limit := 3.0;
    END_PROPERTY

    METHOD inside
        // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:13:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `REAL`
        FOR r := 0 TO 10 DO END_FOR
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK parent
VAR
    big : ULINT;
END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK child EXTENDS parent
    METHOD run
        // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:13:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `ULINT`
        FOR SUPER^.big := 0 TO 3 DO END_FOR
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK FbA
    METHOD md : DINT
        md := 3;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION foo : DINT
    foo := 5;
END_FUNCTION

FUNCTION main : DINT
    VAR
        ul : ULINT;
        r : REAL;
        t : TIME;
        b : BOOL;
        i : DINT;
        lw : LWORD;
        end_ul : ULINT;
        f : fb;
        i_ref : itf;
        a : FbA;
        fp : __FPOINTER FbA.md := ADR(a.md);
        str : STRING;
        x_bool : BOOL;
        y : DINT;
        xr : REAL;
        yr : REAL;
    END_VAR

    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:9:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `ULINT`
    FOR ul := 0 TO 10 DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:9:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `REAL`
    FOR r := 0 TO 10 DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:9:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `TIME`
    FOR t := 0 TO 10 DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:9:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `BOOL`
    FOR b := 0 TO 1 DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:19:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `ULINT`
    FOR i := 0 TO end_ul DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:25:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `LWORD`
    FOR i := 0 TO 10 BY lw DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:25:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `TIME`
    FOR i := 0 TO 10 BY t DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:9:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `REAL`
    FOR f.r := 0 TO 10 DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:19:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `REAL`
    FOR i := 0 TO i_ref.limit DO END_FOR
    // A method pointer and a function name without a call are not the value they return
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:25:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `{{.+}}`
    FOR i := 0 TO 10 BY fp DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:19:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `{{.+}}`
    FOR i := 0 TO foo DO END_FOR

    // A STRING counter is also not assignable from the start value
    // CHECK-DAG: {{.*}}.st:[[@LINE+3]]:9:{{.*}}: error[E037]: Invalid assignment: cannot assign 'DINT' to 'STRING'
    // CHECK-DAG: {{.*}}.st:[[@LINE+2]]:9:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `STRING`
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:26:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `BOOL`
    FOR str := 100000 TO x_bool BY y DO END_FOR
    // CHECK-DAG: {{.*}}.st:[[@LINE+6]]:9:{{.*}}: error[E037]: Invalid assignment: cannot assign 'REAL' to 'STRING'
    // CHECK-DAG: {{.*}}.st:[[@LINE+5]]:9:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `STRING`
    // CHECK-DAG: {{.*}}.st:[[@LINE+4]]:16:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `REAL`
    // CHECK-DAG: {{.*}}.st:[[@LINE+3]]:24:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `REAL`
    // CHECK-DAG: {{.*}}.st:[[@LINE+2]]:30:{{.*}}: error[E094]: Expected an integer value that fits in a LINT, got `REAL`
    // CHECK-DAG: {{.*}}.st:[[@LINE+1]]:9:{{.*}}: warning[E162]: Implicit conversion from 'LINT' to 'LREAL' may lose precision.
    FOR str := 10.0 TO xr BY yr DO END_FOR
END_FUNCTION
