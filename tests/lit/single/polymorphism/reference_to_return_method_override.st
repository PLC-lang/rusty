// RUN: %COMPILE %s && %RUN | %CHECK %s
// A method with a `REFERENCE TO` return type can be overridden and is dispatched to the override,
// also through SUPER^, THIS^ and over more than one level of inheritance
FUNCTION_BLOCK parent
    VAR
        parentValue : INT := 1;
    END_VAR

    METHOD get : REFERENCE TO INT
        get REF= parentValue;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK child EXTENDS parent
    VAR
        childValue : INT := 2;
    END_VAR

    METHOD get : REFERENCE TO INT
        get REF= childValue;
    END_METHOD

    METHOD getFromSuper : INT
        getFromSuper := SUPER^.get();
    END_METHOD

    METHOD getFromThis : INT
        getFromThis := THIS^.get();
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK grandchild EXTENDS child
    VAR
        grandchildValue : INT := 3;
    END_VAR

    METHOD get : REFERENCE TO INT
        get REF= grandchildValue;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        instanceParent : parent;
        instanceChild : child;
        instanceGrandchild : grandchild;
        pointerToParent : POINTER TO parent;
        referenceToParent : REFERENCE TO parent;
    END_VAR

    // CHECK: 1
    printf('%d$N', instanceParent.get());

    // CHECK: 2
    printf('%d$N', instanceChild.get());

    // CHECK: 1
    pointerToParent := ADR(instanceParent);
    printf('%d$N', pointerToParent^.get());

    // CHECK: 2
    pointerToParent := ADR(instanceChild);
    printf('%d$N', pointerToParent^.get());

    // CHECK: 3
    referenceToParent REF= instanceGrandchild;
    printf('%d$N', referenceToParent.get());

    // CHECK: 1
    printf('%d$N', instanceChild.getFromSuper());

    // CHECK: 3
    printf('%d$N', instanceGrandchild.getFromThis());
END_FUNCTION
