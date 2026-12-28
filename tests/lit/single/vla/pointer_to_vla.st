// RUN: %COMPILE %s && %RUN | %CHECK %s
// A pointer to a variable length array points to the struct that describes the array. The
// dereferenced pointer gives the bounds and the elements, and it can be passed on.
TYPE Holder : STRUCT
    target : POINTER TO ARRAY[*] OF DINT;
END_STRUCT END_TYPE

FUNCTION sum : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR
    VAR
        i : DINT;
    END_VAR

    FOR i := LOWER_BOUND(values, 1) TO UPPER_BOUND(values, 1) DO
        sum := sum + values[i];
    END_FOR
END_FUNCTION

FUNCTION through_pointer : DINT
    VAR_INPUT
        target : POINTER TO ARRAY[*] OF DINT;
    END_VAR

    target^[UPPER_BOUND(target^, 1)] := 40;
    through_pointer := target^[LOWER_BOUND(target^, 1)] + sum(target^);
END_FUNCTION

FUNCTION use
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
        grid : ARRAY[*, *] OF INT;
    END_VAR
    VAR
        to_values : POINTER TO ARRAY[*] OF DINT;
        to_grid : POINTER TO ARRAY[*, *] OF INT;
        holder : Holder;
    END_VAR

    to_values := ADR(values);
    to_grid := ADR(grid);
    holder.target := ADR(values);

    printf('%d %d %d$N', to_values^[2], holder.target^[3], to_grid^[1, 2]);
    // CHECK: 4 5 4
    printf('%d..%d$N', LOWER_BOUND(to_values^, 1), UPPER_BOUND(holder.target^, 1));
    // CHECK: 2..4

    to_values^[2] := 20;
    printf('%d$N', through_pointer(to_values));
    // CHECK: 85
END_FUNCTION

FUNCTION main
    VAR
        triple : ARRAY[2..4] OF DINT := [4, 5, 6];
        table : ARRAY[0..1, 1..2] OF INT := [1, 2, 3, 4];
    END_VAR

    use(triple, table);
    printf('%d %d %d$N', triple[2], triple[3], triple[4]);
    // CHECK: 20 5 40
END_FUNCTION
