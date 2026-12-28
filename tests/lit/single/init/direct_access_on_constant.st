// RUN: %COMPILE %s && %RUN | %CHECK %s
// A direct access on a constant is a valid initial value for constants, global variables, and
// POU variables. It has the value that the same access has in a body.

VAR_GLOBAL CONSTANT
    constDW : DWORD := DWORD#16#DEADBEEF;
    constLW : LWORD := 16#0123456789ABCDEF;
    negative : DINT := -2;
    position : DINT := 1;

    constBit : BOOL := constDW.%X0;
    constShortBit : BOOL := constDW.4;
    constByte : BYTE := constDW.%B1;
    constWord : WORD := constDW.%W1;
    constDWord : DWORD := constLW.%D1;
    constChained : BYTE := constDW.%W1.%B1;
    constOfSigned : BYTE := negative.%B3;
    constByPosition : WORD := constDW.%Wposition;
    constInExpression : WORD := constDW.%W1 + 1;
    constOfGlobalReference : WORD := .constDW.%W0;
    constOfExpression : WORD := (constDW OR constDW).%Wposition;
    constOfSignedExpression : BYTE := (negative + negative).%B1;
END_VAR

VAR_GLOBAL
    globalWord : WORD := constDW.%W1;
END_VAR

FUNCTION_BLOCK fb
VAR_OUTPUT
    memberWord : WORD := constDW.%W0;
END_VAR
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    localByte : BYTE := constDW.%B3;
    instance : fb;
END_VAR
VAR CONSTANT
    localConstWord : WORD := constDW.%W0;
END_VAR
    // CHECK: bits 1 0
    printf('bits %d %d$N', constBit, constShortBit);
    // CHECK: body bits 1 0
    printf('body bits %d %d$N', constDW.%X0, constDW.4);

    // CHECK: parts BE DEAD 1234567 DE FF
    printf('parts %X %X %X %X %X$N', constByte, constWord, constDWord, constChained, constOfSigned);
    // CHECK: body parts BE DEAD 1234567 DE FF
    printf('body parts %X %X %X %X %X$N', constDW.%B1, constDW.%W1, constLW.%D1, constDW.%W1.%B1, negative.%B3);

    // CHECK: computed DEAD DEAE BEEF
    printf('computed %X %X %X$N', constByPosition, constInExpression, constOfGlobalReference);

    // CHECK: of expression DEAD FF
    printf('of expression %X %X$N', constOfExpression, constOfSignedExpression);
    // CHECK: body of expression DEAD FF
    printf('body of expression %X %X$N', (constDW OR constDW).%Wposition, (negative + negative).%B1);

    // CHECK: variables DEAD BEEF DE BEEF
    printf('variables %X %X %X %X$N', globalWord, instance.memberWord, localByte, localConstWord);

    // CHECK: label DEAD
    CASE 16#DEAD OF
        .constDW.%W0: printf('label BEEF$N');
        .constDW.%W1: printf('label DEAD$N');
    END_CASE
END_FUNCTION
