// RUN: %COMPILE %s && %RUN | %CHECK %s
// A `PROPERTY_GET ... : REFERENCE TO` can be overridden in a derived function block and implemented
// from an interface
TYPE Pair :
    STRUCT
        a : INT;
        b : INT;
    END_STRUCT
END_TYPE

INTERFACE IPair
    PROPERTY_GET p : REFERENCE TO Pair
    END_PROPERTY
END_INTERFACE

FUNCTION_BLOCK parent IMPLEMENTS IPair
    VAR
        _p_parent : Pair;
    END_VAR

    PROPERTY_GET p : REFERENCE TO Pair
        p REF= _p_parent;
    END_PROPERTY
END_FUNCTION_BLOCK

FUNCTION_BLOCK child EXTENDS parent
    VAR
        _p_child : Pair;
    END_VAR

    PROPERTY_GET p : REFERENCE TO Pair
        p REF= _p_child;
    END_PROPERTY
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        instanceParent : parent;
        instanceChild : child;
        pointerToParent : POINTER TO parent;
        pair : IPair;
    END_VAR

    instanceParent._p_parent.a := 1;
    instanceChild._p_parent.a := 2;
    instanceChild._p_child.a := 3;

    // CHECK: 3
    printf('%d$N', instanceChild.p.a);

    // CHECK: 3
    pointerToParent := ADR(instanceChild);
    printf('%d$N', pointerToParent^.p.a);

    // CHECK: 1
    pair := instanceParent;
    printf('%d$N', pair.p.a);

    // CHECK: 3
    pair := instanceChild;
    printf('%d$N', pair.p.a);
END_FUNCTION
