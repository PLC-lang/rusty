// RUN: %COMPILE %s && %RUN | %CHECK %s
// The element type of the argument and the element type of the parameter are declared in two
// places, so they have two names. The call is valid when both have the same representation.
TYPE Text : STRING[255]; END_TYPE

FUNCTION MyFunc : BOOL
    VAR_IN_OUT
        Elements : ARRAY[*] OF STRING[255];
    END_VAR

    Elements[LOWER_BOUND(Elements, 1)] := 'written by MyFunc';
    MyFunc := TRUE;
END_FUNCTION

FUNCTION wide : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF WSTRING[10];
    END_VAR

    values[UPPER_BOUND(values, 1)] := "wide";
END_FUNCTION

FUNCTION rows : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF ARRAY[0..1] OF DINT;
    END_VAR

    rows := values[UPPER_BOUND(values, 1)][1];
END_FUNCTION

FUNCTION targets : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF REF_TO DINT;
    END_VAR

    targets := values[LOWER_BOUND(values, 1)]^;
END_FUNCTION

FUNCTION limited : DINT
    VAR_IN_OUT
        values : ARRAY[*] OF DINT;
    END_VAR

    limited := values[LOWER_BOUND(values, 1)];
END_FUNCTION

FUNCTION main
    VAR
        Names : ARRAY[0..3] OF STRING[255];
        aliased : ARRAY[1..2] OF Text;
        wide_names : ARRAY[1..2] OF WSTRING[10];
        matrix : ARRAY[4..5] OF ARRAY[0..1] OF DINT := [[1, 2], [3, 4]];
        pointers : ARRAY[0..1] OF REF_TO DINT;
        ranged : ARRAY[0..1] OF DINT(0..10) := [7, 8];
        number : DINT := 42;
    END_VAR

    MyFunc(Names);
    MyFunc(aliased);
    printf('%s, %s$N', REF(Names[0]), REF(aliased[1]));
    // CHECK: written by MyFunc, written by MyFunc

    wide(wide_names);
    printf('%d$N', wide_names[2] = "wide");
    // CHECK: 1

    printf('%d$N', rows(matrix));
    // CHECK: 4

    pointers[0] := REF(number);
    printf('%d$N', targets(pointers));
    // CHECK: 42

    printf('%d$N', limited(ranged));
    // CHECK: 7
END_FUNCTION
