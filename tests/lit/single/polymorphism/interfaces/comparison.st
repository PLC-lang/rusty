// RUN: %COMPILE %s && %RUN | %CHECK %s
// Scenario: `=` and `<>` between two interfaces of the same type are TRUE if both refer to the same
// instance. The interface table does not matter: an upcast and both paths of a diamond to the same
// parent interface compare equal. An instance and an instance it contains are different.

INTERFACE IA
    METHOD getId : DINT
    END_METHOD
END_INTERFACE

INTERFACE IB EXTENDS IA
    METHOD getB : DINT
    END_METHOD
END_INTERFACE

INTERFACE ID EXTENDS IA
    METHOD getD : DINT
    END_METHOD
END_INTERFACE

FUNCTION_BLOCK FbX IMPLEMENTS IB
    VAR_INPUT
        id : DINT;
    END_VAR

    METHOD getId : DINT
        getId := id;
    END_METHOD

    METHOD getB : DINT
        getB := id + 1000;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK FbY IMPLEMENTS IA
    METHOD getId : DINT
        getId := 3;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK FbZ IMPLEMENTS IB, ID
    METHOD getId : DINT
        getId := 6;
    END_METHOD

    METHOD getB : DINT
        getB := 1006;
    END_METHOD

    METHOD getD : DINT
        getD := 3006;
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION_BLOCK FbOuter IMPLEMENTS IA
    VAR_INPUT
        inner : FbX;
    END_VAR

    METHOD getId : DINT
        getId := 4;
    END_METHOD

    METHOD self : IA
        self := THIS^;
    END_METHOD

    METHOD isSelf : BOOL
        VAR_INPUT
            other : IA;
        END_VAR
        isSelf := other = self();
    END_METHOD
END_FUNCTION_BLOCK

FUNCTION main
    VAR
        x1, x2 : FbX;
        y1 : FbY;
        z : FbZ;
        outer : FbOuter;
        nil1, nil2 : IA;
        a1, a2, a3, aY, aUp, aOuter, aInner : IA;
        b1, bZ : IB;
        dZ : ID;
        aZ, aZviaB, aZviaD : IA;
        list : ARRAY[0..1] OF IA;
    END_VAR

    x1.id := 1;
    outer.inner.id := 5;
    a1 := x1;
    a2 := x1;
    a3 := x2;
    aY := y1;
    b1 := x1;
    aUp := b1;
    aOuter := outer;
    aInner := outer.inner;

    // CHECK: unassigned: 1 0 0
    printf('unassigned: %d %d %d$N', nil1 = nil2, nil1 <> nil2, a1 = nil1);

    // CHECK-NEXT: same instance: 1 0 1
    printf('same instance: %d %d %d$N', a1 = a2, a1 <> a2, aUp = a1);

    // CHECK-NEXT: other instance: 0 1 0 0
    printf('other instance: %d %d %d %d$N', a1 = a3, a1 <> a3, a1 = aY, aOuter = aInner);

    bZ := z;
    dZ := z;
    aZviaB := bZ;
    aZviaD := dZ;
    aZ := z;

    // CHECK-NEXT: diamond: 1 1 1
    printf('diamond: %d %d %d$N', aZviaB = aZviaD, aZ = aZviaB, aZ = aZviaD);

    // CHECK-NEXT: calls: 1 0 1
    printf('calls: %d %d %d$N', outer.isSelf(aOuter), outer.isSelf(a1), outer.self() = aOuter);

    list[0] := x1;
    list[1] := x2;

    // CHECK-NEXT: array elements: 1 0
    printf('array elements: %d %d$N', list[0] = a1, list[1] = a1);

    // CHECK-NEXT: dispatch: 1 1001 4 5
    printf('dispatch: %d %d %d %d$N', a1.getId(), b1.getB(), aOuter.getId(), aInner.getId());
END_FUNCTION
