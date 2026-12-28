// RUN: %COMPILE %s && %RUN | %CHECK %s
// A type that is defined in the place where it is used gets a name of its own. This also applies
// to a type inside such a type, at any depth.
TYPE Outer : STRUCT
    inner : STRUCT
        values : ARRAY[0..1] OF DINT := [7, 8];
        deep : STRUCT
            name : STRING[20] := 'deep';
            kind : (low, mid := 4, high) := mid;
            input AT %IX1.2 : BOOL;
        END_STRUCT;
    END_STRUCT;
    direct : (off, on) := on;
END_STRUCT END_TYPE

FUNCTION_BLOCK Holder
    VAR_OUTPUT
        inline : STRUCT
            deep : STRUCT
                values : ARRAY[1..2] OF INT := [5, 6];
            END_STRUCT;
        END_STRUCT;
    END_VAR
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        outer : Outer;
        holder : Holder;
    END_VAR

    outer.inner.values[0] := outer.inner.values[0] + 1;
    printf('%d %d %s$N', outer.inner.values[0], outer.inner.values[1], REF(outer.inner.deep.name));
    // CHECK: 8 8 deep
    printf('%d %d %d$N', outer.inner.deep.kind, high, outer.direct);
    // CHECK: 4 5 1
    printf('%d %d$N', holder.inline.deep.values[1], holder.inline.deep.values[2]);
    // CHECK: 5 6

    outer.inner.deep.input := TRUE;
    printf('%d$N', outer.inner.deep.input);
    // CHECK: 1
END_FUNCTION
