// Copyright (c) 2020 Ghaith Hachem and Mathias Rieder
//!A St&ructured Text LLVM Frontent
//!
//! RuSTy is an [`ST`] Compiler using LLVM
//!
//! # Features
//! ## Standard language support
//! Most of the [`IEC61131-3`] standard for ST and general programing is supported.
//! ## Native compilation
//! A (currently) single ST files into object code using LLVM.
//! A compiled object can be linked statically or dynamically linked
//!     with other programs using standard compiler linkers (ld, clang, gcc)
//! ## IR Output
//! An [`IR`] file can be generated from any given ST file in order to examin the generated LLVM IR code.
//! For a usage guide refer to the [User Documentation](../../)
//!
//! [`ST`]: https://en.wikipedia.org/wiki/Structured_text
//! [`IEC61131-3`]: https://en.wikipedia.org/wiki/IEC_61131-3
//! [`IR`]: https://llvm.org/docs/LangRef.html

pub mod hardware_binding;
pub mod hw_map;
pub use plc_codegen as codegen;
pub use plc_index::{builtins, expression_path, index, typesystem};
pub use plc_lexer as lexer;
pub use plc_lexer::expect_token;
pub use plc_linker as linker;
pub use plc_lowering as lowering;
pub use plc_options::{
    output, ConfigFormat, DebugLevel, ErrorFormat, OptimizationLevel, Target, Threads, DEFAULT_DWARF_VERSION,
};
pub use plc_parser as parser;
pub use plc_resolver as resolver;
pub use plc_validation as validation;

#[macro_use]
#[cfg(test)]
extern crate pretty_assertions;
