use super::ast::{BlockStatement, ClassMember, Modifier, SourceSpan, Visibility};

/// The declaration category of a Java type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeKind {
    Class,
    Interface,
    Enum,
    Record,
    Annotation,
}

/// A structured Java type, including generic arguments and array dimensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaType {
    pub name: String,
    pub arguments: Vec<TypeArgument>,
    pub array_dimensions: usize,
    /// Annotations attached to each array dimension, in source order.
    pub array_annotations: Vec<Vec<Annotation>>,
    pub annotations: Vec<Annotation>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeArgument {
    Type(JavaType),
    Wildcard {
        upper_bound: Option<Box<JavaType>>,
        lower_bound: Option<Box<JavaType>>,
        annotations: Vec<Annotation>,
        span: SourceSpan,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeParameter {
    pub name: String,
    pub bounds: Vec<JavaType>,
    pub annotations: Vec<Annotation>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    pub name: String,
    /// Original argument-list contents, retained for source fidelity.
    pub arguments: Option<String>,
    /// Parsed positional and named annotation arguments.
    pub values: Vec<AnnotationArgument>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationArgument {
    pub name: Option<String>,
    pub value: AnnotationValue,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationValue {
    Annotation(Box<Annotation>),
    Array(Vec<AnnotationValue>),
    Expression(AnnotationExpression),
}

/// A structured constant expression used as a Java annotation element value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationExpression {
    pub kind: AnnotationExpressionKind,
    pub span: SourceSpan,
}

/// One parameter in a Java lambda expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LambdaParameter {
    pub name: String,
    pub type_name: Option<String>,
    pub span: SourceSpan,
}

/// The body of a Java lambda expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LambdaBody {
    Expression(Box<AnnotationExpression>),
    Block(Box<BlockStatement>),
}

/// A Java lambda expression with its source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LambdaExpression {
    pub parameters: Vec<LambdaParameter>,
    pub body: LambdaBody,
    pub span: SourceSpan,
}

/// A type pattern used in a switch expression label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchPattern {
    pub type_name: String,
    /// Binding name for a type pattern; empty for a record pattern.
    pub name: String,
    /// Nested component patterns for record patterns, in source order.
    pub components: Vec<SwitchPattern>,
    pub is_record: bool,
    /// Whether this is the standalone unnamed pattern (`_`).
    pub is_unnamed: bool,
    pub span: SourceSpan,
}

/// One label in a switch expression case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchExpressionLabel {
    pub expression: Option<Box<AnnotationExpression>>,
    pub pattern: Option<SwitchPattern>,
    pub is_default: bool,
    pub span: SourceSpan,
}

/// The body of a switch expression case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwitchExpressionBody {
    Expression(Box<AnnotationExpression>),
    Block(Box<BlockStatement>),
    Throw(Box<AnnotationExpression>),
    Yield(Box<AnnotationExpression>),
}

/// A case arm in a switch expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchExpressionCase {
    pub labels: Vec<SwitchExpressionLabel>,
    pub body: SwitchExpressionBody,
    pub span: SourceSpan,
}

/// A Java switch expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchExpression {
    pub selector: Box<AnnotationExpression>,
    pub cases: Vec<SwitchExpressionCase>,
    pub span: SourceSpan,
}

/// Expression forms accepted in Java annotation element values and general expressions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationExpressionKind {
    Literal(String),
    Name(String),
    Parenthesized(Box<AnnotationExpression>),
    Unary {
        operator: String,
        operand: Box<AnnotationExpression>,
    },
    Postfix {
        operator: String,
        expression: Box<AnnotationExpression>,
    },
    Binary {
        operator: String,
        left: Box<AnnotationExpression>,
        right: Box<AnnotationExpression>,
    },
    Conditional {
        condition: Box<AnnotationExpression>,
        when_true: Box<AnnotationExpression>,
        when_false: Box<AnnotationExpression>,
    },
    Assignment {
        operator: String,
        target: Box<AnnotationExpression>,
        value: Box<AnnotationExpression>,
    },
    Cast {
        type_name: String,
        expression: Box<AnnotationExpression>,
    },
    InstanceOf {
        expression: Box<AnnotationExpression>,
        type_name: String,
        pattern: Option<String>,
    },
    FieldAccess {
        receiver: Box<AnnotationExpression>,
        name: String,
    },
    ArrayAccess {
        array: Box<AnnotationExpression>,
        index: Box<AnnotationExpression>,
    },
    MethodInvocation {
        callee: Box<AnnotationExpression>,
        arguments: Vec<AnnotationExpression>,
    },
    ObjectCreation {
        type_name: String,
        arguments: Vec<AnnotationExpression>,
    },
    ArrayCreation {
        type_name: String,
        dimensions: Vec<Option<AnnotationExpression>>,
        initializer: Option<Box<AnnotationExpression>>,
    },
    ArrayInitializer {
        values: Vec<AnnotationExpression>,
    },
    ConstructorInvocation {
        target: String,
        arguments: Vec<AnnotationExpression>,
    },
    Lambda(Box<LambdaExpression>),
    MethodReference {
        qualifier: Box<AnnotationExpression>,
        member: String,
    },
    Switch(Box<SwitchExpression>),
}

/// Common header information shared by Java type declarations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeHeader {
    pub name: String,
    pub visibility: Visibility,
    pub modifiers: Vec<Modifier>,
    pub type_parameters: Vec<TypeParameter>,
    pub extends: Vec<JavaType>,
    pub implements: Vec<JavaType>,
    pub permits: Vec<JavaType>,
    pub annotations: Vec<Annotation>,
    pub span: SourceSpan,
}

/// An interface declaration, including nested types and members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceDeclaration {
    pub header: TypeHeader,
    pub members: Vec<InterfaceMember>,
}

// Syntax tree enums keep their variants inline so they can be matched
// directly; boxing the largest ones would change the public AST.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterfaceMember {
    Field(super::ast::FieldDeclaration),
    Method(super::ast::MethodDeclaration),
    NestedType(Box<TypeDeclaration>),
}

/// An enum declaration. Enum constants retain their source spans and names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumDeclaration {
    pub header: TypeHeader,
    pub constants: Vec<EnumConstant>,
    pub members: Vec<ClassMember>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumConstant {
    pub name: String,
    pub annotations: Vec<Annotation>,
    pub arguments: Option<SourceSpan>,
    pub members: Vec<ClassMember>,
    pub span: SourceSpan,
}

/// A record declaration with structured record components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordDeclaration {
    pub header: TypeHeader,
    pub components: Vec<RecordComponent>,
    pub members: Vec<ClassMember>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordComponent {
    pub name: String,
    pub ty: JavaType,
    pub annotations: Vec<Annotation>,
    pub span: SourceSpan,
}

/// An annotation interface declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationDeclaration {
    pub header: TypeHeader,
    pub members: Vec<AnnotationMember>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationMember {
    pub name: String,
    pub annotations: Vec<Annotation>,
    pub return_type: JavaType,
    pub default_value: Option<SourceSpan>,
    pub span: SourceSpan,
}

/// All Java type declaration forms represented by the parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeDeclaration {
    Class(super::ast::ClassDeclaration),
    Interface(InterfaceDeclaration),
    Enum(EnumDeclaration),
    Record(RecordDeclaration),
    Annotation(AnnotationDeclaration),
}

impl TypeDeclaration {
    pub fn kind(&self) -> TypeKind {
        match self {
            Self::Class(_) => TypeKind::Class,
            Self::Interface(_) => TypeKind::Interface,
            Self::Enum(_) => TypeKind::Enum,
            Self::Record(_) => TypeKind::Record,
            Self::Annotation(_) => TypeKind::Annotation,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Class(value) => &value.name,
            Self::Interface(value) => &value.header.name,
            Self::Enum(value) => &value.header.name,
            Self::Record(value) => &value.header.name,
            Self::Annotation(value) => &value.header.name,
        }
    }
}
