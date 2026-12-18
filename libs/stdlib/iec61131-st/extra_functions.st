(******************************************************************************
*
* Converts LREAL to TIME.
*
******************************************************************************)
{external}
FUNCTION LREAL_TO_TIME : TIME
VAR_INPUT
    IN : LREAL;
END_VAR
END_FUNCTION

{external}
FUNCTION LREAL_TO_LTIME : LTIME
VAR_INPUT
    IN : LREAL;
END_VAR
END_FUNCTION

(******************************************************************************
*
* Converts REAL to TIME.
*
******************************************************************************)
FUNCTION REAL_TO_TIME : TIME
VAR_INPUT
    IN : REAL;
END_VAR
    REAL_TO_TIME := LREAL_TO_TIME(IN);
END_FUNCTION

FUNCTION REAL_TO_LTIME : LTIME
VAR_INPUT
    IN : REAL;
END_VAR
    REAL_TO_LTIME := LREAL_TO_LTIME(IN);
END_FUNCTION

(******************************************************************************
*
* Converts BOOL to TIME.
*
******************************************************************************)
FUNCTION BOOL_TO_TIME : TIME
VAR_INPUT
    IN : BOOL;
END_VAR
    IF IN THEN
        BOOL_TO_TIME := 1;
    ELSE
        BOOL_TO_TIME := 0;
    END_IF;
END_FUNCTION

FUNCTION BOOL_TO_LTIME : LTIME
VAR_INPUT
    IN : BOOL;
END_VAR
    IF IN THEN
        BOOL_TO_LTIME := 1;
    ELSE
        BOOL_TO_LTIME := 0;
    END_IF;
END_FUNCTION

(******************************************************************************
*
* Converts LINT to BOOL.
*
******************************************************************************)
FUNCTION LINT_TO_BOOL : BOOL
VAR_INPUT
    IN : LINT;
END_VAR
   IF IN = 0 THEN
    LINT_TO_BOOL := FALSE;
   ELSE
    LINT_TO_BOOL := TRUE;
   END_IF;
END_FUNCTION

(******************************************************************************
*
* Converts DINT to BOOL.
*
******************************************************************************)
FUNCTION DINT_TO_BOOL : BOOL
VAR_INPUT
    IN : DINT;
END_VAR
   DINT_TO_BOOL := LINT_TO_BOOL(IN);
END_FUNCTION

(******************************************************************************
*
* Converts SINT to BOOL.
*
******************************************************************************)
FUNCTION SINT_TO_BOOL : BOOL
VAR_INPUT
    IN : SINT;
END_VAR
   SINT_TO_BOOL := IN <> 0;
END_FUNCTION

(******************************************************************************
*
* Converts USINT to BOOL.
*
******************************************************************************)
FUNCTION USINT_TO_BOOL : BOOL
VAR_INPUT
    IN : USINT;
END_VAR
   USINT_TO_BOOL := IN <> 0;
END_FUNCTION

(******************************************************************************
*
* Converts INT to BOOL.
*
******************************************************************************)
FUNCTION INT_TO_BOOL : BOOL
VAR_INPUT
    IN : INT;
END_VAR
   INT_TO_BOOL := IN <> 0;
END_FUNCTION

(******************************************************************************
*
* Converts UINT to BOOL.
*
******************************************************************************)
FUNCTION UINT_TO_BOOL : BOOL
VAR_INPUT
    IN : UINT;
END_VAR
   UINT_TO_BOOL := IN <> 0;
END_FUNCTION

(******************************************************************************
*
* Converts UDINT to BOOL.
*
******************************************************************************)
FUNCTION UDINT_TO_BOOL : BOOL
VAR_INPUT
    IN : UDINT;
END_VAR
   UDINT_TO_BOOL := IN <> 0;
END_FUNCTION

(******************************************************************************
*
* Converts ULINT to BOOL.
*
******************************************************************************)
FUNCTION ULINT_TO_BOOL : BOOL
VAR_INPUT
    IN : ULINT;
END_VAR
   ULINT_TO_BOOL := IN <> 0;
END_FUNCTION

(******************************************************************************
*
* Converts REAL to BOOL.
*
******************************************************************************)
FUNCTION REAL_TO_BOOL : BOOL
VAR_INPUT
    IN : REAL;
END_VAR
   REAL_TO_BOOL := NOT (IN = 0.0);
END_FUNCTION

(******************************************************************************
*
* Converts LREAL to BOOL.
*
******************************************************************************)
FUNCTION LREAL_TO_BOOL : BOOL
VAR_INPUT
    IN : LREAL;
END_VAR
   LREAL_TO_BOOL := NOT (IN = 0.0);
END_FUNCTION

(******************************************************************************
*
* Truncate REAL_TYPE to DINT.
*
******************************************************************************)
FUNCTION TRUNC < T : ANY_REAL > : DINT
VAR_INPUT
    IN : T;
END_VAR
END_FUNCTION

FUNCTION TRUNC__REAL : DINT
VAR_INPUT
    IN : REAL;
END_VAR
    TRUNC__REAL := REAL_TRUNC_DINT(IN);
END_FUNCTION

FUNCTION TRUNC__LREAL : DINT
VAR_INPUT
    IN : LREAL;
END_VAR
    TRUNC__LREAL := LREAL_TRUNC_DINT(IN);
END_FUNCTION

(******************************************************************************
*
* Returns the local TIME since midnight, which can be used make relative measurements
* by calculating the difference between TIME return-values.
*
******************************************************************************)
{external}
FUNCTION TIME : TIME END_FUNCTION

{external}
FUNCTION LTIME : LTIME END_FUNCTION
