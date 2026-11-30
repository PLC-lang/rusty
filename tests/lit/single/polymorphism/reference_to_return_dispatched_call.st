// RUN: %COMPILE %s && %RUN | %CHECK %s
// A call through a pointer to a function block is dispatched through the vtable, which passes the
// instance as an explicit first argument. The result parameter of a `REFERENCE TO` return type must
// come after it, as in the signature of the method.
FUNCTION_BLOCK A
    VAR
        value : INT := 7;
    END_VAR

    METHOD get : REFERENCE TO INT
        get REF= value;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        instance : A;
        pointerToA : POINTER TO A;
        result : INT;
    END_VAR

    pointerToA := ADR(instance);

    // CHECK: 7
    result := pointerToA^.get();
    printf('%d$N', result);

    // CHECK: 8
    instance.value := 8;
    printf('%d$N', pointerToA^.get());
END_FUNCTION
