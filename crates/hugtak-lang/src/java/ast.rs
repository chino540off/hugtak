use std::sync::Arc;

use super::options::JavaParserOptions;
pub use super::type_ast::{
    Annotation, AnnotationArgument, AnnotationDeclaration, AnnotationExpression,
    AnnotationExpressionKind, AnnotationMember, AnnotationValue, EnumConstant, EnumDeclaration,
    InterfaceDeclaration, InterfaceMember, JavaType, LambdaBody, LambdaExpression, LambdaParameter,
    RecordComponent, RecordDeclaration, SwitchExpression, SwitchExpressionBody,
    SwitchExpressionCase, SwitchExpressionLabel, SwitchPattern, TypeArgument, TypeDeclaration,
    TypeHeader, TypeKind, TypeParameter,
};

/// General Java expression node (initially supporting literals and names).
pub type Expression = AnnotationExpression;
/// Kinds represented by the general Java expression node.
pub type ExpressionKind = AnnotationExpressionKind;

/// A half-open byte range into the original source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceSpan {
    pub start: usize,
    pub end: usize,
}

impl SourceSpan {
    pub fn as_str<'a>(&self, source: &'a str) -> &'a str {
        &source[self.start..self.end]
    }
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub text: Arc<str>,
}

impl SourceFile {
    pub fn new(text: impl Into<Arc<str>>) -> Self {
        Self { text: text.into() }
    }
}

#[derive(Debug, Clone)]
pub struct CompilationUnit {
    pub source: SourceFile,
    pub options: JavaParserOptions,
    pub package: Option<PackageDeclaration>,
    pub imports: Vec<ImportDeclaration>,
    pub module: Option<ModuleDeclaration>,
    pub types: Vec<TypeDeclaration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageDeclaration {
    pub name: String,
    pub annotations: Vec<Annotation>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDeclaration {
    pub name: String,
    pub is_static: bool,
    pub is_wildcard: bool,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleDeclaration {
    pub name: String,
    pub is_open: bool,
    pub annotations: Vec<Annotation>,
    pub directives: Vec<ModuleDirective>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModuleDirective {
    Requires {
        module: String,
        is_static: bool,
        is_transitive: bool,
        span: SourceSpan,
    },
    Exports {
        package: String,
        targets: Vec<String>,
        span: SourceSpan,
    },
    Opens {
        package: String,
        targets: Vec<String>,
        span: SourceSpan,
    },
    Uses {
        service: String,
        span: SourceSpan,
    },
    Provides {
        service: String,
        implementations: Vec<String>,
        span: SourceSpan,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDeclaration {
    pub name: String,
    pub visibility: Visibility,
    pub modifiers: Vec<Modifier>,
    pub type_parameters: Vec<TypeParameter>,
    pub extends: Vec<JavaType>,
    pub implements: Vec<JavaType>,
    pub permits: Vec<JavaType>,
    pub annotations: Vec<Annotation>,
    pub members: Vec<ClassMember>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassMember {
    Field(FieldDeclaration),
    Method(MethodDeclaration),
    Constructor(ConstructorDeclaration),
    StaticInitializer(StaticInitializerBlock),
    InstanceInitializer(InstanceInitializerBlock),
    NestedType(Box<TypeDeclaration>),
}

/// A block and the nested blocks directly contained in it.
///
/// Non-block statements remain source-backed and are not represented yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockStatement {
    pub statements: Vec<Statement>,
    pub span: SourceSpan,
}

/// A statement node currently supported by the incremental statement parser.
// Syntax tree enums keep their variants inline so they can be matched
// directly; boxing the largest ones would change the public AST.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Block(BlockStatement),
    LocalVariableDeclaration(LocalVariableDeclaration),
    Empty(EmptyStatement),
    Expression(ExpressionStatement),
    If(IfStatement),
    While(WhileStatement),
    DoWhile(DoWhileStatement),
    For(ForStatement),
    EnhancedFor(EnhancedForStatement),
    Break(JumpStatement),
    Continue(JumpStatement),
    Labeled(LabeledStatement),
    Return(ReturnStatement),
    Throw(ThrowStatement),
    Assert(AssertStatement),
    Try(TryStatement),
    Synchronized(SynchronizedStatement),
    Switch(SwitchStatement),
    Yield(YieldStatement),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchStatement {
    pub selector: SourceSpan,
    pub selector_ast: Option<AnnotationExpression>,
    pub cases: Vec<SwitchCase>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchCase {
    pub labels: Vec<SwitchLabel>,
    pub statements: Vec<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchLabel {
    pub expression: Option<SourceSpan>,
    pub expression_ast: Option<AnnotationExpression>,
    pub is_default: bool,
    pub is_rule: bool,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SynchronizedStatement {
    pub expression: SourceSpan,
    pub expression_ast: Option<AnnotationExpression>,
    pub body: BlockStatement,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TryStatement {
    pub resources: Vec<SourceSpan>,
    pub body: BlockStatement,
    pub catches: Vec<CatchClause>,
    pub finally_block: Option<BlockStatement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatchClause {
    pub parameter: SourceSpan,
    pub body: BlockStatement,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnStatement {
    pub expression: Option<SourceSpan>,
    pub expression_ast: Option<AnnotationExpression>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrowStatement {
    pub expression: SourceSpan,
    pub expression_ast: Option<AnnotationExpression>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssertStatement {
    pub expression: SourceSpan,
    pub expression_ast: Option<AnnotationExpression>,
    pub detail: Option<SourceSpan>,
    pub detail_ast: Option<AnnotationExpression>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YieldStatement {
    pub expression: SourceSpan,
    pub expression_ast: Option<AnnotationExpression>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpStatement {
    pub label: Option<String>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabeledStatement {
    pub label: String,
    pub statement: Box<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForStatement {
    pub initializer: Option<SourceSpan>,
    pub initializer_declaration: Option<LocalVariableDeclaration>,
    pub initializer_asts: Vec<AnnotationExpression>,
    pub condition: Option<SourceSpan>,
    pub condition_ast: Option<AnnotationExpression>,
    pub update: Option<SourceSpan>,
    pub update_asts: Vec<AnnotationExpression>,
    pub body: Box<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnhancedForStatement {
    pub variable: SourceSpan,
    pub iterable: SourceSpan,
    pub iterable_ast: Option<AnnotationExpression>,
    pub body: Box<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhileStatement {
    pub condition: SourceSpan,
    pub condition_ast: Option<AnnotationExpression>,
    pub body: Box<Statement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoWhileStatement {
    pub body: Box<Statement>,
    pub condition: SourceSpan,
    pub condition_ast: Option<AnnotationExpression>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IfStatement {
    pub condition: SourceSpan,
    pub condition_ast: Option<AnnotationExpression>,
    pub then_branch: Box<Statement>,
    pub else_branch: Option<Box<Statement>>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyStatement {
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionStatement {
    pub expression: SourceSpan,
    pub expression_ast: Option<AnnotationExpression>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalVariableDeclaration {
    pub type_name: String,
    pub is_var: bool,
    pub ty: JavaType,
    pub annotations: Vec<Annotation>,
    pub modifiers: Vec<Modifier>,
    pub declarators: Vec<VariableDeclarator>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableDeclarator {
    pub name: String,
    pub initializer: Option<SourceSpan>,
    pub initializer_ast: Option<AnnotationExpression>,
    pub span: SourceSpan,
}

/// A static initializer block. Its source span is retained alongside its AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticInitializerBlock {
    pub body: SourceSpan,
    pub block: BlockStatement,
    pub span: SourceSpan,
}

/// An instance initializer block. Its source span is retained alongside its AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceInitializerBlock {
    pub body: SourceSpan,
    pub block: BlockStatement,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDeclaration {
    pub name: String,
    pub type_name: String,
    pub ty: JavaType,
    pub annotations: Vec<Annotation>,
    pub visibility: Visibility,
    pub modifiers: Vec<Modifier>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodDeclaration {
    pub name: String,
    pub annotations: Vec<Annotation>,
    pub type_parameters: Vec<TypeParameter>,
    pub return_type: String,
    pub return_ty: JavaType,
    pub parameters: Vec<Parameter>,
    pub receiver: Option<ReceiverParameter>,
    pub throws: Vec<JavaType>,
    pub visibility: Visibility,
    pub modifiers: Vec<Modifier>,
    pub body: Option<SourceSpan>,
    pub body_ast: Option<BlockStatement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorDeclaration {
    pub name: String,
    pub annotations: Vec<Annotation>,
    pub type_parameters: Vec<TypeParameter>,
    pub parameters: Vec<Parameter>,
    pub receiver: Option<ReceiverParameter>,
    pub throws: Vec<JavaType>,
    pub visibility: Visibility,
    pub modifiers: Vec<Modifier>,
    pub body: Option<SourceSpan>,
    pub body_ast: Option<BlockStatement>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverParameter {
    pub ty: JavaType,
    pub qualifier: Option<String>,
    pub annotations: Vec<Annotation>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub annotations: Vec<Annotation>,
    pub type_name: String,
    pub ty: JavaType,
    pub is_varargs: bool,
    pub modifiers: Vec<Modifier>,
    pub ellipsis_annotations: Vec<Annotation>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Public,
    Protected,
    Private,
    PackagePrivate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Static,
    Final,
    Abstract,
    Synchronized,
    Native,
    Transient,
    Volatile,
    Strictfp,
    Sealed,
    NonSealed,
    Default,
}
