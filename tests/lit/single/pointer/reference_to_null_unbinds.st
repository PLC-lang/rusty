// RUN: %COMPILE %s && %RUN | %CHECK %s
// `REF= 0` unbinds a reference: the whole pointer is set to null, not only as many bytes as the
// referenced type has (2 for INT, 4 for DINT).
FUNCTION main
    VAR
        targetInt : INT;
        targetDint : DINT;
        refInt : REFERENCE TO INT;
        refDint : REFERENCE TO DINT;
        refToInt : REF_TO INT;
    END_VAR

    refInt REF= targetInt;
    refDint REF= targetDint;
    refToInt REF= targetInt;

    // CHECK: bound: 1 1 1
    printf('bound: %d %d %d$N', ADR(refInt) <> 0, ADR(refDint) <> 0, refToInt <> 0);

    refInt REF= 0;
    refDint REF= 0;
    refToInt REF= 0;

    // CHECK: unbound: 1 1 1
    printf('unbound: %d %d %d$N', ADR(refInt) = 0, ADR(refDint) = 0, refToInt = 0);
END_FUNCTION
