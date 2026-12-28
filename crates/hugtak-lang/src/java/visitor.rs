//! Visitor API and default traversal for the Java syntax tree.
//!
//! The walking helpers follow owned AST edges in source order. Method and
//! initializer bodies expose their block structure; statement forms not yet
//! implemented remain source-backed and are deliberately not AST children.

use std::ops::ControlFlow;

use super::{
    Annotation, AnnotationArgument, AnnotationDeclaration, AnnotationExpression, AnnotationMember,
    AnnotationValue, AssertStatement, BlockStatement, CatchClause, ClassDeclaration, ClassMember,
    CompilationUnit, ConstructorDeclaration, DoWhileStatement, EmptyStatement,
    EnhancedForStatement, EnumConstant, EnumDeclaration, Expression, ExpressionStatement,
    FieldDeclaration, ForStatement, IfStatement, ImportDeclaration, InstanceInitializerBlock,
    InterfaceDeclaration, InterfaceMember, JavaType, JumpStatement, LabeledStatement,
    LambdaParameter, LocalVariableDeclaration, MethodDeclaration, ModuleDeclaration,
    ModuleDirective, PackageDeclaration, Parameter, ReceiverParameter, RecordComponent,
    RecordDeclaration, ReturnStatement, Statement, StaticInitializerBlock, SwitchCase,
    SwitchExpression, SwitchExpressionBody, SwitchExpressionCase, SwitchExpressionLabel,
    SwitchLabel, SwitchPattern, SwitchStatement, SynchronizedStatement, ThrowStatement,
    TryStatement, TypeArgument, TypeDeclaration, TypeHeader, TypeParameter, VariableDeclarator,
    WhileStatement, YieldStatement,
};

/// Visits nodes in a Java AST.
///
/// Override the callbacks of interest. By default, each callback delegates to
/// its corresponding `walk_*` helper, recursively visiting owned children.
/// Return `ControlFlow::Break` to stop traversal immediately.
pub trait JavaVisitor {
    type Break;

    fn visit_compilation_unit(&mut self, node: &CompilationUnit) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_compilation_unit(self, node)
    }

    fn visit_package(&mut self, node: &PackageDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_package(self, node)
    }

    fn visit_import(&mut self, _node: &ImportDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        ControlFlow::Continue(())
    }

    fn visit_module(&mut self, node: &ModuleDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_module(self, node)
    }

    fn visit_module_directive(&mut self, _node: &ModuleDirective) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        ControlFlow::Continue(())
    }

    fn visit_type_declaration(&mut self, node: &TypeDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_type_declaration(self, node)
    }

    fn visit_class(&mut self, node: &ClassDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_class(self, node)
    }

    fn visit_interface(&mut self, node: &InterfaceDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_interface(self, node)
    }

    fn visit_enum(&mut self, node: &EnumDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_enum(self, node)
    }

    fn visit_record(&mut self, node: &RecordDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_record(self, node)
    }

    fn visit_annotation_declaration(
        &mut self,
        node: &AnnotationDeclaration,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_annotation_declaration(self, node)
    }

    fn visit_class_member(&mut self, node: &ClassMember) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_class_member(self, node)
    }

    fn visit_interface_member(&mut self, node: &InterfaceMember) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_interface_member(self, node)
    }

    fn visit_field(&mut self, node: &FieldDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_field(self, node)
    }

    fn visit_method(&mut self, node: &MethodDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_method(self, node)
    }

    fn visit_constructor(&mut self, node: &ConstructorDeclaration) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_constructor(self, node)
    }

    fn visit_block_statement(&mut self, node: &BlockStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_block_statement(self, node)
    }

    fn visit_switch_statement(&mut self, node: &SwitchStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_switch_statement(self, node)
    }

    fn visit_switch_case(&mut self, node: &SwitchCase) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_switch_case(self, node)
    }

    fn visit_switch_label(&mut self, node: &SwitchLabel) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_switch_label(self, node)
    }

    fn visit_synchronized_statement(
        &mut self,
        node: &SynchronizedStatement,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_synchronized_statement(self, node)
    }

    fn visit_try_statement(&mut self, node: &TryStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_try_statement(self, node)
    }

    fn visit_catch_clause(&mut self, node: &CatchClause) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_catch_clause(self, node)
    }

    fn visit_return_statement(&mut self, node: &ReturnStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_return_statement(self, node)
    }

    fn visit_throw_statement(&mut self, node: &ThrowStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_throw_statement(self, node)
    }

    fn visit_assert_statement(&mut self, node: &AssertStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_assert_statement(self, node)
    }

    fn visit_break_statement(&mut self, node: &JumpStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_jump_statement(self, node)
    }

    fn visit_continue_statement(&mut self, node: &JumpStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_jump_statement(self, node)
    }

    fn visit_labeled_statement(&mut self, node: &LabeledStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_labeled_statement(self, node)
    }

    fn visit_for_statement(&mut self, node: &ForStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_for_statement(self, node)
    }

    fn visit_enhanced_for_statement(
        &mut self,
        node: &EnhancedForStatement,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_enhanced_for_statement(self, node)
    }

    fn visit_while_statement(&mut self, node: &WhileStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_while_statement(self, node)
    }

    fn visit_do_while_statement(&mut self, node: &DoWhileStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_do_while_statement(self, node)
    }

    fn visit_if_statement(&mut self, node: &IfStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_if_statement(self, node)
    }

    fn visit_empty_statement(&mut self, node: &EmptyStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_empty_statement(self, node)
    }

    fn visit_expression_statement(&mut self, node: &ExpressionStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_expression_statement(self, node)
    }

    fn visit_local_variable_declaration(
        &mut self,
        node: &LocalVariableDeclaration,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_local_variable_declaration(self, node)
    }

    fn visit_variable_declarator(&mut self, node: &VariableDeclarator) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_variable_declarator(self, node)
    }

    fn visit_statement(&mut self, node: &Statement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_statement(self, node)
    }

    fn visit_static_initializer_block(
        &mut self,
        node: &StaticInitializerBlock,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_static_initializer_block(self, node)
    }

    fn visit_instance_initializer_block(
        &mut self,
        node: &InstanceInitializerBlock,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_instance_initializer_block(self, node)
    }

    fn visit_receiver_parameter(&mut self, node: &ReceiverParameter) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_receiver_parameter(self, node)
    }

    fn visit_parameter(&mut self, node: &Parameter) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_parameter(self, node)
    }

    fn visit_type_header(&mut self, node: &TypeHeader) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_type_header(self, node)
    }

    fn visit_java_type(&mut self, node: &JavaType) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_java_type(self, node)
    }

    fn visit_type_argument(&mut self, node: &TypeArgument) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_type_argument(self, node)
    }

    fn visit_type_parameter(&mut self, node: &TypeParameter) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_type_parameter(self, node)
    }

    fn visit_annotation(&mut self, node: &Annotation) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_annotation(self, node)
    }

    fn visit_annotation_argument(&mut self, node: &AnnotationArgument) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_annotation_argument(self, node)
    }

    fn visit_annotation_value(&mut self, node: &AnnotationValue) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_annotation_value(self, node)
    }

    fn visit_lambda_parameter(&mut self, _node: &LambdaParameter) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        ControlFlow::Continue(())
    }

    fn visit_yield_statement(&mut self, _node: &YieldStatement) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        ControlFlow::Continue(())
    }

    fn visit_switch_expression(&mut self, node: &SwitchExpression) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_switch_expression(self, node)
    }

    fn visit_switch_expression_case(
        &mut self,
        node: &SwitchExpressionCase,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_switch_expression_case(self, node)
    }

    fn visit_switch_expression_label(
        &mut self,
        node: &SwitchExpressionLabel,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_switch_expression_label(self, node)
    }

    fn visit_switch_pattern(&mut self, _node: &SwitchPattern) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        ControlFlow::Continue(())
    }

    /// Visit a general Java expression node.
    ///
    /// The annotation-expression callback remains as a compatibility hook;
    /// its default implementation performs the expression traversal.
    fn visit_expression(&mut self, node: &Expression) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        self.visit_annotation_expression(node)
    }

    fn visit_annotation_expression(
        &mut self,
        node: &AnnotationExpression,
    ) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_annotation_expression(self, node)
    }

    fn visit_enum_constant(&mut self, node: &EnumConstant) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_enum_constant(self, node)
    }

    fn visit_record_component(&mut self, node: &RecordComponent) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_record_component(self, node)
    }

    fn visit_annotation_member(&mut self, node: &AnnotationMember) -> ControlFlow<Self::Break>
    where
        Self: Sized,
    {
        walk_annotation_member(self, node)
    }
}

/// Starts a depth-first traversal at a compilation unit.
pub fn walk_compilation_unit<V: JavaVisitor>(
    v: &mut V,
    n: &CompilationUnit,
) -> ControlFlow<V::Break> {
    if let Some(package) = &n.package {
        v.visit_package(package)?;
    }
    for import in &n.imports {
        v.visit_import(import)?;
    }
    if let Some(module) = &n.module {
        v.visit_module(module)?;
    }
    for ty in &n.types {
        v.visit_type_declaration(ty)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_package<V: JavaVisitor>(v: &mut V, n: &PackageDeclaration) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)
}

pub fn walk_module<V: JavaVisitor>(v: &mut V, n: &ModuleDeclaration) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    for directive in &n.directives {
        v.visit_module_directive(directive)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_type_declaration<V: JavaVisitor>(
    v: &mut V,
    n: &TypeDeclaration,
) -> ControlFlow<V::Break> {
    match n {
        TypeDeclaration::Class(value) => v.visit_class(value),
        TypeDeclaration::Interface(value) => v.visit_interface(value),
        TypeDeclaration::Enum(value) => v.visit_enum(value),
        TypeDeclaration::Record(value) => v.visit_record(value),
        TypeDeclaration::Annotation(value) => v.visit_annotation_declaration(value),
    }
}

pub fn walk_class<V: JavaVisitor>(v: &mut V, n: &ClassDeclaration) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    walk_type_parameters(v, &n.type_parameters)?;
    walk_types(v, &n.extends)?;
    walk_types(v, &n.implements)?;
    walk_types(v, &n.permits)?;
    for member in &n.members {
        v.visit_class_member(member)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_interface<V: JavaVisitor>(
    v: &mut V,
    n: &InterfaceDeclaration,
) -> ControlFlow<V::Break> {
    v.visit_type_header(&n.header)?;
    for member in &n.members {
        v.visit_interface_member(member)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_enum<V: JavaVisitor>(v: &mut V, n: &EnumDeclaration) -> ControlFlow<V::Break> {
    v.visit_type_header(&n.header)?;
    for constant in &n.constants {
        v.visit_enum_constant(constant)?;
    }
    for member in &n.members {
        v.visit_class_member(member)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_record<V: JavaVisitor>(v: &mut V, n: &RecordDeclaration) -> ControlFlow<V::Break> {
    v.visit_type_header(&n.header)?;
    for component in &n.components {
        v.visit_record_component(component)?;
    }
    for member in &n.members {
        v.visit_class_member(member)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_annotation_declaration<V: JavaVisitor>(
    v: &mut V,
    n: &AnnotationDeclaration,
) -> ControlFlow<V::Break> {
    v.visit_type_header(&n.header)?;
    for member in &n.members {
        v.visit_annotation_member(member)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_class_member<V: JavaVisitor>(v: &mut V, n: &ClassMember) -> ControlFlow<V::Break> {
    match n {
        ClassMember::Field(value) => v.visit_field(value),
        ClassMember::Method(value) => v.visit_method(value),
        ClassMember::Constructor(value) => v.visit_constructor(value),
        ClassMember::StaticInitializer(value) => v.visit_static_initializer_block(value),
        ClassMember::InstanceInitializer(value) => v.visit_instance_initializer_block(value),
        ClassMember::NestedType(value) => v.visit_type_declaration(value),
    }
}

pub fn walk_interface_member<V: JavaVisitor>(
    v: &mut V,
    n: &InterfaceMember,
) -> ControlFlow<V::Break> {
    match n {
        InterfaceMember::Field(value) => v.visit_field(value),
        InterfaceMember::Method(value) => v.visit_method(value),
        InterfaceMember::NestedType(value) => v.visit_type_declaration(value),
    }
}

pub fn walk_field<V: JavaVisitor>(v: &mut V, n: &FieldDeclaration) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    v.visit_java_type(&n.ty)
}

pub fn walk_method<V: JavaVisitor>(v: &mut V, n: &MethodDeclaration) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    walk_type_parameters(v, &n.type_parameters)?;
    v.visit_java_type(&n.return_ty)?;
    if let Some(receiver) = &n.receiver {
        v.visit_receiver_parameter(receiver)?;
    }
    for parameter in &n.parameters {
        v.visit_parameter(parameter)?;
    }
    walk_types(v, &n.throws)?;
    if let Some(body) = &n.body_ast {
        v.visit_block_statement(body)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_constructor<V: JavaVisitor>(
    v: &mut V,
    n: &ConstructorDeclaration,
) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    walk_type_parameters(v, &n.type_parameters)?;
    if let Some(receiver) = &n.receiver {
        v.visit_receiver_parameter(receiver)?;
    }
    for parameter in &n.parameters {
        v.visit_parameter(parameter)?;
    }
    walk_types(v, &n.throws)?;
    if let Some(body) = &n.body_ast {
        v.visit_block_statement(body)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_block_statement<V: JavaVisitor>(
    v: &mut V,
    n: &BlockStatement,
) -> ControlFlow<V::Break> {
    for statement in &n.statements {
        v.visit_statement(statement)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_statement<V: JavaVisitor>(v: &mut V, n: &Statement) -> ControlFlow<V::Break> {
    match n {
        Statement::Block(value) => v.visit_block_statement(value),
        Statement::LocalVariableDeclaration(value) => v.visit_local_variable_declaration(value),
        Statement::Empty(value) => v.visit_empty_statement(value),
        Statement::Expression(value) => v.visit_expression_statement(value),
        Statement::If(value) => v.visit_if_statement(value),
        Statement::While(value) => v.visit_while_statement(value),
        Statement::DoWhile(value) => v.visit_do_while_statement(value),
        Statement::For(value) => v.visit_for_statement(value),
        Statement::EnhancedFor(value) => v.visit_enhanced_for_statement(value),
        Statement::Break(value) => v.visit_break_statement(value),
        Statement::Continue(value) => v.visit_continue_statement(value),
        Statement::Labeled(value) => v.visit_labeled_statement(value),
        Statement::Return(value) => v.visit_return_statement(value),
        Statement::Throw(value) => v.visit_throw_statement(value),
        Statement::Assert(value) => v.visit_assert_statement(value),
        Statement::Try(value) => v.visit_try_statement(value),
        Statement::Synchronized(value) => v.visit_synchronized_statement(value),
        Statement::Switch(value) => v.visit_switch_statement(value),
        Statement::Yield(value) => v.visit_yield_statement(value),
    }
}

pub fn walk_switch_statement<V: JavaVisitor>(
    v: &mut V,
    n: &SwitchStatement,
) -> ControlFlow<V::Break> {
    if let Some(selector) = &n.selector_ast {
        v.visit_expression(selector)?;
    }
    for case in &n.cases {
        v.visit_switch_case(case)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_switch_case<V: JavaVisitor>(v: &mut V, n: &SwitchCase) -> ControlFlow<V::Break> {
    for label in &n.labels {
        v.visit_switch_label(label)?;
    }
    for statement in &n.statements {
        v.visit_statement(statement)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_switch_label<V: JavaVisitor>(v: &mut V, n: &SwitchLabel) -> ControlFlow<V::Break> {
    if let Some(expression) = &n.expression_ast {
        v.visit_expression(expression)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_synchronized_statement<V: JavaVisitor>(
    v: &mut V,
    n: &SynchronizedStatement,
) -> ControlFlow<V::Break> {
    if let Some(expression) = &n.expression_ast {
        v.visit_expression(expression)?;
    }
    v.visit_block_statement(&n.body)
}

pub fn walk_try_statement<V: JavaVisitor>(v: &mut V, n: &TryStatement) -> ControlFlow<V::Break> {
    v.visit_block_statement(&n.body)?;
    for catch_clause in &n.catches {
        v.visit_catch_clause(catch_clause)?;
    }
    if let Some(finally_block) = &n.finally_block {
        v.visit_block_statement(finally_block)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_catch_clause<V: JavaVisitor>(v: &mut V, n: &CatchClause) -> ControlFlow<V::Break> {
    v.visit_block_statement(&n.body)
}

pub fn walk_return_statement<V: JavaVisitor>(
    v: &mut V,
    n: &ReturnStatement,
) -> ControlFlow<V::Break> {
    if let Some(expression) = &n.expression_ast {
        v.visit_expression(expression)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_throw_statement<V: JavaVisitor>(
    v: &mut V,
    n: &ThrowStatement,
) -> ControlFlow<V::Break> {
    v.visit_expression(&n.expression_ast.as_ref().expect("parsed throw expression"))?;
    ControlFlow::Continue(())
}

pub fn walk_assert_statement<V: JavaVisitor>(
    v: &mut V,
    n: &AssertStatement,
) -> ControlFlow<V::Break> {
    if let Some(expression) = &n.expression_ast {
        v.visit_expression(expression)?;
    }
    if let Some(detail) = &n.detail_ast {
        v.visit_expression(detail)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_jump_statement<V: JavaVisitor>(
    _v: &mut V,
    _n: &JumpStatement,
) -> ControlFlow<V::Break> {
    ControlFlow::Continue(())
}

pub fn walk_labeled_statement<V: JavaVisitor>(
    v: &mut V,
    n: &LabeledStatement,
) -> ControlFlow<V::Break> {
    v.visit_statement(&n.statement)
}

pub fn walk_for_statement<V: JavaVisitor>(v: &mut V, n: &ForStatement) -> ControlFlow<V::Break> {
    if let Some(declaration) = &n.initializer_declaration {
        v.visit_local_variable_declaration(declaration)?;
    }
    for expression in &n.initializer_asts {
        v.visit_expression(expression)?;
    }
    if let Some(condition) = &n.condition_ast {
        v.visit_expression(condition)?;
    }
    for expression in &n.update_asts {
        v.visit_expression(expression)?;
    }
    v.visit_statement(&n.body)
}

pub fn walk_enhanced_for_statement<V: JavaVisitor>(
    v: &mut V,
    n: &EnhancedForStatement,
) -> ControlFlow<V::Break> {
    if let Some(iterable) = &n.iterable_ast {
        v.visit_expression(iterable)?;
    }
    v.visit_statement(&n.body)
}

pub fn walk_while_statement<V: JavaVisitor>(
    v: &mut V,
    n: &WhileStatement,
) -> ControlFlow<V::Break> {
    if let Some(condition) = &n.condition_ast {
        v.visit_expression(condition)?;
    }
    v.visit_statement(&n.body)
}

pub fn walk_do_while_statement<V: JavaVisitor>(
    v: &mut V,
    n: &DoWhileStatement,
) -> ControlFlow<V::Break> {
    if let Some(condition) = &n.condition_ast {
        v.visit_expression(condition)?;
    }
    v.visit_statement(&n.body)
}

pub fn walk_if_statement<V: JavaVisitor>(v: &mut V, n: &IfStatement) -> ControlFlow<V::Break> {
    if let Some(condition) = &n.condition_ast {
        v.visit_expression(condition)?;
    }
    v.visit_statement(&n.then_branch)?;
    if let Some(branch) = &n.else_branch {
        v.visit_statement(branch)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_empty_statement<V: JavaVisitor>(
    _v: &mut V,
    _n: &EmptyStatement,
) -> ControlFlow<V::Break> {
    ControlFlow::Continue(())
}

pub fn walk_expression_statement<V: JavaVisitor>(
    v: &mut V,
    n: &ExpressionStatement,
) -> ControlFlow<V::Break> {
    if let Some(expression) = &n.expression_ast {
        v.visit_expression(expression)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_local_variable_declaration<V: JavaVisitor>(
    v: &mut V,
    n: &LocalVariableDeclaration,
) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    v.visit_java_type(&n.ty)?;
    for declarator in &n.declarators {
        v.visit_variable_declarator(declarator)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_variable_declarator<V: JavaVisitor>(
    v: &mut V,
    n: &VariableDeclarator,
) -> ControlFlow<V::Break> {
    if let Some(initializer) = &n.initializer_ast {
        v.visit_expression(initializer)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_static_initializer_block<V: JavaVisitor>(
    v: &mut V,
    n: &StaticInitializerBlock,
) -> ControlFlow<V::Break> {
    v.visit_block_statement(&n.block)
}

pub fn walk_instance_initializer_block<V: JavaVisitor>(
    v: &mut V,
    n: &InstanceInitializerBlock,
) -> ControlFlow<V::Break> {
    v.visit_block_statement(&n.block)
}

pub fn walk_receiver_parameter<V: JavaVisitor>(
    v: &mut V,
    n: &ReceiverParameter,
) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    v.visit_java_type(&n.ty)
}

pub fn walk_parameter<V: JavaVisitor>(v: &mut V, n: &Parameter) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    v.visit_java_type(&n.ty)?;
    walk_annotations(v, &n.ellipsis_annotations)
}

pub fn walk_type_header<V: JavaVisitor>(v: &mut V, n: &TypeHeader) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    walk_type_parameters(v, &n.type_parameters)?;
    walk_types(v, &n.extends)?;
    walk_types(v, &n.implements)?;
    walk_types(v, &n.permits)
}

pub fn walk_java_type<V: JavaVisitor>(v: &mut V, n: &JavaType) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    for dimension in &n.array_annotations {
        walk_annotations(v, dimension)?;
    }
    for argument in &n.arguments {
        v.visit_type_argument(argument)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_type_argument<V: JavaVisitor>(v: &mut V, n: &TypeArgument) -> ControlFlow<V::Break> {
    match n {
        TypeArgument::Type(value) => v.visit_java_type(value),
        TypeArgument::Wildcard {
            upper_bound,
            lower_bound,
            annotations,
            ..
        } => {
            walk_annotations(v, annotations)?;
            if let Some(value) = upper_bound {
                v.visit_java_type(value)?;
            }
            if let Some(value) = lower_bound {
                v.visit_java_type(value)?;
            }
            ControlFlow::Continue(())
        }
    }
}

pub fn walk_type_parameter<V: JavaVisitor>(v: &mut V, n: &TypeParameter) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    walk_types(v, &n.bounds)
}

pub fn walk_annotation<V: JavaVisitor>(v: &mut V, n: &Annotation) -> ControlFlow<V::Break> {
    for argument in &n.values {
        v.visit_annotation_argument(argument)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_annotation_argument<V: JavaVisitor>(
    v: &mut V,
    n: &AnnotationArgument,
) -> ControlFlow<V::Break> {
    v.visit_annotation_value(&n.value)
}

pub fn walk_annotation_value<V: JavaVisitor>(
    v: &mut V,
    n: &AnnotationValue,
) -> ControlFlow<V::Break> {
    match n {
        AnnotationValue::Annotation(value) => v.visit_annotation(value),
        AnnotationValue::Array(values) => {
            for value in values {
                v.visit_annotation_value(value)?;
            }
            ControlFlow::Continue(())
        }
        AnnotationValue::Expression(value) => v.visit_expression(value),
    }
}

pub fn walk_yield_statement<V: JavaVisitor>(
    v: &mut V,
    n: &YieldStatement,
) -> ControlFlow<V::Break> {
    if let Some(expression) = &n.expression_ast {
        v.visit_expression(expression)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_switch_expression<V: JavaVisitor>(
    v: &mut V,
    n: &SwitchExpression,
) -> ControlFlow<V::Break> {
    v.visit_expression(&n.selector)?;
    for case in &n.cases {
        v.visit_switch_expression_case(case)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_switch_expression_case<V: JavaVisitor>(
    v: &mut V,
    n: &SwitchExpressionCase,
) -> ControlFlow<V::Break> {
    for label in &n.labels {
        v.visit_switch_expression_label(label)?;
    }
    match &n.body {
        SwitchExpressionBody::Expression(value)
        | SwitchExpressionBody::Throw(value)
        | SwitchExpressionBody::Yield(value) => v.visit_expression(value),
        SwitchExpressionBody::Block(block) => v.visit_block_statement(block),
    }
}

pub fn walk_switch_expression_label<V: JavaVisitor>(
    v: &mut V,
    n: &SwitchExpressionLabel,
) -> ControlFlow<V::Break> {
    if let Some(expression) = &n.expression {
        v.visit_expression(expression)?;
    }
    if let Some(pattern) = &n.pattern {
        v.visit_switch_pattern(pattern)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_switch_pattern<V: JavaVisitor>(v: &mut V, n: &SwitchPattern) -> ControlFlow<V::Break> {
    for component in &n.components {
        v.visit_switch_pattern(component)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_lambda_parameter<V: JavaVisitor>(
    _v: &mut V,
    _n: &LambdaParameter,
) -> ControlFlow<V::Break> {
    ControlFlow::Continue(())
}

/// Walk all owned children of a general Java expression in source order.
pub fn walk_expression<V: JavaVisitor>(v: &mut V, n: &Expression) -> ControlFlow<V::Break> {
    walk_annotation_expression(v, n)
}

pub fn walk_annotation_expression<V: JavaVisitor>(
    v: &mut V,
    n: &AnnotationExpression,
) -> ControlFlow<V::Break> {
    use super::AnnotationExpressionKind;
    match &n.kind {
        AnnotationExpressionKind::Parenthesized(value)
        | AnnotationExpressionKind::Unary { operand: value, .. } => v.visit_expression(value),
        AnnotationExpressionKind::Binary { left, right, .. } => {
            v.visit_expression(left)?;
            v.visit_expression(right)
        }
        AnnotationExpressionKind::Conditional {
            condition,
            when_true,
            when_false,
        } => {
            v.visit_expression(condition)?;
            v.visit_expression(when_true)?;
            v.visit_expression(when_false)
        }
        AnnotationExpressionKind::Assignment { target, value, .. } => {
            v.visit_expression(target)?;
            v.visit_expression(value)
        }
        AnnotationExpressionKind::Cast { expression, .. }
        | AnnotationExpressionKind::InstanceOf { expression, .. }
        | AnnotationExpressionKind::Postfix { expression, .. } => v.visit_expression(expression),
        AnnotationExpressionKind::FieldAccess { receiver, .. } => v.visit_expression(receiver),
        AnnotationExpressionKind::ArrayAccess { array, index } => {
            v.visit_expression(array)?;
            v.visit_expression(index)
        }
        AnnotationExpressionKind::MethodInvocation { callee, arguments } => {
            v.visit_expression(callee)?;
            for argument in arguments {
                v.visit_expression(argument)?;
            }
            ControlFlow::Continue(())
        }
        AnnotationExpressionKind::ObjectCreation { arguments, .. }
        | AnnotationExpressionKind::ConstructorInvocation { arguments, .. } => {
            for argument in arguments {
                v.visit_expression(argument)?;
            }
            ControlFlow::Continue(())
        }
        AnnotationExpressionKind::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for dimension in dimensions.iter().flatten() {
                v.visit_expression(dimension)?;
            }
            if let Some(initializer) = initializer {
                v.visit_expression(initializer)?;
            }
            ControlFlow::Continue(())
        }
        AnnotationExpressionKind::ArrayInitializer { values } => {
            for value in values {
                v.visit_expression(value)?;
            }
            ControlFlow::Continue(())
        }
        AnnotationExpressionKind::Lambda(lambda) => {
            for parameter in &lambda.parameters {
                v.visit_lambda_parameter(parameter)?;
            }
            match &lambda.body {
                super::LambdaBody::Expression(expression) => v.visit_expression(expression),
                super::LambdaBody::Block(block) => v.visit_block_statement(block),
            }
        }
        AnnotationExpressionKind::MethodReference { qualifier, .. } => {
            v.visit_expression(qualifier)
        }
        AnnotationExpressionKind::Switch(value) => v.visit_switch_expression(value),
        AnnotationExpressionKind::Literal(_) | AnnotationExpressionKind::Name(_) => {
            ControlFlow::Continue(())
        }
    }
}

pub fn walk_enum_constant<V: JavaVisitor>(v: &mut V, n: &EnumConstant) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    for member in &n.members {
        v.visit_class_member(member)?;
    }
    ControlFlow::Continue(())
}

pub fn walk_record_component<V: JavaVisitor>(
    v: &mut V,
    n: &RecordComponent,
) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    v.visit_java_type(&n.ty)
}

pub fn walk_annotation_member<V: JavaVisitor>(
    v: &mut V,
    n: &AnnotationMember,
) -> ControlFlow<V::Break> {
    walk_annotations(v, &n.annotations)?;
    v.visit_java_type(&n.return_type)
}

fn walk_annotations<V: JavaVisitor>(v: &mut V, values: &[Annotation]) -> ControlFlow<V::Break> {
    for value in values {
        v.visit_annotation(value)?;
    }
    ControlFlow::Continue(())
}

fn walk_types<V: JavaVisitor>(v: &mut V, values: &[JavaType]) -> ControlFlow<V::Break> {
    for value in values {
        v.visit_java_type(value)?;
    }
    ControlFlow::Continue(())
}

fn walk_type_parameters<V: JavaVisitor>(
    v: &mut V,
    values: &[TypeParameter],
) -> ControlFlow<V::Break> {
    for value in values {
        v.visit_type_parameter(value)?;
    }
    ControlFlow::Continue(())
}
