// RUN: %COMPILE %s && %RUN | %CHECK %s
// The base of a direct access in an initial value is a constant or a typed literal. The constant
// can be declared after its use. A member of a variable is no constant, also when a global
// constant has the name of the member.

TYPE Rec : STRUCT
    flags : DWORD := 16#AABBCCDD;
END_STRUCT END_TYPE

VAR_GLOBAL CONSTANT
    flags : DWORD := 1;
    ofTypedLiteral : BYTE := DWORD#16#1234FF.%B1;
    ofLaterConstant : WORD := late.%W0;
    late : DWORD := 16#0000CAFE;
END_VAR

VAR_GLOBAL
    rec : Rec;
    ofConstant : WORD := flags.%W0;
END_VAR

FUNCTION main : DINT
    // CHECK: constants 34 CAFE 1
    printf('constants %X %X %X$N', ofTypedLiteral, ofLaterConstant, ofConstant);
    // CHECK: member AABB
    printf('member %X$N', rec.flags.%W1);
END_FUNCTION
