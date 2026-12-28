// RUN: %COMPILE %s && %RUN | %CHECK %s
FUNCTION main : DINT
VAR
    dt1  : DT := DT#2024-01-01-00:00:00;
    ud   : UDINT := 1704067200;
    tod1 : TOD := TOD#01:02:03;
    s    : STRING := 'T#1s500ms';
END_VAR
    // Date and time to integer and bit string, the value is cut to the target width
    printf('%d$N', TIME_TO_SINT(T#1s300ms));                                     // CHECK: 20
    printf('%d$N', TIME_TO_DINT(T#24d20h31m23s648ms));                           // CHECK: -2147483648
    printf('%d$N', LTIME_TO_INT(LTIME#-5ns));                                    // CHECK: -5
    printf('%u$N', DT_TO_UDINT(dt1));                                            // CHECK: 1704067200
    printf('%u$N', DT_TO_DWORD(dt1));                                            // CHECK: 1704067200
    printf('%d$N', DATE_TO_UINT(D#1970-01-02));                                  // CHECK: 20864
    printf('%d$N', TOD_TO_DINT(tod1));                                           // CHECK: 3723000
    printf('%d$N', LTOD_TO_BYTE(LTOD#00:00:00.000000255));                       // CHECK: 255
    printf('%lld$N', LDT_TO_LINT(LDT#1970-01-01-00:00:01));                      // CHECK: 1000000000

    // Date and time to real
    printf('%.1f$N', TIME_TO_REAL(T#1s500ms));                                   // CHECK: 1500.0
    printf('%.1f$N', LTIME_TO_REAL(LTIME#-5ns));                                 // CHECK: -5.0
    printf('%.1f$N', DT_TO_LREAL(dt1));                                          // CHECK: 1704067200.0

    // Integer and bit string to date and time
    printf('%s$N', REF(DT_TO_STRING(DINT_TO_DT(0))));                            // CHECK: DT#1970-01-01-00:00:00
    printf('%s$N', REF(DT_TO_STRING(UDINT_TO_DT(ud))));                          // CHECK: DT#2024-01-01-00:00:00
    printf('%s$N', REF(DT_TO_STRING(SINT_TO_DT(-1))));                           // CHECK: DT#2106-02-07-06:28:15
    printf('%s$N', REF(TOD_TO_STRING(DWORD_TO_TOD(3723000))));                   // CHECK: TOD#01:02:03
    printf('%s$N', REF(DATE_TO_STRING(USINT_TO_DATE(0))));                       // CHECK: D#1970-01-01
    printf('%s$N', REF(LDT_TO_STRING(UDINT_TO_LDT(1000000000))));                // CHECK: LDT#1970-01-01-00:00:01
    printf('%lld$N', LTIME_TO_LINT(INT_TO_LTIME(-5)));                             // CHECK: -5

    // Between date and time types
    printf('%s$N', REF(DT_TO_STRING(DATE_TO_DT(D#2024-05-05))));                 // CHECK: DT#2024-05-05-00:00:00
    printf('%s$N', REF(LDT_TO_STRING(LDATE_TO_LDT(LDATE#2024-05-05))));          // CHECK: LDT#2024-05-05-00:00:00
    printf('%s$N', REF(TIME_TO_STRING(TOD_TO_TIME(tod1))));                      // CHECK: T#1h2m3s
    printf('%s$N', REF(LTIME_TO_STRING(LTOD_TO_LTIME(LTOD#01:02:03))));          // CHECK: LTIME#1h2m3s
    printf('%s$N', REF(LDATE_TO_STRING(LDT_TO_LDATE(LDT#2024-05-05-13:30:15)))); // CHECK: LDATE#2024-05-05
    printf('%s$N', REF(DATE_TO_STRING(LDATE_TO_DATE(LDATE#2024-05-05))));        // CHECK: D#2024-05-05
    printf('%s$N', REF(LDATE_TO_STRING(DATE_TO_LDATE(D#2024-05-05))));           // CHECK: LDATE#2024-05-05
    printf('%s$N', REF(LDATE_TO_STRING(DATE_TO_LDATE(D#2106-02-07))));           // CHECK: LDATE#2106-02-07

    // Generic conversions
    printf('%s$N', REF(DT_TO_STRING(TO_DT(0))));                                 // CHECK: DT#1970-01-01-00:00:00
    printf('%s$N', REF(DT_TO_STRING(TO_DT(ud))));                                // CHECK: DT#2024-01-01-00:00:00
    printf('%s$N', REF(TOD_TO_STRING(TO_TOD(WORD#1000))));                       // CHECK: TOD#00:00:01
    printf('%u$N', TO_DWORD(dt1));                                               // CHECK: 1704067200
    printf('%d$N', TO_BYTE(T#1s300ms));                                          // CHECK: 20
    printf('%s$N', REF(TIME_TO_STRING(TO_TIME(tod1))));                          // CHECK: T#1h2m3s
    printf('%s$N', REF(TIME_TO_STRING(TO_TIME(s))));                             // CHECK: T#1s500ms
    printf('%s$N', REF(DT_TO_STRING(TO_DT(D#2024-05-05))));                      // CHECK: DT#2024-05-05-00:00:00
    printf('%s$N', REF(DATE_TO_STRING(TO_DATE(LDATE#2024-05-05))));              // CHECK: D#2024-05-05
    printf('%s$N', REF(LDATE_TO_STRING(TO_LDATE(D#2024-05-05))));                // CHECK: LDATE#2024-05-05
    printf('%s$N', REF(DATE_TO_STRING(TO_DATE(D#2024-05-05))));                  // CHECK: D#2024-05-05
END_FUNCTION
