// RUN: %COMPILE %s && %RUN | %CHECK %s

// Verify that elements and members of by-reference variables are accessible when the variable type is an alias.
TYPE
    MyIntArray : ARRAY[1..3] OF INT;
    DerivedIntArray : MyIntArray;
    MyStruct : STRUCT
        value : INT;
        elements : DerivedIntArray;
    END_STRUCT;
    DerivedStruct : MyStruct;
END_TYPE

FUNCTION write_output
VAR_OUTPUT
    out_array : DerivedIntArray;
    out_struct : DerivedStruct;
END_VAR
    out_array[1] := 1;
    out_struct.value := 2;
    out_struct.elements[3] := 3;
END_FUNCTION

FUNCTION write_in_out
VAR_IN_OUT
    in_out_array : DerivedIntArray;
    in_out_struct : DerivedStruct;
END_VAR
    in_out_array[2] := in_out_array[1] + 3;
    in_out_struct.value := in_out_struct.value + 3;
END_FUNCTION

FUNCTION read_ref_input : INT
VAR_INPUT {ref}
    in_array : DerivedIntArray;
    in_struct : DerivedStruct;
END_VAR
    read_ref_input := in_array[2] + in_struct.value;
END_FUNCTION

FUNCTION return_alias : DerivedIntArray
    return_alias[3] := 10;
END_FUNCTION

FUNCTION_BLOCK writer
VAR_IN_OUT
    in_out_array : DerivedIntArray;
END_VAR
    in_out_array[3] := 11;
END_FUNCTION_BLOCK

FUNCTION main : DINT
VAR
    numbers : DerivedIntArray;
    record : DerivedStruct;
    returned : DerivedIntArray;
    reference : REFERENCE TO DerivedIntArray;
    instance : writer;
END_VAR
    write_output(out_array => numbers, out_struct => record);
    printf('%d %d %d$N', numbers[1], record.value, record.elements[3]); // CHECK: 1 2 3

    write_in_out(numbers, record);
    printf('%d %d$N', numbers[2], record.value);                        // CHECK: 4 5

    printf('%d$N', read_ref_input(numbers, record));                    // CHECK: 9

    returned := return_alias();
    printf('%d$N', returned[3]);                                        // CHECK: 10

    instance(in_out_array := numbers);
    printf('%d$N', numbers[3]);                                         // CHECK: 11

    reference REF= numbers;
    reference[1] := 12;
    printf('%d$N', numbers[1]);                                         // CHECK: 12

    main := 0;
END_FUNCTION
