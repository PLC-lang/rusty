// RUN: %COMPILE %s && %RUN | %CHECK %s
// `p[i]` is the element that is `i` elements after the target of `p`, for reads and writes.

TYPE Telegram : STRUCT
    id : INT;
    pData : POINTER TO BYTE;
END_STRUCT END_TYPE

FUNCTION fill
VAR_INPUT
    p : POINTER TO BYTE;
    size : UINT;
END_VAR
VAR
    i : UINT;
END_VAR
    FOR i := 0 TO size - 1 DO
        p[i] := 65;
    END_FOR
END_FUNCTION

FUNCTION writeInOut
VAR_IN_OUT
    p : POINTER TO BYTE;
END_VAR
    p[1] := 66;
END_FUNCTION

FUNCTION next : POINTER TO DINT
VAR_INPUT
    p : POINTER TO DINT;
END_VAR
    next := p + 1;
END_FUNCTION

FUNCTION main : DINT
VAR
    bytes : ARRAY[0..255] OF BYTE;
    values : ARRAY[0..3] OF DINT := [10, 20, 30, 40];
    matrix : ARRAY[0..1] OF ARRAY[0..1] OF DINT := [[1, 2], [3, 4]];
    telegrams : ARRAY[0..1] OF Telegram;
    texts : ARRAY[0..1] OF STRING[5] := ['one', 'two'];

    pByte : POINTER TO BYTE;
    pValue : REF_TO DINT;
    ppValue : POINTER TO POINTER TO DINT;
    pRow : POINTER TO ARRAY[0..1] OF DINT;
    pTelegram : POINTER TO Telegram;
    pText : POINTER TO STRING[5];

    minusOne : INT := -1;
    large : USINT := 200;
    big : LWORD := 1;
END_VAR
    // Reads and writes of single bytes
    pByte := ADR(bytes);
    fill(pByte, 3);
    writeInOut(pByte);
    printf('%d %d %d %d$N', bytes[0], pByte[1], pByte[2], pByte[3]); // CHECK: 65 66 65 0

    // An unsigned index is not sign-extended
    bytes[200] := 7;
    printf('%d$N', pByte[large]); // CHECK-NEXT: 7

    // The step is the size of the element, also for a negative index
    pValue := REF(values[1]);
    pValue[1] := 31;
    printf('%d %d %d %d$N', pValue[0], pValue[minusOne], pValue[big], pValue[1 + 1]); // CHECK-NEXT: 20 10 31 40

    // A pointer that is the result of a call or of another index access
    ppValue := ADR(pValue);
    printf('%d %d %d$N', next(pValue)[1], REF(values[0])[1], ppValue[0][2]); // CHECK-NEXT: 40 20 40

    // Structs, texts and arrays as elements
    pTelegram := ADR(telegrams);
    pTelegram[1].id := 5;
    pTelegram[1].pData := pByte;
    pTelegram[1].pData[2] := 9;
    printf('%d %d$N', telegrams[1].id, bytes[2]); // CHECK-NEXT: 5 9

    pText := ADR(texts);
    pText[0] := pText[1];
    printf('%s$N', ADR(texts[0])); // CHECK-NEXT: two

    pRow := ADR(matrix);
    printf('%d %d$N', pRow[1][0], pRow^[1]); // CHECK-NEXT: 3 2

    // A single bit of an element
    pByte[0].1 := TRUE;
    printf('%d$N', bytes[0]); // CHECK-NEXT: 67
    main := 0;
END_FUNCTION
