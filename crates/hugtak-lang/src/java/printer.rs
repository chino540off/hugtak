//! Deterministic structural output for the Java syntax tree.
//!
//! This is a diagnostic tree printer, not a Java source formatter. Opaque
//! source-backed regions are shown only when requested.

use std::fmt::Write as _;
use std::ops::ControlFlow;

use super::visitor::JavaVisitor;
use super::{
    walk_annotation, walk_annotation_argument, walk_annotation_expression, walk_annotation_member,
    walk_annotation_value, walk_assert_statement, walk_block_statement, walk_catch_clause,
    walk_class, walk_class_member, walk_constructor, walk_do_while_statement, walk_empty_statement,
    walk_enhanced_for_statement, walk_enum, walk_enum_constant, walk_expression_statement,
    walk_field, walk_for_statement, walk_if_statement, walk_instance_initializer_block,
    walk_interface, walk_interface_member, walk_java_type, walk_jump_statement,
    walk_labeled_statement, walk_lambda_parameter, walk_local_variable_declaration, walk_method,
    walk_module, walk_package, walk_parameter, walk_receiver_parameter, walk_record,
    walk_record_component, walk_return_statement, walk_statement, walk_static_initializer_block,
    walk_switch_case, walk_switch_expression, walk_switch_expression_case,
    walk_switch_expression_label, walk_switch_label, walk_switch_pattern, walk_switch_statement,
    walk_synchronized_statement, walk_throw_statement, walk_try_statement, walk_type_argument,
    walk_type_declaration, walk_type_header, walk_type_parameter, walk_variable_declarator,
    walk_while_statement, walk_yield_statement, Annotation, AnnotationArgument,
    AnnotationDeclaration, AnnotationMember, AnnotationValue, AssertStatement, BlockStatement,
    CatchClause, ClassDeclaration, ClassMember, CompilationUnit, ConstructorDeclaration,
    DoWhileStatement, EmptyStatement, EnhancedForStatement, EnumConstant, EnumDeclaration,
    ExpressionStatement, FieldDeclaration, ForStatement, IfStatement, ImportDeclaration,
    InstanceInitializerBlock, InterfaceDeclaration, InterfaceMember, JavaType, JumpStatement,
    LabeledStatement, LocalVariableDeclaration, MethodDeclaration, Modifier, ModuleDeclaration,
    ModuleDirective, PackageDeclaration, Parameter, ReceiverParameter, RecordComponent,
    RecordDeclaration, ReturnStatement, SourceSpan, Statement, StaticInitializerBlock, SwitchCase,
    SwitchLabel, SwitchStatement, SynchronizedStatement, ThrowStatement, TryStatement,
    TypeArgument, TypeDeclaration, TypeHeader, TypeParameter, VariableDeclarator, WhileStatement,
};

/// Options controlling optional details in structural AST output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JavaAstPrinterOptions {
    /// Include byte ranges for nodes that carry source spans.
    pub show_spans: bool,
    /// Include original source for opaque bodies, arguments, and defaults.
    pub show_source_fragments: bool,
}

/// Print a Java compilation unit as a deterministic, indented AST tree.
pub fn print_java_ast(unit: &CompilationUnit, options: JavaAstPrinterOptions) -> String {
    let mut printer = Printer {
        output: String::new(),
        depth: 0,
        source: &unit.source.text,
        options,
    };
    let _ = printer.visit_compilation_unit(unit);
    printer.output
}

struct Printer<'a> {
    output: String,
    depth: usize,
    source: &'a str,
    options: JavaAstPrinterOptions,
}

impl Printer<'_> {
    fn line(&mut self, label: &str, span: Option<SourceSpan>) {
        for _ in 0..self.depth {
            self.output.push_str("  ");
        }
        self.output.push_str(label);
        if self.options.show_spans {
            if let Some(span) = span {
                let _ = write!(self.output, " @{}..{}", span.start, span.end);
            }
        }
        self.output.push('\n');
    }

    fn open(&mut self, label: &str, span: Option<SourceSpan>) {
        self.line(label, span);
        self.depth += 1;
    }

    fn close(&mut self) {
        self.depth -= 1;
    }

    fn fragment(&self, span: Option<SourceSpan>) -> String {
        if !self.options.show_source_fragments {
            return String::new();
        }
        span.map(|value| format!(" source={:?}", value.as_str(self.source)))
            .unwrap_or_default()
    }

    fn annotations(&self, values: &[Annotation]) -> String {
        if values.is_empty() {
            String::new()
        } else {
            format!(
                " annotations=[{}]",
                values
                    .iter()
                    .map(|value| format!("@{}", value.name))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
    }

    fn modifiers(visibility: super::Visibility, modifiers: &[super::Modifier]) -> String {
        format!(" visibility={visibility:?} modifiers={modifiers:?}")
    }
}

impl JavaVisitor for Printer<'_> {
    type Break = ();

    fn visit_compilation_unit(&mut self, node: &CompilationUnit) -> ControlFlow<()> {
        self.open("CompilationUnit", None);
        self.line(&format!("SourceFile bytes={}", self.source.len()), None);
        if let Some(package) = &node.package {
            let _ = self.visit_package(package);
        }
        for import in &node.imports {
            let _ = self.visit_import(import);
        }
        if let Some(module) = &node.module {
            let _ = self.visit_module(module);
        }
        for ty in &node.types {
            let _ = self.visit_type_declaration(ty);
        }
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_package(&mut self, node: &PackageDeclaration) -> ControlFlow<()> {
        self.open(
            &format!(
                "Package {}{}",
                node.name,
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_package(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_import(&mut self, node: &ImportDeclaration) -> ControlFlow<()> {
        let kind = if node.is_static { "static " } else { "" };
        let wildcard = if node.is_wildcard { ".*" } else { "" };
        self.line(
            &format!("Import {kind}{}{wildcard}", node.name),
            Some(node.span),
        );
        ControlFlow::Continue(())
    }

    fn visit_module(&mut self, node: &ModuleDeclaration) -> ControlFlow<()> {
        self.open(
            &format!(
                "Module {} open={}{}",
                node.name,
                node.is_open,
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_module(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_module_directive(&mut self, node: &ModuleDirective) -> ControlFlow<()> {
        let (label, span) = match node {
            ModuleDirective::Requires {
                module,
                is_static,
                is_transitive,
                span,
            } => (
                format!("Requires {module} static={is_static} transitive={is_transitive}"),
                *span,
            ),
            ModuleDirective::Exports {
                package,
                targets,
                span,
            } => (format!("Exports {package} to={targets:?}"), *span),
            ModuleDirective::Opens {
                package,
                targets,
                span,
            } => (format!("Opens {package} to={targets:?}"), *span),
            ModuleDirective::Uses { service, span } => (format!("Uses {service}"), *span),
            ModuleDirective::Provides {
                service,
                implementations,
                span,
            } => (
                format!("Provides {service} with={implementations:?}"),
                *span,
            ),
        };
        self.line(&label, Some(span));
        ControlFlow::Continue(())
    }

    fn visit_type_declaration(&mut self, node: &TypeDeclaration) -> ControlFlow<()> {
        walk_type_declaration(self, node)
    }

    fn visit_class(&mut self, node: &ClassDeclaration) -> ControlFlow<()> {
        self.open(
            &format!(
                "Class {}{}{}",
                node.name,
                Self::modifiers(node.visibility, &node.modifiers),
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_class(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_interface(&mut self, node: &InterfaceDeclaration) -> ControlFlow<()> {
        self.open(
            &format!("Interface {}", node.header.name),
            Some(node.header.span),
        );
        let _ = walk_interface(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_enum(&mut self, node: &EnumDeclaration) -> ControlFlow<()> {
        self.open(
            &format!("Enum {}", node.header.name),
            Some(node.header.span),
        );
        let _ = walk_enum(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_record(&mut self, node: &RecordDeclaration) -> ControlFlow<()> {
        self.open(
            &format!("Record {}", node.header.name),
            Some(node.header.span),
        );
        let _ = walk_record(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_annotation_declaration(&mut self, node: &AnnotationDeclaration) -> ControlFlow<()> {
        self.open(
            &format!("AnnotationInterface {}", node.header.name),
            Some(node.header.span),
        );
        for annotation in &node.header.annotations {
            let _ = self.visit_annotation(annotation);
        }
        for member in &node.members {
            let _ = self.visit_annotation_member(member);
        }
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_class_member(&mut self, node: &ClassMember) -> ControlFlow<()> {
        walk_class_member(self, node)
    }

    fn visit_interface_member(&mut self, node: &InterfaceMember) -> ControlFlow<()> {
        walk_interface_member(self, node)
    }

    fn visit_field(&mut self, node: &FieldDeclaration) -> ControlFlow<()> {
        self.open(
            &format!(
                "Field {} type={}{}{}",
                node.name,
                node.type_name,
                Self::modifiers(node.visibility, &node.modifiers),
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_field(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_method(&mut self, node: &MethodDeclaration) -> ControlFlow<()> {
        self.open(
            &format!(
                "Method {} return={}{}{}{}",
                node.name,
                node.return_type,
                Self::modifiers(node.visibility, &node.modifiers),
                self.annotations(&node.annotations),
                self.fragment(node.body)
            ),
            Some(node.span),
        );
        let _ = walk_method(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_constructor(&mut self, node: &ConstructorDeclaration) -> ControlFlow<()> {
        self.open(
            &format!(
                "Constructor {}{}{}{}",
                node.name,
                Self::modifiers(node.visibility, &node.modifiers),
                self.annotations(&node.annotations),
                self.fragment(node.body)
            ),
            Some(node.span),
        );
        let _ = walk_constructor(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_block_statement(&mut self, node: &BlockStatement) -> ControlFlow<()> {
        self.open("BlockStatement", Some(node.span));
        let _ = walk_block_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_switch_statement(&mut self, node: &SwitchStatement) -> ControlFlow<()> {
        self.open(
            &format!("SwitchStatement{}", self.fragment(Some(node.selector))),
            Some(node.span),
        );
        let _ = walk_switch_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_switch_case(&mut self, node: &SwitchCase) -> ControlFlow<()> {
        self.open("SwitchCase", Some(node.span));
        let _ = walk_switch_case(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_switch_label(&mut self, node: &SwitchLabel) -> ControlFlow<()> {
        self.line(
            &format!(
                "SwitchLabel default={} rule={}{}",
                node.is_default,
                node.is_rule,
                self.fragment(node.expression)
            ),
            Some(node.span),
        );
        walk_switch_label(self, node)
    }

    fn visit_synchronized_statement(&mut self, node: &SynchronizedStatement) -> ControlFlow<()> {
        self.open(
            &format!(
                "SynchronizedStatement{}",
                self.fragment(Some(node.expression))
            ),
            Some(node.span),
        );
        let _ = walk_synchronized_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_try_statement(&mut self, node: &TryStatement) -> ControlFlow<()> {
        let resources = node
            .resources
            .iter()
            .map(|resource| self.fragment(Some(*resource)))
            .collect::<Vec<_>>()
            .join(", ");
        self.open(
            &format!("TryStatement resources=[{resources}]"),
            Some(node.span),
        );
        let _ = walk_try_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_catch_clause(&mut self, node: &CatchClause) -> ControlFlow<()> {
        self.open(
            &format!("CatchClause{}", self.fragment(Some(node.parameter))),
            Some(node.span),
        );
        let _ = walk_catch_clause(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_return_statement(&mut self, node: &ReturnStatement) -> ControlFlow<()> {
        self.line(
            &format!("ReturnStatement{}", self.fragment(node.expression)),
            Some(node.span),
        );
        walk_return_statement(self, node)
    }

    fn visit_throw_statement(&mut self, node: &ThrowStatement) -> ControlFlow<()> {
        self.line(
            &format!("ThrowStatement{}", self.fragment(Some(node.expression))),
            Some(node.span),
        );
        walk_throw_statement(self, node)
    }

    fn visit_assert_statement(&mut self, node: &AssertStatement) -> ControlFlow<()> {
        self.line(
            &format!("AssertStatement{}", self.fragment(Some(node.expression))),
            Some(node.span),
        );
        walk_assert_statement(self, node)
    }

    fn visit_break_statement(&mut self, node: &JumpStatement) -> ControlFlow<()> {
        self.line(
            &format!("BreakStatement label={:?}", node.label),
            Some(node.span),
        );
        walk_jump_statement(self, node)
    }

    fn visit_continue_statement(&mut self, node: &JumpStatement) -> ControlFlow<()> {
        self.line(
            &format!("ContinueStatement label={:?}", node.label),
            Some(node.span),
        );
        walk_jump_statement(self, node)
    }

    fn visit_labeled_statement(&mut self, node: &LabeledStatement) -> ControlFlow<()> {
        self.open(&format!("LabeledStatement {}", node.label), Some(node.span));
        let _ = walk_labeled_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_for_statement(&mut self, node: &ForStatement) -> ControlFlow<()> {
        self.open(
            &format!(
                "ForStatement init={} condition={} update={}",
                node.initializer.is_some(),
                node.condition.is_some(),
                node.update.is_some()
            ),
            Some(node.span),
        );
        let _ = walk_for_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_enhanced_for_statement(&mut self, node: &EnhancedForStatement) -> ControlFlow<()> {
        self.open(
            &format!(
                "EnhancedForStatement variable={} iterable={}",
                self.fragment(Some(node.variable)),
                self.fragment(Some(node.iterable))
            ),
            Some(node.span),
        );
        let _ = walk_enhanced_for_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_while_statement(&mut self, node: &WhileStatement) -> ControlFlow<()> {
        self.open(
            &format!("WhileStatement{}", self.fragment(Some(node.condition))),
            Some(node.span),
        );
        let _ = walk_while_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_do_while_statement(&mut self, node: &DoWhileStatement) -> ControlFlow<()> {
        self.open(
            &format!("DoWhileStatement{}", self.fragment(Some(node.condition))),
            Some(node.span),
        );
        let _ = walk_do_while_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_if_statement(&mut self, node: &IfStatement) -> ControlFlow<()> {
        self.open(
            &format!("IfStatement{}", self.fragment(Some(node.condition))),
            Some(node.span),
        );
        let _ = walk_if_statement(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_empty_statement(&mut self, node: &EmptyStatement) -> ControlFlow<()> {
        self.line("EmptyStatement", Some(node.span));
        walk_empty_statement(self, node)
    }

    fn visit_expression_statement(&mut self, node: &ExpressionStatement) -> ControlFlow<()> {
        self.line(
            &format!(
                "ExpressionStatement{}",
                self.fragment(Some(node.expression))
            ),
            Some(node.span),
        );
        walk_expression_statement(self, node)
    }

    fn visit_local_variable_declaration(
        &mut self,
        node: &LocalVariableDeclaration,
    ) -> ControlFlow<()> {
        self.open(
            &format!(
                "LocalVariableDeclaration type={} inferred={} modifiers={:?}{}",
                node.type_name,
                node.is_var,
                node.modifiers,
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_local_variable_declaration(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator) -> ControlFlow<()> {
        self.line(
            &format!(
                "VariableDeclarator {}{}",
                node.name,
                self.fragment(node.initializer)
            ),
            Some(node.span),
        );
        walk_variable_declarator(self, node)
    }

    fn visit_statement(&mut self, node: &Statement) -> ControlFlow<()> {
        walk_statement(self, node)
    }

    fn visit_static_initializer_block(&mut self, node: &StaticInitializerBlock) -> ControlFlow<()> {
        self.line(
            &format!("StaticInitializerBlock{}", self.fragment(Some(node.body))),
            Some(node.span),
        );
        walk_static_initializer_block(self, node)
    }

    fn visit_instance_initializer_block(
        &mut self,
        node: &InstanceInitializerBlock,
    ) -> ControlFlow<()> {
        self.line(
            &format!("InstanceInitializerBlock{}", self.fragment(Some(node.body))),
            Some(node.span),
        );
        walk_instance_initializer_block(self, node)
    }

    fn visit_receiver_parameter(&mut self, node: &ReceiverParameter) -> ControlFlow<()> {
        let receiver_name = node
            .qualifier
            .as_ref()
            .map(|qualifier| format!("{qualifier}.this"))
            .unwrap_or_else(|| "this".to_owned());
        self.open(
            &format!(
                "ReceiverParameter {} type={}{}",
                receiver_name,
                node.ty.name,
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_receiver_parameter(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_parameter(&mut self, node: &Parameter) -> ControlFlow<()> {
        self.open(
            &format!(
                "Parameter {}{} type={}{}{}{}",
                node.name,
                if node.modifiers.contains(&Modifier::Final) {
                    " final"
                } else {
                    ""
                },
                node.type_name,
                if node.is_varargs { "..." } else { "" },
                self.annotations(&node.annotations),
                self.annotations(&node.ellipsis_annotations)
            ),
            Some(node.span),
        );
        let _ = walk_parameter(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_type_header(&mut self, node: &TypeHeader) -> ControlFlow<()> {
        self.open(
            &format!(
                "TypeHeader {}{}{}",
                node.name,
                Self::modifiers(node.visibility, &node.modifiers),
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_type_header(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_java_type(&mut self, node: &JavaType) -> ControlFlow<()> {
        self.open(
            &format!(
                "JavaType {} arrays={}{}",
                node.name,
                node.array_dimensions,
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_java_type(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_type_argument(&mut self, node: &TypeArgument) -> ControlFlow<()> {
        match node {
            TypeArgument::Type(value) => {
                self.open("TypeArgument", Some(value.span));
                let _ = walk_type_argument(self, node);
                self.close();
            }
            TypeArgument::Wildcard {
                upper_bound,
                lower_bound,
                annotations,
                span,
            } => {
                self.open(
                    &format!(
                        "Wildcard upper={} lower={}{}",
                        upper_bound
                            .as_deref()
                            .map(|value| value.name.as_str())
                            .unwrap_or("-"),
                        lower_bound
                            .as_deref()
                            .map(|value| value.name.as_str())
                            .unwrap_or("-"),
                        self.annotations(annotations)
                    ),
                    Some(*span),
                );
                let _ = walk_type_argument(self, node);
                self.close();
            }
        }
        ControlFlow::Continue(())
    }

    fn visit_type_parameter(&mut self, node: &TypeParameter) -> ControlFlow<()> {
        self.open(
            &format!(
                "TypeParameter {}{}",
                node.name,
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_type_parameter(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_annotation(&mut self, node: &Annotation) -> ControlFlow<()> {
        self.open(
            &format!("Annotation @{} args={:?}", node.name, node.arguments),
            Some(node.span),
        );
        let _ = walk_annotation(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_annotation_argument(&mut self, node: &AnnotationArgument) -> ControlFlow<()> {
        self.open(
            &format!("AnnotationArgument name={:?}", node.name),
            Some(node.span),
        );
        let _ = walk_annotation_argument(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_annotation_value(&mut self, node: &AnnotationValue) -> ControlFlow<()> {
        match node {
            AnnotationValue::Annotation(value) => {
                self.open("NestedAnnotationValue", Some(value.span));
                let _ = walk_annotation_value(self, node);
                self.close();
            }
            AnnotationValue::Array(values) => {
                self.open(&format!("AnnotationArray len={}", values.len()), None);
                let _ = walk_annotation_value(self, node);
                self.close();
            }
            AnnotationValue::Expression(value) => {
                let _ = self.visit_annotation_expression(value);
            }
        }
        ControlFlow::Continue(())
    }

    fn visit_yield_statement(&mut self, node: &super::YieldStatement) -> ControlFlow<()> {
        self.line(
            &format!("YieldStatement{}", self.fragment(Some(node.expression))),
            Some(node.span),
        );
        walk_yield_statement(self, node)
    }

    fn visit_switch_expression(&mut self, node: &super::SwitchExpression) -> ControlFlow<()> {
        self.open("SwitchExpression", Some(node.span));
        let _ = walk_switch_expression(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_switch_expression_case(
        &mut self,
        node: &super::SwitchExpressionCase,
    ) -> ControlFlow<()> {
        self.open("SwitchExpressionCase", Some(node.span));
        let _ = walk_switch_expression_case(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_switch_expression_label(
        &mut self,
        node: &super::SwitchExpressionLabel,
    ) -> ControlFlow<()> {
        self.line(
            &format!("SwitchExpressionLabel default={}", node.is_default),
            Some(node.span),
        );
        walk_switch_expression_label(self, node)
    }

    fn visit_switch_pattern(&mut self, node: &super::SwitchPattern) -> ControlFlow<()> {
        self.line(
            &format!(
                "SwitchPattern {}{}",
                if node.is_unnamed {
                    "_"
                } else {
                    &node.type_name
                },
                if node.is_unnamed {
                    String::new()
                } else if node.is_record {
                    format!(" ({} components)", node.components.len())
                } else {
                    format!(" {}", node.name)
                }
            ),
            Some(node.span),
        );
        walk_switch_pattern(self, node)
    }

    fn visit_lambda_parameter(&mut self, node: &super::LambdaParameter) -> ControlFlow<()> {
        self.line(
            &format!("LambdaParameter {} type={:?}", node.name, node.type_name),
            Some(node.span),
        );
        walk_lambda_parameter(self, node)
    }

    fn visit_annotation_expression(
        &mut self,
        node: &super::AnnotationExpression,
    ) -> ControlFlow<()> {
        use super::AnnotationExpressionKind;
        let label = match &node.kind {
            AnnotationExpressionKind::Literal(value) => {
                format!("AnnotationLiteral {value:?}")
            }
            AnnotationExpressionKind::Name(value) => format!("AnnotationName {value}"),
            AnnotationExpressionKind::Parenthesized(_) => "ParenthesizedExpression".to_owned(),
            AnnotationExpressionKind::Unary { operator, .. } => {
                format!("UnaryExpression {operator}")
            }
            AnnotationExpressionKind::Binary { operator, .. } => {
                format!("BinaryExpression {operator}")
            }
            AnnotationExpressionKind::Conditional { .. } => "ConditionalExpression".to_owned(),
            AnnotationExpressionKind::Assignment { operator, .. } => {
                format!("AssignmentExpression {operator}")
            }
            AnnotationExpressionKind::Cast { type_name, .. } => {
                format!("CastExpression type={type_name}")
            }
            AnnotationExpressionKind::Postfix { operator, .. } => {
                format!("PostfixExpression {operator}")
            }
            AnnotationExpressionKind::InstanceOf {
                type_name, pattern, ..
            } => {
                format!("InstanceOfExpression type={type_name} pattern={pattern:?}")
            }
            AnnotationExpressionKind::FieldAccess { name, .. } => {
                format!("FieldAccess {name}")
            }
            AnnotationExpressionKind::ArrayAccess { .. } => "ArrayAccess".to_owned(),
            AnnotationExpressionKind::MethodInvocation { .. } => "MethodInvocation".to_owned(),
            AnnotationExpressionKind::ObjectCreation { type_name, .. } => {
                format!("ObjectCreation {type_name}")
            }
            AnnotationExpressionKind::ArrayCreation { type_name, .. } => {
                format!("ArrayCreation {type_name}")
            }
            AnnotationExpressionKind::ArrayInitializer { .. } => "ArrayInitializer".to_owned(),
            AnnotationExpressionKind::ConstructorInvocation { target, .. } => {
                format!("ConstructorInvocation {target}")
            }
            AnnotationExpressionKind::Lambda(lambda) => {
                format!("LambdaExpression parameters={}", lambda.parameters.len())
            }
            AnnotationExpressionKind::MethodReference { member, .. } => {
                format!("MethodReference {member}")
            }
            AnnotationExpressionKind::Switch(_) => "SwitchExpression".to_owned(),
        };
        self.open(&label, Some(node.span));
        let _ = walk_annotation_expression(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_enum_constant(&mut self, node: &EnumConstant) -> ControlFlow<()> {
        self.open(
            &format!(
                "EnumConstant {}{}",
                node.name,
                self.fragment(node.arguments)
            ),
            Some(node.span),
        );
        let _ = walk_enum_constant(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_record_component(&mut self, node: &RecordComponent) -> ControlFlow<()> {
        self.open(
            &format!(
                "RecordComponent {}{}",
                node.name,
                self.annotations(&node.annotations)
            ),
            Some(node.span),
        );
        let _ = walk_record_component(self, node);
        self.close();
        ControlFlow::Continue(())
    }

    fn visit_annotation_member(&mut self, node: &AnnotationMember) -> ControlFlow<()> {
        self.open(
            &format!(
                "AnnotationMember {} default{}",
                node.name,
                self.fragment(node.default_value)
            ),
            Some(node.span),
        );
        let _ = walk_annotation_member(self, node);
        self.close();
        ControlFlow::Continue(())
    }
}
