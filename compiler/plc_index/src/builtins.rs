use plc_ast::{
    ast::{
        flatten_expression_list, pre_process, resolve_argument_slots, AstNode, AstStatement, CompilationUnit,
        LinkageType, TypeNature,
    },
    provider::IdProvider,
};
use plc_source::source_location::SourceLocationFactory;

use crate::{lexer, parser};

/// Declares the [`Builtin`] functions, each with its name and the file that declares its signature.
macro_rules! builtins {
    ($($variant:ident => ($name:literal, $file:literal),)*) => {
        /// A function that is always part of a compiled application.
        ///
        /// The resolver, the validator, and codegen each match on it for their part of its behavior.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Builtin {
            $($variant,)*
        }

        impl Builtin {
            pub const ALL: &'static [Builtin] = &[$(Builtin::$variant,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Builtin::$variant => $name,)*
                }
            }

            fn declaration(self) -> &'static str {
                match self {
                    $(Builtin::$variant => include_str!($file),)*
                }
            }
        }
    };
}

builtins! {
    Abs => ("ABS", "builtins/ABS.pli"),
    Add => ("ADD", "builtins/ADD.pli"),
    Adr => ("ADR", "builtins/ADR.pli"),
    And => ("AND", "builtins/Keywords/AND.pli"),
    Div => ("DIV", "builtins/DIV.pli"),
    Equal => ("EQ", "builtins/Comparison/EQ.pli"),
    GreaterOrEqual => ("GE", "builtins/Comparison/GE.pli"),
    Greater => ("GT", "builtins/Comparison/GT.pli"),
    IsValidRef => ("__ISVALIDREF", "builtins/__ISVALIDREF.pli"),
    LessOrEqual => ("LE", "builtins/Comparison/LE.pli"),
    LowerBound => ("LOWER_BOUND", "builtins/LOWER_BOUND.pli"),
    Less => ("LT", "builtins/Comparison/LT.pli"),
    Mod => ("MOD", "builtins/Keywords/MOD.pli"),
    Move => ("MOVE", "builtins/MOVE.pli"),
    Mul => ("MUL", "builtins/MUL.pli"),
    Mux => ("MUX", "builtins/MUX.pli"),
    NotEqual => ("NE", "builtins/Comparison/NE.pli"),
    Not => ("NOT", "builtins/Keywords/NOT.pli"),
    Or => ("OR", "builtins/Keywords/OR.pli"),
    Ref => ("REF", "builtins/REF.pli"),
    Sel => ("SEL", "builtins/SEL.pli"),
    Shl => ("SHL", "builtins/SHL.pli"),
    Shr => ("SHR", "builtins/SHR.pli"),
    SizeOf => ("SIZEOF", "builtins/SIZEOF.pli"),
    Sub => ("SUB", "builtins/SUB.pli"),
    UpperBound => ("UPPER_BOUND", "builtins/UPPER_BOUND.pli"),
    Xor => ("XOR", "builtins/Keywords/XOR.pli"),
}

/// The natures `ADD`, `SUB`, `MUL` and `DIV` accept, the same as their operators
pub const ARITHMETIC_NATURES: &[TypeNature] = &[TypeNature::Num, TypeNature::Bit];

/// The natures the bitwise operators `AND`, `OR`, `XOR` and `NOT` accept
pub const BITWISE_NATURES: &[TypeNature] = &[TypeNature::Bit, TypeNature::Int];

/// The natures `MOD` accepts: numbers, and a duration together with a duration of the same type
pub const MODULO_NATURES: &[TypeNature] = &[TypeNature::Num, TypeNature::Duration];

/// Parses the declarations of all builtin functions.
pub fn parse_built_ins(id_provider: IdProvider) -> CompilationUnit {
    let src = Builtin::ALL.iter().map(|it| it.declaration()).collect::<Vec<_>>().join(" ");
    let mut unit = parser::parse(
        lexer::lex_with_ids(&src, id_provider.clone(), SourceLocationFactory::internal(&src)),
        LinkageType::BuiltIn,
        "<builtin>",
    )
    .0;

    pre_process(&mut unit, id_provider);
    unit
}

/// Returns the builtin function with the given name, in any letter case.
pub fn get_builtin(name: &str) -> Option<Builtin> {
    Builtin::ALL.iter().copied().find(|it| it.name().eq_ignore_ascii_case(name))
}

/// Orders the arguments of a builtin call into declaration order, such that `NE(IN2 := b, IN1 := a)`
/// yields `[IN1 := a, IN2 := b]`. A named argument stays wrapped in its assignment, see
/// `extract_actual_parameter` for its value.
pub fn order_call_arguments<'a>(
    parameters: &'a AstNode,
    option_named_parameters: Option<&[&str]>,
) -> Vec<&'a AstNode> {
    let params = flatten_expression_list(parameters);
    match option_named_parameters {
        Some(named_parameters) => order_arguments(&params, named_parameters),
        None => params,
    }
}

/// Orders the arguments of a call into the order `declared_names` declares the parameters in, such that
/// `SEL(IN1 := c, a, b)` yields `[a, b, IN1 := c]`; see `resolve_argument_slots` for the binding rule.
/// A slot no argument binds to (a call with too few arguments, reported during validation) keeps the
/// argument written at its position.
pub fn order_arguments<'a>(params: &[&'a AstNode], declared_names: &[&str]) -> Vec<&'a AstNode> {
    let slots = resolve_argument_slots(params, declared_names.iter().copied());

    (0..params.len())
        .map(|slot| match slots.iter().position(|it| *it == Some(slot)) {
            Some(index) => params[index],
            None => params[slot],
        })
        .collect()
}

/// Helper function to extract the actual parameter from Assignment nodes when dealing with named arguments
/// For named arguments like `func(param := value)`, the AST contains an Assignment node where we need
/// to extract the right-hand side (the actual value). For positional arguments, use the parameter directly.
pub fn extract_actual_parameter(param: &AstNode) -> &AstNode {
    if let AstStatement::Assignment(assignment) = param.get_stmt() {
        // Named argument: extract the actual value from the right side of the assignment
        assignment.right.as_ref()
    } else {
        // Positional argument: use the parameter directly
        param
    }
}
