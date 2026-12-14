// RUN: %COMPILE %s && %RUN | %CHECK %s
// Tests that the elements of an array literal can be calls that the compiler rewrites:
// a function that returns a string, a generic function and a method of an interface.
FUNCTION label : STRING
VAR_INPUT
    number : DINT;
END_VAR
    IF number > 3 THEN
        label := 'high';
    ELSE
        label := 'low';
    END_IF
END_FUNCTION

INTERFACE Counter
METHOD count : DINT
END_METHOD
END_INTERFACE

FUNCTION_BLOCK Seven IMPLEMENTS Counter
METHOD count : DINT
    count := 7;
END_METHOD
END_FUNCTION_BLOCK

PROGRAM prog
VAR
    x : DINT := 5;
    labels : ARRAY[0..1] OF STRING := [label(x), 'lit'];
    limited : ARRAY[0..1] OF DINT := [MAX(x, 8), MIN(x, 2)];
END_VAR
END_PROGRAM

FUNCTION_BLOCK fb
VAR
    x : DINT := 1;
    labels : ARRAY[0..1] OF STRING := [label(x), label(x + 9)];
END_VAR
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    y : DINT := 9;
    local_labels : ARRAY[0..1] OF STRING := [label(y), label(0)];
    assigned : ARRAY[0..1] OF STRING;
    counts : ARRAY[0..1] OF DINT;
    instance : fb;
    seven : Seven;
    counter : Counter;
END_VAR
    printf('%s %s$N', REF(prog.labels[0]), REF(prog.labels[1]));  // CHECK: high lit
    printf('%d %d$N', prog.limited[0], prog.limited[1]);  // CHECK: 8 2
    printf('%s %s$N', REF(instance.labels[0]), REF(instance.labels[1]));  // CHECK: low high
    printf('%s %s$N', REF(local_labels[0]), REF(local_labels[1]));  // CHECK: high low

    // An assignment in a body
    assigned := [label(1), label(y)];
    printf('%s %s$N', REF(assigned[0]), REF(assigned[1]));  // CHECK: low high

    counter := seven;
    counts := [counter.count(), counter.count() + y];
    printf('%d %d$N', counts[0], counts[1]);  // CHECK: 7 16
    main := 0;
END_FUNCTION
