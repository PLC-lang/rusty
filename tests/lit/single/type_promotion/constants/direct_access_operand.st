// RUN: %COMPILE %s && %RUN | %CHECK %s
// A direct access on a constant is an operand of the accessed type: NOT inverts the accessed bits only, and a
// constant of a signed type keeps the accessed bits as a value of its own type. Each declaration has the value
// of the same expression in a body.

VAR_GLOBAL CONSTANT
    constDW : DWORD := 16#DEADBE00;

    notByte : LINT := NOT constDW.%B0;
    notWord : LINT := NOT constDW.%W1;
    notBit : BOOL := NOT constDW.%X0;
    notGlobal : LINT := NOT .constDW.%B0;
    allBits : BOOL := (NOT constDW.%B0) = BYTE#255;
    signedByte : SINT := constDW.%B1;
    isNegative : BOOL := signedByte < 0;
END_VAR

FUNCTION main : DINT
VAR
    bodyNotByte, bodyNotWord, bodyNotGlobal : LINT;
    bodyNotBit, bodyAllBits, bodyIsNegative : BOOL;
    bodySigned : SINT;
END_VAR
    bodyNotByte := NOT constDW.%B0;
    bodyNotWord := NOT constDW.%W1;
    bodyNotBit := NOT constDW.%X0;
    bodyNotGlobal := NOT .constDW.%B0;
    bodyAllBits := (NOT constDW.%B0) = BYTE#255;
    bodySigned := constDW.%B1;
    bodyIsNegative := bodySigned < 0;

    // CHECK: NOT 255 8530 1 255
    printf('NOT %lld %lld %d %lld$N', notByte, notWord, notBit, notGlobal);
    // CHECK-NEXT: body NOT 255 8530 1 255
    printf('body NOT %lld %lld %d %lld$N', bodyNotByte, bodyNotWord, bodyNotBit, bodyNotGlobal);

    // CHECK-NEXT: comparison 1
    printf('comparison %d$N', allBits);
    // CHECK-NEXT: body comparison 1
    printf('body comparison %d$N', bodyAllBits);

    // CHECK-NEXT: signed -66 1
    printf('signed %d %d$N', signedByte, isNegative);
    // CHECK-NEXT: body signed -66 1
    printf('body signed %d %d$N', bodySigned, bodyIsNegative);
END_FUNCTION
