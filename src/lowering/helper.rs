use std::path::{Path, PathBuf};

use crate::index::{Index, VariableIndexEntry};
use plc_ast::{
    ast::{
        Assignment, AstFactory, AstId, AstNode, AstStatement, BinaryExpression, CompilationUnit,
        DataTypeDeclaration, DirectAccess, Implementation, LinkageType, MultipliedStatement, Pou, PouType,
        ReferenceAccess, ReferenceExpr, UnaryExpression, Variable, VariableBlock,
    },
    literals::{Array, AstLiteral},
    provider::IdProvider,
};
use plc_source::source_location::SourceLocation;

/// Creates a new AstNode with the same content but with an internal location.
/// This is used for generated code that should skip source-location-based validation.
fn with_internal_location(node: &AstNode, id_provider: &mut IdProvider) -> AstNode {
    let mut new_node = node.clone();
    new_node.location = SourceLocation::internal();
    new_node.id = id_provider.next_id();
    new_node
}

pub fn create_member_reference_with_location(
    ident: &str,
    mut id_provider: IdProvider,
    base: Option<AstNode>,
    location: SourceLocation,
) -> AstNode {
    AstFactory::create_member_reference(
        AstFactory::create_identifier(ident, location, id_provider.next_id()),
        base,
        id_provider.next_id(),
    )
}

pub fn create_member_reference(ident: &str, id_provider: IdProvider, base: Option<AstNode>) -> AstNode {
    create_member_reference_with_location(ident, id_provider, base, SourceLocation::internal())
}

/// Takes some expression such as `bar := (baz := (qux := ADR(val)), baz2 := (qux := ADR(val)))` returning all final
/// assignment paths such as [`bar.baz.qux := ADR(val)`, `bar.baz2.qux := ADR(val)`].
pub fn create_assignment_paths(node: &AstNode, id_provider: IdProvider) -> Vec<Vec<AstNode>> {
    match node.get_stmt() {
        AstStatement::Assignment(Assignment { left, right }) => {
            let mut result = create_assignment_paths(right, id_provider.clone());
            for inner in result.iter_mut() {
                inner.insert(0, left.as_ref().clone());
            }
            result
        }
        AstStatement::ExpressionList(nodes) => {
            let mut result = vec![];
            for node in nodes {
                let inner = create_assignment_paths(node, id_provider.clone());
                result.extend(inner);
            }
            result
        }
        AstStatement::ParenExpression(node) => create_assignment_paths(node, id_provider),
        _ => vec![vec![node.clone()]],
    }
}

/// Checks if the given node is a `REF(...)` call and returns the argument if so.
/// This is used to detect reference assignments that should use `REF=` syntax.
pub fn extract_ref_call_argument(node: &AstNode) -> Option<&AstNode> {
    if let AstStatement::CallStatement(call) = node.get_stmt_peeled() {
        // Check if the operator is a reference to "REF"
        if let Some(name) = call.operator.get_flat_reference_name() {
            if name == "REF" {
                // Return the first parameter (the argument to REF)
                if let Some(params) = &call.parameters {
                    let param = match params.get_stmt_peeled() {
                        AstStatement::ExpressionList(list) => list.first().unwrap_or(params.as_ref()),
                        _ => params.as_ref(),
                    };
                    let actual_param = match param.get_stmt_peeled() {
                        AstStatement::Assignment(data) | AstStatement::OutputAssignment(data) => {
                            data.right.as_ref()
                        }
                        _ => param,
                    };
                    return Some(actual_param);
                }
            }
        }
    }
    None
}

/// Takes some expression such as `foo : FooStruct := (bar := (baz := (qux := ADR(val)), baz2 := (qux := ADR(val))));`
/// and returns assignments of form [`foo.bar.baz.qux := ADR(val)`, `foo.bar.baz2.qux := ADR(val)`].
///
/// For REF() calls on the RHS (e.g., `foo := REF(bar)`), this generates `REF=` assignments instead,
/// so `foo REF= bar` which properly sets up reference semantics.
pub fn create_assignments_from_initializer(
    var_ident: &str,
    self_ident: Option<&str>,
    rhs: &Option<AstNode>,
    id_provider: IdProvider,
) -> Vec<AstNode> {
    create_assignments_from_initializer_with_index(var_ident, self_ident, rhs, id_provider, None, None)
}

pub fn create_assignments_from_initializer_with_index(
    var_ident: &str,
    self_ident: Option<&str>,
    rhs: &Option<AstNode>,
    mut id_provider: IdProvider,
    index: Option<&Index>,
    current_pou: Option<&str>,
) -> Vec<AstNode> {
    let Some(initializer) = rhs else {
        return Vec::new();
    };

    let mut result = vec![];
    for mut path in create_assignment_paths(initializer, id_provider.clone()) {
        path.insert(0, create_member_reference(var_ident, id_provider.clone(), None));
        if self_ident.is_some() {
            path.insert(0, create_member_reference("self", id_provider.clone(), None));
        }

        let right_node = path.pop().expect("must have at least one node in the path");
        let mut left = path.pop().expect("must have at least one node in the path");

        for node in path.into_iter().rev() {
            insert_base_node(&mut left, node);
        }

        let right_node = maybe_qualify_rhs(&right_node, index, self_ident, current_pou, id_provider.clone());

        // Check if the RHS is a REF() call - if so, use REF= assignment
        let assignment = if let Some(ref_arg) = extract_ref_call_argument(&right_node) {
            // Use internal location for the RHS to avoid validation issues on generated code
            let ref_arg_internal = with_internal_location(ref_arg, &mut id_provider);
            AstFactory::create_ref_assignment(left, ref_arg_internal, id_provider.next_id())
        } else {
            AstFactory::create_assignment(left, right_node, id_provider.next_id())
        };

        result.push(assignment);
    }

    result
}

/// Inserts a new base node into the member reference chain. For example a call such as `insert_base_node("b.c", a")`
/// will yield `a.b.c`.
pub fn insert_base_node(member: &mut AstNode, new_base: AstNode) {
    match &mut member.stmt {
        AstStatement::ReferenceExpr(ReferenceExpr { base, .. }) => match base {
            Some(inner) => insert_base_node(inner, new_base),
            None => {
                // We hit the end of the chain, simply replace the base (which must be None) with the new one
                base.replace(Box::new(new_base));
            }
        },

        _ => unreachable!("invalid function call, expected a member reference"),
    }
}

pub fn create_ref_assignment(
    lhs_ident: &str,
    base_ident: Option<&str>,
    rhs: &AstNode,
    id_provider: IdProvider,
) -> AstNode {
    create_ref_assignment_with_index(lhs_ident, base_ident, rhs, id_provider, None, None)
}

pub fn create_ref_assignment_with_index(
    lhs_ident: &str,
    base_ident: Option<&str>,
    rhs: &AstNode,
    mut id_provider: IdProvider,
    index: Option<&Index>,
    current_pou: Option<&str>,
) -> AstNode {
    let lhs = create_member_reference(
        lhs_ident,
        id_provider.clone(),
        base_ident.map(|id| create_member_reference(id, id_provider.clone(), None)),
    );

    // Process the RHS to qualify local variable references with base_ident
    let processed_rhs = maybe_qualify_rhs(rhs, index, base_ident, current_pou, id_provider.clone());

    AstFactory::create_ref_assignment(lhs, processed_rhs, id_provider.next_id())
}

pub fn create_assignment(
    lhs_ident: &str,
    base_ident: Option<&str>,
    rhs: &AstNode,
    id_provider: IdProvider,
) -> AstNode {
    create_assignment_with_index(lhs_ident, base_ident, rhs, id_provider, None, None)
}

pub fn create_assignment_with_index(
    lhs_ident: &str,
    base_ident: Option<&str>,
    rhs: &AstNode,
    mut id_provider: IdProvider,
    index: Option<&Index>,
    current_pou: Option<&str>,
) -> AstNode {
    let lhs = create_member_reference(
        lhs_ident,
        id_provider.clone(),
        base_ident.map(|id| create_member_reference(id, id_provider.clone(), None)),
    );

    // Process the RHS to qualify local variable references with base_ident
    let processed_rhs = maybe_qualify_rhs(rhs, index, base_ident, current_pou, id_provider.clone());

    AstFactory::create_assignment(lhs, processed_rhs, id_provider.next_id())
}

/// Walks through an AST expression and qualifies any unqualified member references
/// that resolve to instance variables of the given POU with the base identifier (typically "self").
fn qualify_local_references(
    node: &AstNode,
    base_ident: &str,
    pou_name: &str,
    index: &Index,
    mut id_provider: IdProvider,
) -> AstNode {
    // `THIS^` is the constructed instance
    if node.is_this_deref() {
        return create_member_reference_with_location(base_ident, id_provider, None, node.get_location());
    }

    match node.get_stmt() {
        // Handle CallStatement: `REF(i)` where i needs qualification, `get()` where get is a method
        AstStatement::CallStatement(call) => {
            let qualified_operator =
                qualify_call_operator(&call.operator, base_ident, pou_name, index, id_provider.clone());
            let qualified_params = call.parameters.as_ref().map(|params| {
                Box::new(qualify_local_references(params, base_ident, pou_name, index, id_provider.clone()))
            });

            AstNode::new(
                AstStatement::CallStatement(plc_ast::ast::CallStatement {
                    operator: Box::new(qualified_operator),
                    parameters: qualified_params,
                }),
                id_provider.next_id(),
                node.get_location(),
            )
        }

        // `SUPER^` is the instance of the base class inside the constructed instance
        AstStatement::Super(Some(_)) => {
            let Some(base_class) = index.find_pou(pou_name).and_then(|pou| pou.get_super_class()) else {
                return node.clone();
            };
            create_member_reference_with_location(
                &format!("__{base_class}"),
                id_provider.clone(),
                Some(create_member_reference(base_ident, id_provider.clone(), None)),
                node.get_location(),
            )
        }

        // Handle Identifier: check if it's an unqualified reference to a local variable
        AstStatement::Identifier(_) => {
            if let Some(var_name) = node.get_flat_reference_name() {
                // Check if this resolves to a local variable in the current POU
                if let Some(variable) = index.find_variable(Some(pou_name), &[var_name]) {
                    if is_instance_member(variable) {
                        // Qualify it with the base identifier
                        let qualified_base = create_member_reference(base_ident, id_provider.clone(), None);
                        return create_member_reference_with_location(
                            var_name,
                            id_provider.clone(),
                            Some(qualified_base),
                            node.get_location(),
                        );
                    }
                }
            }
            node.clone()
        }

        // Handle unqualified ReferenceExpr: check if it's a reference to a local variable
        AstStatement::ReferenceExpr(ReferenceExpr { access, base: None }) => {
            if let Some(var_name) = node.get_flat_reference_name() {
                // Check if this resolves to a local variable in the current POU
                if let Some(variable) = index.find_variable(Some(pou_name), &[var_name]) {
                    if is_instance_member(variable) {
                        // Qualify it with the base identifier
                        let qualified_base = create_member_reference(base_ident, id_provider.clone(), None);
                        return AstNode::new(
                            AstStatement::ReferenceExpr(ReferenceExpr {
                                access: access.clone(),
                                base: Some(Box::new(qualified_base)),
                            }),
                            id_provider.next_id(),
                            node.get_location(),
                        );
                    }
                }
            }
            node.clone()
        }

        // A member of the base identifier is already qualified
        AstStatement::ReferenceExpr(ReferenceExpr {
            access: ReferenceAccess::Member(_),
            base: Some(base),
        }) if is_unqualified_reference_to(base, base_ident) => node.clone(),

        // The base of a typed cast such as `DINT#x` names a type
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Cast(_), .. }) => node.clone(),

        // Handle qualified ReferenceExpr: `a.b`, `a[i]`, `a^` start at `a`, and `a[i]` also reads `i`
        AstStatement::ReferenceExpr(ReferenceExpr { access, base: Some(base) }) => {
            let qualified_base =
                qualify_local_references(base, base_ident, pou_name, index, id_provider.clone());
            let qualified_access = match access {
                ReferenceAccess::Index(subscript) => ReferenceAccess::Index(Box::new(
                    qualify_local_references(subscript, base_ident, pou_name, index, id_provider.clone()),
                )),
                // `a.%Xi` reads `i`
                ReferenceAccess::Member(member)
                    if matches!(member.get_stmt(), AstStatement::DirectAccess(_)) =>
                {
                    ReferenceAccess::Member(Box::new(qualify_local_references(
                        member,
                        base_ident,
                        pou_name,
                        index,
                        id_provider.clone(),
                    )))
                }
                _ => access.clone(),
            };
            AstNode::new(
                AstStatement::ReferenceExpr(ReferenceExpr {
                    access: qualified_access,
                    base: Some(Box::new(qualified_base)),
                }),
                node.get_id(),
                node.get_location(),
            )
        }

        // Handle array literals: qualify the elements
        AstStatement::Literal(AstLiteral::Array(Array { elements: Some(elements) })) => {
            let qualified_elements =
                qualify_local_references(elements, base_ident, pou_name, index, id_provider.clone());
            AstFactory::create_literal(
                AstLiteral::new_array(Some(Box::new(qualified_elements))),
                node.get_location(),
                node.get_id(),
            )
        }

        // Handle bit access: `%Xi` where i needs qualification
        AstStatement::DirectAccess(DirectAccess { access, index: bit_index }) => {
            let qualified_index =
                qualify_local_references(bit_index, base_ident, pou_name, index, id_provider.clone());
            AstFactory::create_direct_access(*access, qualified_index, node.get_id(), node.get_location())
        }

        // Handle MultipliedStatement: `3(x)` where x needs qualification
        AstStatement::MultipliedStatement(MultipliedStatement { multiplier, element }) => {
            let qualified_element =
                qualify_local_references(element, base_ident, pou_name, index, id_provider.clone());
            AstFactory::create_multiplied_statement(
                *multiplier,
                qualified_element,
                node.get_location(),
                node.get_id(),
            )
        }

        // Handle operators: qualify the operands
        AstStatement::BinaryExpression(BinaryExpression { operator, left, right }) => {
            let qualified_left =
                qualify_local_references(left, base_ident, pou_name, index, id_provider.clone());
            let qualified_right =
                qualify_local_references(right, base_ident, pou_name, index, id_provider.clone());
            AstFactory::create_binary_expression(qualified_left, *operator, qualified_right, node.get_id())
        }
        AstStatement::UnaryExpression(UnaryExpression { operator, value }) => {
            let qualified_value =
                qualify_local_references(value, base_ident, pou_name, index, id_provider.clone());
            AstFactory::create_unary_expression(
                *operator,
                qualified_value,
                node.get_location(),
                node.get_id(),
            )
        }

        // Handle Assignment: `field := x` inside a struct literal and `param := x` or `param => x`
        // in a call name the field or the parameter on the left, only the right side needs
        // qualification
        AstStatement::Assignment(Assignment { left, right }) => {
            let qualified_right =
                qualify_local_references(right, base_ident, pou_name, index, id_provider.clone());
            AstFactory::create_assignment(left.as_ref().clone(), qualified_right, node.get_id())
        }
        AstStatement::OutputAssignment(Assignment { left, right }) => {
            let qualified_right =
                qualify_local_references(right, base_ident, pou_name, index, id_provider.clone());
            AstFactory::create_output_assignment(left.as_ref().clone(), qualified_right, node.get_id())
        }

        // Handle ExpressionList: qualify each element
        AstStatement::ExpressionList(nodes) => {
            let qualified_nodes = nodes
                .iter()
                .map(|n| qualify_local_references(n, base_ident, pou_name, index, id_provider.clone()))
                .collect();
            AstNode::new(
                AstStatement::ExpressionList(qualified_nodes),
                id_provider.next_id(),
                node.get_location(),
            )
        }

        // For other statements, recurse if they contain sub-expressions
        AstStatement::ParenExpression(inner) => {
            let qualified_inner =
                qualify_local_references(inner, base_ident, pou_name, index, id_provider.clone());
            AstNode::new(
                AstStatement::ParenExpression(Box::new(qualified_inner)),
                id_provider.next_id(),
                node.get_location(),
            )
        }

        // For other statement types, return as-is
        _ => node.clone(),
    }
}

/// Qualifies the operator of a call. A method of the POU (`get()`) and a call that starts at a
/// variable of the POU (`inst.get()`, `inst()`) need the base identifier. A function, and the
/// repeat count of `(N)(x)`, stay as they are.
fn qualify_call_operator(
    operator: &AstNode,
    base_ident: &str,
    pou_name: &str,
    index: &Index,
    mut id_provider: IdProvider,
) -> AstNode {
    let AstStatement::ReferenceExpr(ReferenceExpr { access, base }) = operator.get_stmt() else {
        return operator.clone();
    };

    let is_own_method = base.is_none()
        && operator.get_flat_reference_name().is_some_and(|name| index.find_method(pou_name, name).is_some());
    if !is_own_method {
        return qualify_local_references(operator, base_ident, pou_name, index, id_provider);
    }

    let qualified_base = create_member_reference(base_ident, id_provider.clone(), None);
    AstNode::new(
        AstStatement::ReferenceExpr(ReferenceExpr {
            access: access.clone(),
            base: Some(Box::new(qualified_base)),
        }),
        id_provider.next_id(),
        operator.get_location(),
    )
}

/// Returns `true` if the node is the bare name `name`, without a base.
fn is_unqualified_reference_to(node: &AstNode, name: &str) -> bool {
    let is_unqualified = match node.get_stmt() {
        AstStatement::Identifier(_) => true,
        AstStatement::ReferenceExpr(ReferenceExpr { access: ReferenceAccess::Member(_), base }) => {
            base.is_none()
        }
        _ => false,
    };
    is_unqualified && node.get_flat_reference_name().is_some_and(|it| it.eq_ignore_ascii_case(name))
}

/// Returns `true` if the variable is stored in the instance of its POU, which a constructor
/// reaches through its base identifier. Temporaries live on the stack, and a `VAR_IN_OUT` is not
/// bound before the first call.
fn is_instance_member(variable: &VariableIndexEntry) -> bool {
    variable.is_local() || variable.is_input() || variable.is_output()
}

fn maybe_qualify_rhs(
    rhs: &AstNode,
    index: Option<&Index>,
    base_ident: Option<&str>,
    current_pou: Option<&str>,
    id_provider: IdProvider,
) -> AstNode {
    match (index, base_ident, current_pou) {
        (Some(idx), Some(base), Some(pou)) => qualify_local_references(rhs, base, pou, idx, id_provider),
        _ => rhs.to_owned(),
    }
}

pub fn create_call_statement(
    operator: &str,
    member: &str,
    base: Option<&str>,
    mut id_provider: IdProvider,
    location: &SourceLocation,
) -> AstNode {
    let op = create_member_reference(operator, id_provider.clone(), None);
    let param = create_member_reference(
        member,
        id_provider.clone(),
        base.map(|it| create_member_reference(it, id_provider.clone(), None)),
    );
    AstFactory::create_call_statement(op, Some(param), id_provider.next_id(), location.clone())
}

pub fn new_constructor(
    base_name: &str,
    linkage: LinkageType,
    pou_type: PouType,
    statements: Vec<AstNode>,
    id_provider: IdProvider,
) -> (Pou, Implementation) {
    new_type_function(&format!("{base_name}__ctor"), base_name, linkage, pou_type, statements, id_provider)
}

pub fn new_destructor(
    base_name: &str,
    linkage: LinkageType,
    statements: Vec<AstNode>,
    id_provider: IdProvider,
) -> (Pou, Implementation) {
    new_type_function(
        &format!("{base_name}__dtor"),
        base_name,
        linkage,
        PouType::Exit,
        statements,
        id_provider,
    )
}

/// Creates a function with the instance of `base_name` as its `self` parameter
fn new_type_function(
    name: &str,
    base_name: &str,
    linkage: LinkageType,
    pou_type: PouType,
    statements: Vec<AstNode>,
    mut id_provider: IdProvider,
) -> (Pou, Implementation) {
    // Create a VAR_IN_OUT block with self as parameter
    let self_block = VariableBlock::default()
        .with_block_type(plc_ast::ast::VariableBlockType::InOut)
        .with_variables(vec![new_variable("self", base_name)]);
    let pou = new_pou(
        name,
        id_provider.next_id(),
        vec![self_block],
        pou_type.clone(),
        linkage,
        &SourceLocation::internal(),
    );
    let implementation = new_implementation(name, statements, pou_type, linkage, SourceLocation::internal());
    (pou, implementation)
}

pub fn new_unit_constructor(
    unit_name: &str,
    statements: Vec<AstNode>,
    id_provider: IdProvider,
) -> (Pou, Implementation) {
    new_unit_function(&format!("__unit_{unit_name}__ctor"), PouType::ProjectInit, statements, id_provider)
}

pub fn new_unit_destructor(
    unit_name: &str,
    statements: Vec<AstNode>,
    id_provider: IdProvider,
) -> (Pou, Implementation) {
    new_unit_function(&format!("__unit_{unit_name}__dtor"), PouType::ProjectExit, statements, id_provider)
}

/// Creates a function without parameters that belongs to a unit
fn new_unit_function(
    name: &str,
    pou_type: PouType,
    statements: Vec<AstNode>,
    mut id_provider: IdProvider,
) -> (Pou, Implementation) {
    let pou = new_pou(
        name,
        id_provider.next_id(),
        vec![],
        pou_type.clone(),
        LinkageType::Internal,
        &SourceLocation::internal(),
    );
    let implementation =
        new_implementation(name, statements, pou_type, LinkageType::Internal, SourceLocation::internal());
    (pou, implementation)
}

pub fn new_variable(name: &str, data_type_name: &str) -> Variable {
    Variable {
        name: name.into(),
        data_type_declaration: DataTypeDeclaration::Reference {
            referenced_type: data_type_name.into(),
            location: SourceLocation::internal(),
        },
        initializer: None,
        address: None,
        location: SourceLocation::internal(),
    }
}

pub fn new_pou(
    name: &str,
    id: AstId,
    variable_blocks: Vec<VariableBlock>,
    kind: PouType,
    linkage: LinkageType,
    location: &SourceLocation,
) -> Pou {
    Pou {
        name: name.into(),
        id,
        variable_blocks,
        kind,
        return_type: None,
        location: location.clone(),
        name_location: location.to_owned(),
        poly_mode: None,
        generics: vec![],
        linkage,
        super_class: None,
        interfaces: vec![],
        properties: vec![],
        is_const: false,
    }
}

pub fn new_implementation(
    name: &str,
    statements: Vec<AstNode>,
    pou_type: PouType,
    linkage: LinkageType,
    location: SourceLocation,
) -> Implementation {
    Implementation {
        name: name.into(),
        type_name: name.into(),
        linkage,
        pou_type,
        statements,
        location: location.clone(),
        name_location: location.clone(),
        end_location: location,
        overriding: false,
        generic: false,
        access: None,
    }
}

/// Returns a unit identifier suitable for embedding in synthesized symbols
/// (currently the `__unit_<name>__ctor` per-unit constructor; see
/// `new_unit_constructor`).
///
/// The name is built as `<sanitized basename>_<siphash-suffix>` where the
/// SipHash-1-3 suffix is derived from the **full path** of the source file.
/// This keeps the human-readable basename in the symbol (useful in linker
/// errors and stack traces) while guaranteeing that two source files sharing
/// a basename across different directories — e.g. `a/globals.st` and
/// `b/globals.st` — mint distinct names instead of colliding at link time.
/// See #1723. SipHash with a fixed zero key is deterministic and stable
/// across runs/platforms; cryptographic strength isn't required here.
///
/// The mangled name only flows into internal symbols. `PouType::ProjectInit`
/// POUs are filtered out of the generated C header (see
/// `compiler/plc_header_generator/src/header_generator/header_generator_c.rs`),
/// so the new shape has no effect on the user-facing C interface.
pub fn get_unit_name(unit: &CompilationUnit) -> String {
    let path: PathBuf = (&unit.file).into();
    let basename = path.file_name().map(|it| it.to_string_lossy().into_owned()).unwrap_or_default();
    let basename_slug = sanitize_to_identifier(&basename);
    // Hash the full path. The whole path is needed for uniqueness — any
    // shorter key (basename, parent/basename, ...) collides for ordinary
    // hierarchies (e.g. `b/global.st` vs `a/b/global.st`). Absolute paths
    // are unique on any single host, and the linker only cares about
    // uniqueness within a single compilation; differences across build
    // environments (CI vs developer machine) are masked in test snapshots
    // by the `__unit_..._<hex>__ctor` filter in
    // `__plc_add_common_snapshot_filters`.
    let suffix = path_hash_suffix(&path);
    format!("{basename_slug}_{suffix}")
}

/// Replaces every character that isn't a C-identifier byte (`[A-Za-z0-9_]`)
/// with `_`, so the resulting string is safe to embed in a synthesized symbol.
fn sanitize_to_identifier(raw: &str) -> String {
    raw.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

/// Returns 8 lowercase-hex characters (32 bits) from the digest of `path`, see
/// `plc_util::path::path_digest`. Used by [`get_unit_name`] to disambiguate
/// per-source-file constructor symbols when two units share a basename.
///
/// 32 bits of suffix space is plenty for typical PLC projects: the
/// birthday-paradox 50%-collision threshold is ~65 k files, and a collision
/// would manifest as the same loud "duplicate symbol" linker error this fix
/// is closing — not a silent miscompile — so the worst-case failure mode is
/// graceful. We take the high 32 bits of the digest for the suffix.
fn path_hash_suffix(path: &Path) -> String {
    let truncated = (plc_util::path::path_digest(path) >> 32) as u32;
    format!("{truncated:08x}")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{path_hash_suffix, sanitize_to_identifier};
    use insta::assert_snapshot;

    fn render_table<I, F>(cases: I, f: F) -> String
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
        F: Fn(&str) -> String,
    {
        cases
            .into_iter()
            .map(|c| {
                let input = c.as_ref();
                format!("{input:>22} -> {}", f(input))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn sanitize_to_identifier_examples() {
        let table = render_table(
            [
                "globals_st",
                "MyFile_42",
                "__internal__",
                "globals.st",
                "a/b.st",
                "a\\b.st",
                "foo*bar",
                "file with spaces.st",
            ],
            sanitize_to_identifier,
        );
        assert_snapshot!(table, @r"
                 globals_st -> globals_st
                  MyFile_42 -> MyFile_42
               __internal__ -> __internal__
                 globals.st -> globals_st
                     a/b.st -> a_b_st
                     a\b.st -> a_b_st
                    foo*bar -> foo_bar
        file with spaces.st -> file_with_spaces_st
        ");
    }

    #[test]
    fn path_hash_suffix_is_deterministic() {
        // Same input must yield the same suffix on every call so re-compiling
        // the same project produces stable symbol names across runs.
        let first = path_hash_suffix(Path::new("a/globals.st"));
        let second = path_hash_suffix(Path::new("a/globals.st"));
        assert_eq!(first, second);
    }

    #[test]
    fn path_hash_suffix_examples() {
        // The table demonstrates three properties at once: outputs are
        // deterministic (same input always renders to the same suffix),
        // path-sensitive (`a/globals.st` and `b/globals.st` differ — this is
        // the #1723 regression), and uniformly 8 lowercase hex chars.
        //
        // Note that any *prefix* of the path matters too: `a/globals.st`,
        // `a/a/globals.st` and `a/b/globals.st` are all distinct, which is
        // why `get_unit_name` must hash the whole path rather than just the
        // basename or a single parent component (the latter would collide
        // `b/globals.st` with `a/b/globals.st`).
        let table = render_table(
            [
                "a/globals.st",
                "b/globals.st",
                "a/a/globals.st",
                "a/b/globals.st",
                "__internal__",
                "anything",
                "",
            ],
            |it| path_hash_suffix(Path::new(it)),
        );
        assert_snapshot!(table, @r"
          a/globals.st -> 944ecddc
          b/globals.st -> 411895b6
        a/a/globals.st -> 631efcc1
        a/b/globals.st -> 20ee0f2e
          __internal__ -> bd9efc6f
              anything -> 63269c94
                       -> d1fba762
        ");
    }
}
