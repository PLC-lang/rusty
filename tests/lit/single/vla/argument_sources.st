// RUN: %COMPILE %s && %RUN | %CHECK %s
// The argument for a variable length array parameter can be any array, not only a variable of the
// caller: a parameter that the caller got by reference, a member of a struct, the target of a
// pointer or a reference, and an element of an array of arrays.
TYPE Holder : STRUCT
    values : ARRAY[10..12] OF DINT := [1, 2, 3];
END_STRUCT END_TYPE

FUNCTION show
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
    VAR
        i, total : DINT;
    END_VAR

    FOR i := LOWER_BOUND(values, 1) TO UPPER_BOUND(values, 1) DO
        total := total + values[i];
    END_FOR
    printf('%d..%d %d$N', LOWER_BOUND(values, 1), UPPER_BOUND(values, 1), total);
    values[UPPER_BOUND(values, 1)] := 0;
END_FUNCTION

FUNCTION forward
    VAR_IN_OUT
        in_out : ARRAY[5..6] OF DINT;
    END_VAR
    VAR_INPUT {ref}
        by_ref : ARRAY[1..2] OF DINT;
    END_VAR
    VAR_INPUT
        by_value : ARRAY[7..9] OF DINT;
    END_VAR

    show(in_out);
    show(by_ref);
    show(by_value);
END_FUNCTION

FUNCTION main
    VAR
        pair : ARRAY[5..6] OF DINT := [10, 20];
        couple : ARRAY[1..2] OF DINT := [4, 5];
        triple : ARRAY[7..9] OF DINT := [1, 1, 1];
        holder : Holder;
        by_pointer : REF_TO ARRAY[5..6] OF DINT;
        by_reference : REFERENCE TO ARRAY[1..2] OF DINT;
        rows : ARRAY[0..1] OF ARRAY[3..4] OF DINT := [[6, 7], [8, 9]];
    END_VAR

    forward(pair, couple, triple);
    // CHECK: 5..6 30
    // CHECK: 1..2 9
    // CHECK: 7..9 3
    printf('%d %d %d$N', pair[6], couple[2], triple[9]);
    // CHECK: 0 0 1

    show(holder.values);
    // CHECK: 10..12 6
    printf('%d$N', holder.values[12]);
    // CHECK: 0

    by_pointer := REF(pair);
    show(by_pointer^);
    // CHECK: 5..6 10

    by_reference REF= couple;
    show(by_reference);
    // CHECK: 1..2 4

    show(rows[1]);
    // CHECK: 3..4 17
    printf('%d %d$N', rows[0][4], rows[1][4]);
    // CHECK: 7 0
END_FUNCTION
