// RUN: %COMPILE %s && %RUN | %CHECK %s
FUNCTION_BLOCK Base
VAR
    baseText : STRING := 'base';
END_VAR
PROPERTY_GET text : POINTER TO STRING
    text := ADR(baseText);
END_PROPERTY
PROPERTY_GET textRef : REF_TO STRING
    textRef := REF(baseText);
END_PROPERTY
END_FUNCTION_BLOCK

FUNCTION_BLOCK Derived EXTENDS Base
VAR
    derivedText : STRING := 'derived';
END_VAR
PROPERTY_GET text : POINTER TO STRING
    text := ADR(derivedText);
END_PROPERTY
PROPERTY_GET textRef : REF_TO STRING
    textRef := REF(derivedText);
END_PROPERTY
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    instance : Derived;
    asBase : POINTER TO Base;
END_VAR
    asBase := ADR(instance);
    printf('%s$N', instance.text);       // CHECK: derived
    printf('%s$N', asBase^.text);        // CHECK: derived
    printf('%s$N', asBase^.textRef);     // CHECK: derived
END_FUNCTION
