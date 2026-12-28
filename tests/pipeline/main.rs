//! Tests that run the whole compiler pipeline through the driver.

use plc::{
    builtins,
    index::{indexer, Index},
    lexer, parser,
    typesystem::get_builtin_types,
};
use plc_ast::{
    ast::{pre_process, CompilationUnit, LinkageType},
    provider::IdProvider,
};
use plc_source::source_location::SourceLocationFactory;

mod adr {
    mod arrays_adr;
    mod enum_adr;
    mod initializer_functions_adr;
    mod strings_adr;
    mod structs_adr;
}

mod codegen {
    mod complex_initializers;
    mod debug_tests;
    mod oop_tests;
    mod polymorphism;
    mod pou_initializers;
    mod retain_tests;
}

mod lowering {
    mod array_lowering_tests;
    mod control_statement;
    mod destructor_tests;
    mod inheritance_tests;
    mod initializer;
    mod initializer_tests;
    mod loops;
    mod polymorphism {
        mod dispatch {
            mod interface;
            mod pou;
        }
        mod table {
            mod interface;
        }
    }
    mod reference_to_return;
    mod retain;
    mod super_tests;
}

mod resolver {
    mod resolve_and_lower_init_functions;
}

mod validation {
    mod array_validation_tests;
    mod interface_validation_tests;
    mod polymorphism_validation_tests;
    mod pou_validation_tests;
    mod property_validation_tests;
    mod recursive_validation_tests;
    mod statement_validation_tests;
    mod super_keyword_validation_tests;
    mod this_keyword_validation_tests;
}

/// Indexes the given units together with the built-in functions and types.
fn index_units(units: &[CompilationUnit]) -> Index {
    let mut index = Index::default();
    index.import(indexer::index(&builtins::parse_built_ins(IdProvider::default())));
    for data_type in get_builtin_types() {
        index.register_type(data_type);
    }
    for unit in units {
        index.import(indexer::index(unit));
    }
    index
}

/// Parses and indexes the given source without any lowering.
fn index(src: &str) -> Index {
    let ids = IdProvider::default();
    let tokens = lexer::lex_with_ids(src, ids.clone(), SourceLocationFactory::internal(src));
    let (mut unit, _) = parser::parse(tokens, LinkageType::Internal, "test.st");
    pre_process(&mut unit, ids);
    index_units(&[unit])
}
