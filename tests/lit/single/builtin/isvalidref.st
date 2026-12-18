// RUN: %COMPILE %s && %RUN | %CHECK %s
// __ISVALIDREF is TRUE if a REFERENCE TO variable is bound to a target
FUNCTION_BLOCK Curve
    VAR_INPUT
        factor : INT;
    END_VAR

    METHOD calc : INT
        calc := factor * 2;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK Base
    VAR
        curve : REFERENCE TO Curve;
    END_VAR
END_FUNCTION_BLOCK

FUNCTION_BLOCK Controller EXTENDS Base
    VAR_OUTPUT
        result : INT;
    END_VAR

    // Typical use: guard the access to an inherited reference that may not be bound
    IF __ISVALIDREF(curve) AND_THEN curve.calc() > 0 THEN
        result := curve.calc();
    ELSE
        result := -1;
    END_IF
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        target : INT := 5;
        r : REFERENCE TO INT;
        c : Curve := (factor := 21);
        controller : Controller;
    END_VAR

    // CHECK: unbound: 0
    printf('unbound: %d$N', __ISVALIDREF(r));

    // CHECK: bound: 1 1
    r REF= target;
    printf('bound: %d %d$N', __ISVALIDREF(r), __isvalidref(IN := r));

    // CHECK: unbound again: 0
    r REF= 0;
    printf('unbound again: %d$N', __ISVALIDREF(r));

    // CHECK: controller without curve: -1
    controller();
    printf('controller without curve: %d$N', controller.result);

    // CHECK: controller with curve: 42
    controller.curve REF= c;
    controller();
    printf('controller with curve: %d$N', controller.result);
END_FUNCTION
