// RUN: %COMPILE %s && %RUN | %CHECK %s
FUNCTION main : DINT
    // TO_CHAR
    printf('%c$N', TO_CHAR(WCHAR#"a"));             // CHECK: a
    printf('%c$N', TO_CHAR(STRING#'foo'));          // CHECK: f

    // TO_WCHAR
    printf('%c$N', TO_WCHAR(CHAR#'a'));             // CHECK: a
    printf('%c$N', TO_WCHAR(WSTRING#"foo"));        // CHECK: f

    // TO_STRING
    printf('%s$N', REF(TO_STRING(CHAR#'a')));       // CHECK: a
    printf('%s$N', REF(TO_STRING(WSTRING#"foo")));  // CHECK: foo
    printf('%s$N', REF(TO_STRING(DT#2024-3-4-5:6:7)));                      // CHECK: DT#2024-03-04-05:06:07
    printf('%s$N', REF(TO_STRING(LDT#2024-3-4-5:6:7.5)));                   // CHECK: LDT#2024-03-04-05:06:07.500
    printf('%s$N', REF(TO_STRING(TOD#1:2:3)));                              // CHECK: TOD#01:02:03
    printf('%s$N', REF(TO_STRING(LTOD#1:2:3.5)));                           // CHECK: LTOD#01:02:03.500

    // TO_WSTRING
    printf('%s$N', REF(TO_STRING(TO_WSTRING(WCHAR#"a"))));      // CHECK: a
    printf('%s$N', REF(TO_STRING(TO_WSTRING(STRING#'foo'))));   // CHECK: foo
    printf('%s$N', REF(TO_STRING(TO_WSTRING(DT#2024-3-4-5:6:7))));          // CHECK: DT#2024-03-04-05:06:07
    printf('%s$N', REF(TO_STRING(TO_WSTRING(LDT#2024-3-4-5:6:7.5))));       // CHECK: LDT#2024-03-04-05:06:07.500
    printf('%s$N', REF(TO_STRING(TO_WSTRING(TOD#1:2:3))));                  // CHECK: TOD#01:02:03
    printf('%s$N', REF(TO_STRING(TO_WSTRING(LTOD#1:2:3.5))));               // CHECK: LTOD#01:02:03.500
END_FUNCTION
