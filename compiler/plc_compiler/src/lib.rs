// Copyright (c) 2020 Ghaith Hachem and Mathias Rieder
//!A St&ructured Text LLVM Frontent
//!
//! RuSTy is an [`ST`] Compiler using LLVM
//!
//! This crate only exports items of the crates that make up the compiler. It is deprecated: depend on
//! those crates instead. Each deprecation warning names the crate to use.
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

#[deprecated(note = "use plc_index::builtins")]
pub mod builtins {
    pub use plc_index::builtins::*;
}

#[deprecated(note = "use plc_codegen")]
pub mod codegen {
    pub use plc_codegen::*;

    #[deprecated(note = "use plc_codegen::CodeGen")]
    pub type CodeGen<'ink> = plc_codegen::CodeGen<'ink>;

    #[deprecated(note = "use plc_codegen::CodegenContext")]
    pub type CodegenContext = plc_codegen::CodegenContext;

    #[deprecated(note = "use plc_codegen::GeneratedModule")]
    pub type GeneratedModule<'ink> = plc_codegen::GeneratedModule<'ink>;
}

#[deprecated(note = "use plc_index::expression_path")]
pub mod expression_path {
    pub use plc_index::expression_path::*;

    #[deprecated(note = "use plc_index::expression_path::ExpressionPath")]
    pub type ExpressionPath<'idx> = plc_index::expression_path::ExpressionPath<'idx>;
}

#[deprecated(note = "use plc_driver::hardware_binding")]
pub mod hardware_binding {
    pub use plc_driver::hardware_binding::*;
}

#[deprecated(note = "use plc_driver::hw_map")]
pub mod hw_map {
    pub use plc_driver::hw_map::*;

    #[deprecated(note = "use plc_driver::hw_map::HwMap")]
    pub type HwMap = plc_driver::hw_map::HwMap;
}

#[deprecated(note = "use plc_index::index")]
pub mod index {
    pub use plc_index::index::*;

    #[deprecated(note = "use plc_index::index::Index")]
    pub type Index = plc_index::index::Index;
}

#[deprecated(note = "use plc_lexer")]
pub mod lexer {
    pub use plc_lexer::*;

    #[deprecated(note = "use plc_lexer::ParseSession")]
    pub type ParseSession<'a> = plc_lexer::ParseSession<'a>;
}

#[deprecated(note = "use plc_linker")]
pub mod linker {
    pub use plc_linker::*;

    #[deprecated(note = "use plc_linker::Linker")]
    pub type Linker = plc_linker::Linker;
}

#[deprecated(note = "use plc_lowering")]
pub mod lowering {
    pub use plc_lowering::*;
}

#[deprecated(note = "use plc_options::output")]
pub mod output {
    pub use plc_options::output::*;
}

#[deprecated(note = "use plc_parser")]
pub mod parser {
    pub use plc_parser::*;

    use plc_ast::{
        ast::{CompilationUnit, LinkageType},
        provider::IdProvider,
    };
    use plc_diagnostics::{diagnostician::Diagnostician, diagnostics::Diagnostic};
    use plc_source::SourceCode;

    #[deprecated(note = "use plc_parser::parse")]
    pub fn parse(lexer: plc_lexer::ParseSession, linkage: LinkageType, file_name: &'static str) -> ParsedAst {
        plc_parser::parse(lexer, linkage, file_name)
    }

    #[deprecated(note = "use plc_parser::parse_file")]
    pub fn parse_file(
        source: &SourceCode,
        linkage: LinkageType,
        id_provider: IdProvider,
        diagnostician: &mut Diagnostician,
    ) -> Result<CompilationUnit, Diagnostic> {
        plc_parser::parse_file(source, linkage, id_provider, diagnostician)
    }
}

#[deprecated(note = "use plc_resolver")]
pub mod resolver {
    pub use plc_resolver::*;

    #[deprecated(note = "use plc_resolver::AnnotationMapImpl")]
    pub type AnnotationMapImpl = plc_resolver::AnnotationMapImpl;

    #[deprecated(note = "use plc_resolver::AstAnnotations")]
    pub type AstAnnotations = plc_resolver::AstAnnotations;

    #[deprecated(note = "use plc_resolver::TypeAnnotator")]
    pub type TypeAnnotator<'i> = plc_resolver::TypeAnnotator<'i>;
}

#[deprecated(note = "use plc_index::typesystem")]
pub mod typesystem {
    pub use plc_index::typesystem::*;

    #[deprecated(note = "use plc_index::typesystem::DataType")]
    pub type DataType = plc_index::typesystem::DataType;
}

#[deprecated(note = "use plc_validation")]
pub mod validation {
    pub use plc_validation::*;

    #[deprecated(note = "use plc_validation::Validator")]
    pub type Validator<'a> = plc_validation::Validator<'a>;
}

#[deprecated(note = "use plc_options::DEFAULT_DWARF_VERSION")]
pub const DEFAULT_DWARF_VERSION: usize = plc_options::DEFAULT_DWARF_VERSION;

pub use plc_lexer::expect_token;
pub use plc_options::{ConfigFormat, DebugLevel, ErrorFormat, OptimizationLevel, Target, Threads};
