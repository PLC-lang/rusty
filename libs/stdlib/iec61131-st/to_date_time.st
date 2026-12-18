FUNCTION TO_TIME<T: ANY> : TIME
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_TIME__TIME : TIME
    VAR_INPUT
        in : TIME;
    END_VAR

    TO_TIME__TIME := in;
END_FUNCTION

FUNCTION TO_TIME__LTIME : TIME
    VAR_INPUT
        in : LTIME;
    END_VAR

    TO_TIME__LTIME := LTIME_TO_TIME(in);
END_FUNCTION

FUNCTION TO_TIME__BOOL : TIME
    VAR_INPUT
        in : BOOL;
    END_VAR

    TO_TIME__BOOL := BOOL_TO_TIME(in);
END_FUNCTION

FUNCTION TO_TIME__REAL : TIME
    VAR_INPUT
        in : REAL;
    END_VAR

    TO_TIME__REAL := REAL_TO_TIME(in);
END_FUNCTION

FUNCTION TO_TIME__LREAL : TIME
    VAR_INPUT
        in : LREAL;
    END_VAR

    TO_TIME__LREAL := LREAL_TO_TIME(in);
END_FUNCTION

// -----------------------------------------------------------------------------------------------------------

FUNCTION TO_LTIME<T: ANY> : LTIME
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_LTIME__LTIME : LTIME
    VAR_INPUT
        in : LTIME;
    END_VAR

    TO_LTIME__LTIME := in;
END_FUNCTION

FUNCTION TO_LTIME__TIME : LTIME
    VAR_INPUT
        in : TIME;
    END_VAR

    TO_LTIME__TIME := TIME_TO_LTIME(in);
END_FUNCTION

FUNCTION TO_LTIME__BOOL : LTIME
    VAR_INPUT
        in : BOOL;
    END_VAR

    TO_LTIME__BOOL := BOOL_TO_LTIME(in);
END_FUNCTION

FUNCTION TO_LTIME__REAL : LTIME
    VAR_INPUT
        in : REAL;
    END_VAR

    TO_LTIME__REAL := REAL_TO_LTIME(in);
END_FUNCTION

FUNCTION TO_LTIME__LREAL : LTIME
    VAR_INPUT
        in : LREAL;
    END_VAR

    TO_LTIME__LREAL := LREAL_TO_LTIME(in);
END_FUNCTION

// -----------------------------------------------------------------------------------------------------------

FUNCTION TO_DT<T: ANY> : DT
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_DT__DATE_AND_TIME : DT
    VAR_INPUT
        in : DT;
    END_VAR

    TO_DT__DATE_AND_TIME := in;
END_FUNCTION

FUNCTION TO_DT__LDATE_AND_TIME : DT
    VAR_INPUT
        in : LDT;
    END_VAR

    TO_DT__LDATE_AND_TIME := LDT_TO_DT(in);
END_FUNCTION

// -----------------------------------------------------------------------------------------------------------

FUNCTION TO_DATE<T: ANY> : DATE
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_DATE__DATE_AND_TIME : DATE
    VAR_INPUT
        in : DT;
    END_VAR

    TO_DATE__DATE_AND_TIME := DT_TO_DATE(in);
END_FUNCTION

FUNCTION TO_DATE__LDATE_AND_TIME : DATE
    VAR_INPUT
        in : LDT;
    END_VAR

    TO_DATE__LDATE_AND_TIME := LDT_TO_DATE(in);
END_FUNCTION

// -----------------------------------------------------------------------------------------------------------

FUNCTION TO_LDATE<T: ANY> : LDATE
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_LDATE__DATE_AND_TIME : LDATE
    VAR_INPUT
        in : DT;
    END_VAR

    TO_LDATE__DATE_AND_TIME := DT_TO_LDATE(in);
END_FUNCTION

FUNCTION TO_LDATE__LDATE_AND_TIME : LDATE
    VAR_INPUT
        in : LDT;
    END_VAR

    TO_LDATE__LDATE_AND_TIME := LDATE_AND_TIME_TO_LDATE(in);
END_FUNCTION

// -----------------------------------------------------------------------------------------------------------

FUNCTION TO_TOD<T: ANY> : TOD
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_TOD__DATE_AND_TIME : TOD
    VAR_INPUT
        in : DT;
    END_VAR

    TO_TOD__DATE_AND_TIME := DT_TO_TOD(in);
END_FUNCTION

FUNCTION TO_TOD__LDATE_AND_TIME : TOD
    VAR_INPUT
        in : LDT;
    END_VAR

    TO_TOD__LDATE_AND_TIME := LDT_TO_TOD(in);
END_FUNCTION

FUNCTION TO_TOD__TIME_OF_DAY : TOD
    VAR_INPUT
        in : TOD;
    END_VAR

    TO_TOD__TIME_OF_DAY := in;
END_FUNCTION

FUNCTION TO_TOD__LTIME_OF_DAY : TOD
    VAR_INPUT
        in : LTOD;
    END_VAR

    TO_TOD__LTIME_OF_DAY := LTOD_TO_TOD(in);
END_FUNCTION

// -----------------------------------------------------------------------------------------------------------

FUNCTION TO_LTOD<T: ANY> : LTOD
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_LTOD__DATE_AND_TIME : LTOD
    VAR_INPUT
        in : DT;
    END_VAR

    TO_LTOD__DATE_AND_TIME := DT_TO_LTOD(in);
END_FUNCTION

FUNCTION TO_LTOD__LDATE_AND_TIME : LTOD
    VAR_INPUT
        in : LDT;
    END_VAR

    TO_LTOD__LDATE_AND_TIME := LDT_TO_LTOD(in);
END_FUNCTION

FUNCTION TO_LTOD__TIME_OF_DAY : LTOD
    VAR_INPUT
        in : TOD;
    END_VAR

    TO_LTOD__TIME_OF_DAY := TOD_TO_LTOD(in);
END_FUNCTION

FUNCTION TO_LTOD__LTIME_OF_DAY : LTOD
    VAR_INPUT
        in : LTOD;
    END_VAR

    TO_LTOD__LTIME_OF_DAY := in;
END_FUNCTION

// -----------------------------------------------------------------------------------------------------------

FUNCTION TO_LDT<T: ANY> : LDT
    VAR_INPUT
        in : T;
    END_VAR
END_FUNCTION

FUNCTION TO_LDT__DATE_AND_TIME : LDT
    VAR_INPUT
        in : DT;
    END_VAR

    TO_LDT__DATE_AND_TIME := DT_TO_LDT(in);
END_FUNCTION

FUNCTION TO_LDT__LDATE_AND_TIME : LDT
    VAR_INPUT
        in : LDT;
    END_VAR

    TO_LDT__LDATE_AND_TIME := in;
END_FUNCTION
