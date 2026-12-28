// RUN: %COMPILE %s && %RUN | %CHECK %s
// A direct access reads the constant that its scope sees: the constant of the method, then the
// constant of the POU, then the global constant.

VAR_GLOBAL CONSTANT
    SERIAL : DWORD := 16#CAFEBABE;
END_VAR

FUNCTION_BLOCK fb
VAR CONSTANT
    MASK : DWORD := 16#12345678;
    LOW : WORD := MASK.%W0;
    HIGH_BYTE : BYTE := MASK.%B3;
END_VAR
VAR
    fromLocalConstant : WORD := MASK.%W1;
    fromGlobalConstant : BYTE := SERIAL.%B0;
END_VAR
METHOD report
VAR CONSTANT
    MASK : DWORD := 16#AABBCCDD;
    PART : BYTE := MASK.%B2;
END_VAR
VAR
    local : WORD := MASK.%W0;
END_VAR
    // CHECK: method BB CCDD
    printf('method %X %X$N', PART, local);
END_METHOD
    // CHECK: fb 5678 12 1234 BE
    printf('fb %X %X %X %X$N', LOW, HIGH_BYTE, fromLocalConstant, fromGlobalConstant);
END_FUNCTION_BLOCK

PROGRAM prog
VAR CONSTANT
    SERIAL : DWORD := 16#0BADF00D;
    PART : WORD := SERIAL.%W1;
    GLOBAL_PART : WORD := .SERIAL.%W1;
END_VAR
VAR
    bit : BOOL := PART.%X0;
END_VAR
    // CHECK: prog BAD CAFE 1
    printf('prog %X %X %d$N', PART, GLOBAL_PART, bit);
END_PROGRAM

FUNCTION main : DINT
VAR
    instance : fb;
END_VAR
    instance.report();
    instance();
    prog();
END_FUNCTION
