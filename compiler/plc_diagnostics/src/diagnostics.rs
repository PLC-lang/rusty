use std::{
    fmt::Display,
    ops::{Deref, DerefMut},
};

use serde::{Deserialize, Serialize};

use crate::diagnostics::diagnostics_registry::DIAGNOSTICS;
use plc_ast::ast::AstNode;
use plc_source::{
    source_location::{SourceLocation, SourceLocationFactory},
    SourceCode,
};

pub mod diagnostics_registry;

pub const INTERNAL_LLVM_ERROR: &str = "internal llvm codegen error";

/// a diagnostics severity
#[derive(Default, Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Ignore,
    #[default]
    Info,
    Warning,
    Error,
}

/// The `Diagnostics` struct describes an issue encountered during compile time.
/// The issue is defined by an `error_code` and had a defined `severity`
/// Diagnostic severity can be overridden when being reported.
#[derive(Debug)]
pub struct Diagnostic {
    pub inner: Box<DiagnosticsInner>,
}

#[derive(Debug)]
pub struct DiagnosticsInner {
    /// The Description of the error being reported.
    pub message: String,
    /// Primary location where the diagnostic occurred
    pub primary_location: SourceLocation,
    /// Seconday locations relevant to the diagnostics
    pub secondary_locations: Option<Vec<SourceLocation>>,
    /// Error code for reference in the documentation
    pub error_code: &'static str,
    /// Children of the current diagnostic
    pub sub_diagnostics: Vec<Diagnostic>,
    /// If the diagnostic is caused by an error, this field contains the original error
    pub internal_error: Option<anyhow::Error>,
}

impl Deref for Diagnostic {
    type Target = DiagnosticsInner;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for Diagnostic {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl std::error::Error for Diagnostic {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.internal_error.as_ref().and_then(|it| it.source())
    }
}

impl From<std::io::Error> for Diagnostic {
    fn from(value: std::io::Error) -> Self {
        Diagnostic::new(value.to_string()).with_error_code("E002").with_internal_error(value.into())
    }
}

/// Builder for Diagnostics
impl Diagnostic {
    pub fn new(message: impl Into<String>) -> Self {
        let inner = DiagnosticsInner {
            message: message.into(),
            primary_location: SourceLocation::undefined(),
            secondary_locations: Default::default(),
            error_code: "E001", //Default error if none specified
            sub_diagnostics: Default::default(),
            internal_error: Default::default(),
        };
        Self { inner: Box::new(inner) }
    }

    pub fn with_location<T>(mut self, location: T) -> Self
    where
        T: Into<SourceLocation>,
    {
        self.primary_location = location.into();
        self
    }

    pub fn with_secondary_location<T>(mut self, location: T) -> Self
    where
        T: Into<SourceLocation>,
    {
        self.secondary_locations.get_or_insert_with(Default::default).push(location.into());
        self
    }

    pub fn with_secondary_locations(mut self, locations: Vec<SourceLocation>) -> Self {
        self.secondary_locations.get_or_insert_with(Default::default).extend(locations);
        self
    }

    pub fn with_error_code(mut self, code: &'static str) -> Self {
        debug_assert!(DIAGNOSTICS.get(code).is_some(), "Error {code} does not exist");

        self.error_code = code;
        self
    }

    pub fn with_sub_diagnostic(mut self, diagnostic: Diagnostic) -> Self {
        self.sub_diagnostics.push(diagnostic);
        self
    }

    pub fn with_sub_diagnostics(mut self, diagnostics: Vec<Diagnostic>) -> Self {
        self.sub_diagnostics.extend(diagnostics);
        self
    }

    pub fn with_internal_error(mut self, error: anyhow::Error) -> Self {
        self.internal_error = Some(error);
        self
    }

    pub fn from_serde_error(error: serde_json::Error, source: &SourceCode) -> Self {
        let factory = SourceLocationFactory::for_source(source);
        let line = error.line();
        let column = error.column();

        // remove line, column from message
        let message = error.to_string();
        let message = if let Some(pos) = message.find("at line") {
            message.chars().take(pos).collect()
        } else {
            message
        };
        let range = factory.create_range_to_end_of_line(line, column);
        Diagnostic::new(message).with_error_code("E088").with_location(range)
    }
}

impl PartialEq for Diagnostic {
    fn eq(&self, other: &Self) -> bool {
        self.error_code == other.error_code
            && self.message == other.message
            && self.primary_location == other.primary_location
            && self.secondary_locations == other.secondary_locations
            && self.sub_diagnostics == other.sub_diagnostics
    }
}

impl Eq for Diagnostic {}

impl Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.get_message())?;
        let location = self.get_location();
        if !location.is_undefined() {
            write!(f, " at: {location}")
        } else {
            Ok(())
        }
    }
}

impl Diagnostic {
    pub fn get_message(&self) -> &str {
        self.message.as_str()
    }

    pub fn get_location(&self) -> SourceLocation {
        self.primary_location.clone()
    }

    pub fn get_secondary_locations(&self) -> Option<&[SourceLocation]> {
        self.secondary_locations.as_deref()
    }

    pub fn get_error_code(&self) -> &'static str {
        self.error_code
    }

    pub fn get_sub_diagnostics(&self) -> Vec<&Diagnostic> {
        let mut diagnostics = vec![];
        self.sub_diagnostics.iter().for_each(|d| {
            diagnostics.push(d);
            diagnostics.extend(d.get_sub_diagnostics());
        });
        diagnostics
    }
}

//Helper methods for diagnostics
impl Diagnostic {
    pub fn unexpected_token_found<T>(expected: &str, found: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Unexpected token: expected {expected} but found {found}"))
            .with_error_code("E007")
            .with_location(location)
    }

    pub fn missing_function<T>(location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new("Cannot generate code outside of function context.")
            .with_error_code("E072")
            .with_location(location.into())
    }

    pub fn codegen_error<T, U>(message: T, location: U) -> Diagnostic
    where
        T: Into<String>,
        U: Into<SourceLocation>,
    {
        Diagnostic::new(message).with_location(location.into()).with_error_code("E071")
    }

    pub fn llvm_error(file: &str, llvm_error: &str) -> Diagnostic {
        Diagnostic::new(format!("{file}: Internal llvm error: {:}", llvm_error)).with_error_code("E005")
    }

    pub fn missing_token<T>(expected_token: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Missing expected Token {expected_token}"))
            .with_location(location)
            .with_error_code("E006")
    }

    pub fn invalid_argument_count<T>(expected: usize, actual: usize, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        // Let's be extra fancy here 🕺
        fn message(value: usize) -> String {
            match value {
                1 => format!("{value} argument"),
                _ => format!("{value} arguments"),
            }
        }

        Diagnostic::new(format!(
            "this POU takes {expected} but {actual} {was_or_were} supplied",
            expected = message(expected),
            actual = message(actual),
            was_or_were = if actual == 1 { "was" } else { "were" }
        ))
        .with_error_code("E032")
        .with_location(location.into())
    }

    pub fn unknown_type<T>(type_name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Unknown type: {type_name:}")).with_error_code("E052").with_location(location)
    }

    pub fn unresolved_reference<T>(reference: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Could not resolve reference to {reference:}"))
            .with_error_code("E048")
            .with_location(location)
    }

    pub fn invalid_assignment<T>(right_type: &str, left_type: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Invalid assignment: cannot assign '{right_type}' to '{left_type}'"))
            .with_error_code("E037")
            .with_location(location)
    }

    pub fn invalid_polymorphic_assignment<T>(right_type: &str, left_type: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!(
            "Invalid assignment: '{left_type}' and '{right_type}' are not related and cannot be used polymorphically"
        ))
        .with_error_code("E125")
        .with_location(location)
    }

    pub fn invalid_interface_pou_assignment<T>(
        pou_name: &str,
        interface_name: &str,
        location: T,
    ) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!(
            "Invalid assignment: '{pou_name}' does not implement interface '{interface_name}'"
        ))
        .with_error_code("E126")
        .with_location(location)
    }

    pub fn invalid_interface_assignment<T>(source_iface: &str, target_iface: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!(
            "Invalid assignment: '{target_iface}' and '{source_iface}' are not related and cannot be used polymorphically"
        ))
        .with_error_code("E126")
        .with_location(location)
    }

    pub fn invalid_interface_binding<T>(
        expected: &str,
        received: &str,
        hint: Option<&str>,
        location: T,
    ) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        let message = format!("Type mismatch: expected type '{expected}' but received '{received}'");
        let message = match hint {
            Some(hint) => format!("{message}; {hint}"),
            None => message,
        };
        Diagnostic::new(message).with_error_code("E126").with_location(location)
    }

    pub fn interface_binding_note<T>(binding: &str, expected: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("{binding} and needs a variable of type '{expected}'"))
            .with_error_code("E159")
            .with_location(location)
    }

    pub fn invalid_direct_interface_call<T>(location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new("Interfaces cannot be called directly")
            .with_error_code("E129")
            .with_location(location)
    }

    pub fn invalid_interface_comparison<T>(left: &str, right: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!(
            "Invalid comparison: '{left}' cannot be compared with '{right}'; an interface can only be compared with an interface of the same type or with 0"
        ))
        .with_error_code("E167")
        .with_location(location)
    }

    pub fn invalid_interface_comparison_operator<T>(operator: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!(
            "Invalid comparison: operator `{operator}` is not defined for interfaces; use `=` or `<>`"
        ))
        .with_error_code("E167")
        .with_location(location)
    }

    pub fn cannot_generate_initializer<T>(variable_name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Self::new(format!(
            "Cannot generate literal initializer for '{variable_name}': Value cannot be derived"
        ))
        .with_error_code("E041")
        .with_location(location)
    }

    pub fn cannot_generate_call_statement(operator: &AstNode) -> Diagnostic {
        //TODO: We could probably get a better slice here
        Diagnostic::codegen_error(format!("cannot generate call statement for {:?}", operator), operator)
    }

    pub fn cannot_generate_from_empty_literal<T>(type_name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::codegen_error(
            format!("Cannot generate {type_name} from empty literal").as_str(),
            location,
        )
    }

    pub fn const_pragma_is_not_allowed<T>(location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new("Pragma {constant} is not allowed in POU declarations")
            .with_location(location)
            .with_error_code("E105")
    }
}

// CFC related diagnostics
impl Diagnostic {
    pub fn unnamed_control<T>(location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new("Unnamed control").with_error_code("E087").with_location(location)
    }

    pub fn unsupported_cfc_expression<T>(expression: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Unsupported CFC expression: `{expression}`"))
            .with_error_code("E083")
            .with_location(location)
    }

    pub fn unconnected_element<T>(name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Element `{name}` is unconnected and will be ignored"))
            .with_error_code("E084")
            .with_location(location)
    }

    pub fn disconnected_return<T>(location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new("Return element is not connected to a condition")
            .with_error_code("E085")
            .with_location(location)
    }

    pub fn duplicate_connector<T>(label: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Connector `{label}` is already defined"))
            .with_error_code("E081")
            .with_location(location)
    }

    pub fn dangling_continuation<T>(label: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Continuation `{label}` has no matching connector"))
            .with_error_code("E082")
            .with_location(location)
    }

    pub fn open_connector<T>(label: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Connector `{label}` has no incoming connection"))
            .with_error_code("E086")
            .with_location(location)
    }

    pub fn undefined_jump_target<T>(label: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Jump refers to undefined label `{label}`"))
            .with_error_code("E142")
            .with_location(location)
    }

    pub fn unused_label<T>(label: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Label `{label}` is not referenced by any jump"))
            .with_error_code("E143")
            .with_location(location)
    }

    pub fn duplicate_label<T>(label: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Label `{label}` is already defined"))
            .with_error_code("E144")
            .with_location(location)
    }

    pub fn unknown_block_type<T>(name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Block `{name}` refers to an undeclared POU"))
            .with_error_code("E146")
            .with_location(location)
    }

    pub fn undeclared_block_output<T>(output: &str, name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Output `{output}` is not declared by `{name}`"))
            .with_error_code("E147")
            .with_location(location)
    }

    pub fn unconnected_en<T>(name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Block `{name}` has an unconnected EN pin"))
            .with_error_code("E152")
            .with_location(location)
    }

    pub fn eno_cycle<T>(name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("EN pin of block `{name}` resolves through an ENO cycle"))
            .with_error_code("E153")
            .with_location(location)
    }

    pub fn negated_reference_assignment<T>(name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Reference assignment to `{name}` cannot be negated"))
            .with_error_code("E154")
            .with_location(location)
    }

    pub fn duplicate_return_pin<T>(name: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!("Block `{name}` has more than one return pin"))
            .with_error_code("E155")
            .with_location(location)
    }

    pub fn disconnected_jump<T>(location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new("Jump element is not connected to a condition and can never be taken")
            .with_error_code("E145")
            .with_location(location)
    }

    pub fn unresolved_generic_output<T>(block: &str, location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(format!(
            "Cannot determine a type for generic block `{block}`: no input decides its type"
        ))
        .with_error_code("E149")
        .with_location(location)
    }

    pub fn invalid_execution_order<T>(location: T) -> Diagnostic
    where
        T: Into<SourceLocation>,
    {
        Diagnostic::new(
            "Element has an execution order of 0, which is invalid; execution orders start at 1, the project may be corrupted",
        )
        .with_error_code("E158")
        .with_location(location)
    }
}

#[cfg(test)]
mod tests {
    use codespan_reporting::files::{Location, SimpleFile};

    use plc_source::source_location::CodeSpan;

    use crate::{diagnostics::Severity, reporter::clang::ClangFormatDiagnosticReporter};

    #[test]
    fn test_build_diagnostic_msg() {
        let reporter = ClangFormatDiagnosticReporter::default();
        let file = SimpleFile::new("test.st".to_string(), "source".to_string());
        let start = Location { line_number: 4, column_number: 1 };
        let end = Location { line_number: 4, column_number: 4 };
        let res = reporter.build_diagnostic_msg(
            Some(&file),
            Some(&start),
            Some(&end),
            &CodeSpan::None,
            "E001",
            &Severity::Error,
            "This is an error",
        );

        assert_eq!(res, "test.st:4:1:{4:1-4:4}: error[E001]: This is an error");
    }

    #[test]
    fn test_build_diagnostic_msg_equal_start_end() {
        let reporter = ClangFormatDiagnosticReporter::default();
        let file = SimpleFile::new("test.st".to_string(), "source".to_string());
        let start = Location { line_number: 4, column_number: 1 };
        let end = Location { line_number: 4, column_number: 1 };
        let res = reporter.build_diagnostic_msg(
            Some(&file),
            Some(&start),
            Some(&end),
            &CodeSpan::None,
            "E001",
            &Severity::Error,
            "This is an error",
        );

        assert_eq!(res, "test.st:4:1: error[E001]: This is an error");
    }

    #[test]
    fn test_build_diagnostic_msg_no_location() {
        let reporter = ClangFormatDiagnosticReporter::default();
        let file = SimpleFile::new("test.st".to_string(), "source".to_string());
        let res = reporter.build_diagnostic_msg(
            Some(&file),
            None,
            None,
            &CodeSpan::None,
            "E001",
            &Severity::Error,
            "This is an error",
        );

        assert_eq!(res, "test.st: error[E001]: This is an error");
    }

    #[test]
    fn test_build_diagnostic_msg_no_file() {
        let reporter = ClangFormatDiagnosticReporter::default();
        let start = Location { line_number: 4, column_number: 1 };
        let end = Location { line_number: 4, column_number: 4 };
        let res = reporter.build_diagnostic_msg(
            None,
            Some(&start),
            Some(&end),
            &CodeSpan::None,
            "E001",
            &Severity::Error,
            "This is an error",
        );

        assert_eq!(res, "error[E001]: This is an error");
    }

    #[test]
    fn test_build_diagnostic_msg_no_file_no_location() {
        let reporter = ClangFormatDiagnosticReporter::default();
        let res = reporter.build_diagnostic_msg(
            None,
            None,
            None,
            &CodeSpan::None,
            "E001",
            &Severity::Error,
            "This is an error",
        );

        assert_eq!(res, "error[E001]: This is an error");
    }
}
