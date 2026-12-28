// Copyright (c) 2020 Ghaith Hachem and Mathias Rieder
mod address_tests;
mod adr;
mod alignment_tests;
mod build_info_tests;
mod code_gen_tests;
mod codegen_error_messages_tests;
mod compare_instructions_tests;
mod const_evaluation_tests;
mod constants_tests;
mod control_statement_tests;
mod debug_tests {
    mod expression_debugging;
    mod path_remapping;
}
mod directaccess_test;
mod expression_tests;
mod fnptr;
mod function_tests;
mod generics_test;
mod initialization_test;
mod multifile_codegen_tests;
mod parameters_tests;
mod statement_codegen_test;
mod string_tests;
#[cfg(feature = "verify")]
mod switch_case_tests;
mod typesystem_test;
mod vla_tests;
