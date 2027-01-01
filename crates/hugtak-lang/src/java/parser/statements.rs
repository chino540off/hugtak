//! Statements and blocks, including local variable declarations.

use super::*;
use super::{annotations::*, expressions::*, types::*};

pub(super) fn parse_block(pair: Pair<Rule>) -> BlockStatement {
    let source_span = span(&pair);
    let mut statements = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::block
            | Rule::local_variable_declaration
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::yield_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => statements.push(parse_statement(child)),
            _ => {}
        }
    }
    BlockStatement {
        statements,
        span: source_span,
    }
}

pub(super) fn parse_statement(pair: Pair<Rule>) -> Statement {
    match pair.as_rule() {
        Rule::block => Statement::Block(parse_block(pair)),
        Rule::local_variable_declaration => {
            Statement::LocalVariableDeclaration(parse_local_variable_declaration(pair))
        }
        Rule::empty_statement => Statement::Empty(EmptyStatement { span: span(&pair) }),
        Rule::expression_statement => {
            let statement_span = span(&pair);
            let expression_pair = pair
                .into_inner()
                .find(|part| part.as_rule() == Rule::statement_expression)
                .expect("expression statement has an expression");
            let expression = span(&expression_pair);
            let expression_ast = expression_pair
                .into_inner()
                .next()
                .map(parse_expression_node);
            Statement::Expression(ExpressionStatement {
                expression,
                expression_ast,
                span: statement_span,
            })
        }
        Rule::if_statement => Statement::If(parse_if_statement(pair)),
        Rule::while_statement => Statement::While(parse_while_statement(pair)),
        Rule::do_while_statement => Statement::DoWhile(parse_do_while_statement(pair)),
        Rule::for_statement => Statement::For(parse_for_statement(pair)),
        Rule::enhanced_for_statement => Statement::EnhancedFor(parse_enhanced_for_statement(pair)),
        Rule::break_statement => Statement::Break(parse_jump_statement(pair)),
        Rule::continue_statement => Statement::Continue(parse_jump_statement(pair)),
        Rule::labeled_statement => Statement::Labeled(parse_labeled_statement(pair)),
        Rule::return_statement => Statement::Return(parse_return_statement(pair)),
        Rule::throw_statement => Statement::Throw(parse_throw_statement(pair)),
        Rule::yield_statement => Statement::Yield(parse_yield_statement(pair)),
        Rule::assert_statement => Statement::Assert(parse_assert_statement(pair)),
        Rule::try_statement | Rule::try_with_resources_statement => {
            Statement::Try(parse_try_statement(pair))
        }
        Rule::synchronized_statement => Statement::Synchronized(parse_synchronized_statement(pair)),
        Rule::switch_statement => Statement::Switch(parse_switch_statement(pair)),
        _ => unreachable!("only supported statement rules are passed here"),
    }
}

pub(super) fn parse_switch_statement(pair: Pair<Rule>) -> SwitchStatement {
    let source_span = span(&pair);
    let mut selector = None;
    let mut selector_ast = None;
    let mut cases = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                selector = Some(span(&child));
                selector_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::switch_block => {
                for group in child.into_inner() {
                    if group.as_rule() == Rule::switch_group {
                        cases.push(parse_switch_case(group));
                    }
                }
            }
            _ => {}
        }
    }
    SwitchStatement {
        selector: selector.expect("switch statement has a selector"),
        selector_ast,
        cases,
        span: source_span,
    }
}

pub(super) fn parse_switch_case(pair: Pair<Rule>) -> SwitchCase {
    let source_span = span(&pair);
    let mut labels = Vec::new();
    let mut statements = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::switch_label_rule | Rule::switch_label_colon => {
                labels.push(parse_switch_label(child));
            }
            Rule::local_variable_declaration
            | Rule::block
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::empty_statement
            | Rule::expression_statement => statements.push(parse_statement(child)),
            _ => {}
        }
    }
    SwitchCase {
        labels,
        statements,
        span: source_span,
    }
}

pub(super) fn parse_switch_label(pair: Pair<Rule>) -> SwitchLabel {
    let source_span = span(&pair);
    let is_default = pair.as_str().trim_start().starts_with("default");
    let is_rule = pair.as_str().contains("->");
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::switch_label_text);
    let expression = expression_pair.as_ref().map(span);
    let expression_ast = expression_pair
        .and_then(|child| child.into_inner().next())
        .map(parse_expression_node);
    SwitchLabel {
        expression,
        expression_ast,
        is_default,
        is_rule,
        span: source_span,
    }
}

pub(super) fn parse_synchronized_statement(pair: Pair<Rule>) -> SynchronizedStatement {
    let source_span = span(&pair);
    let mut expression = None;
    let mut expression_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                expression = Some(span(&child));
                expression_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block => body = Some(parse_block(child)),
            _ => {}
        }
    }
    SynchronizedStatement {
        expression: expression.expect("synchronized statement has an expression"),
        expression_ast,
        body: body.expect("synchronized statement has a block"),
        span: source_span,
    }
}

pub(super) fn parse_try_statement(pair: Pair<Rule>) -> TryStatement {
    let source_span = span(&pair);
    let mut resources = Vec::new();
    let mut body = None;
    let mut catches = Vec::new();
    let mut finally_block = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::resource_list => {
                resources = child
                    .into_inner()
                    .filter(|part| part.as_rule() == Rule::resource)
                    .map(|part| span(&part))
                    .collect();
            }
            Rule::block if body.is_none() => body = Some(parse_block(child)),
            Rule::catch_clause => {
                let catch_span = span(&child);
                let mut parameter = None;
                let mut catch_body = None;
                for part in child.into_inner() {
                    match part.as_rule() {
                        Rule::catch_parameter => parameter = Some(span(&part)),
                        Rule::block => catch_body = Some(parse_block(part)),
                        _ => {}
                    }
                }
                catches.push(CatchClause {
                    parameter: parameter.expect("catch clause has a parameter"),
                    body: catch_body.expect("catch clause has a body"),
                    span: catch_span,
                });
            }
            Rule::finally_clause => {
                finally_block = child
                    .into_inner()
                    .find(|part| part.as_rule() == Rule::block)
                    .map(parse_block);
            }
            _ => {}
        }
    }
    TryStatement {
        resources,
        body: body.expect("try statement has a body"),
        catches,
        finally_block,
        span: source_span,
    }
}

pub(super) fn parse_return_statement(pair: Pair<Rule>) -> ReturnStatement {
    let source_span = span(&pair);
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::statement_expression);
    let expression = expression_pair.as_ref().map(span);
    let expression_ast = expression_pair
        .and_then(|child| child.into_inner().next())
        .map(parse_expression_node);
    ReturnStatement {
        expression,
        expression_ast,
        span: source_span,
    }
}

pub(super) fn parse_throw_statement(pair: Pair<Rule>) -> ThrowStatement {
    let source_span = span(&pair);
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::statement_expression)
        .expect("throw statement has an expression");
    let expression = span(&expression_pair);
    let expression_ast = expression_pair
        .into_inner()
        .next()
        .map(parse_expression_node);
    ThrowStatement {
        expression,
        expression_ast,
        span: source_span,
    }
}

pub(super) fn parse_assert_statement(pair: Pair<Rule>) -> AssertStatement {
    let source_span = span(&pair);
    let mut expressions = pair
        .into_inner()
        .filter(|child| child.as_rule() == Rule::statement_expression);
    let expression_pair = expressions
        .next()
        .expect("assert statement has a condition");
    let expression = span(&expression_pair);
    let expression_ast = expression_pair
        .into_inner()
        .next()
        .map(parse_expression_node);
    let detail_pair = expressions.next();
    let detail = detail_pair.as_ref().map(span);
    let expression = detail
        .map(|detail| SourceSpan {
            start: expression.start,
            end: detail.end,
        })
        .unwrap_or(expression);
    let detail_ast = detail_pair
        .and_then(|child| child.into_inner().next())
        .map(parse_expression_node);
    AssertStatement {
        expression,
        expression_ast,
        detail,
        detail_ast,
        span: source_span,
    }
}

pub(super) fn parse_jump_statement(pair: Pair<Rule>) -> JumpStatement {
    let source_span = span(&pair);
    let label = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::identifier)
        .map(|child| child.as_str().to_owned());
    JumpStatement {
        label,
        span: source_span,
    }
}

pub(super) fn parse_labeled_statement(pair: Pair<Rule>) -> LabeledStatement {
    let source_span = span(&pair);
    let mut label = String::new();
    let mut statement = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::identifier => label = child.as_str().to_owned(),
            Rule::block
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => statement = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    LabeledStatement {
        label,
        statement: statement.expect("labeled statement has a body"),
        span: source_span,
    }
}

pub(super) fn parse_for_statement(pair: Pair<Rule>) -> ForStatement {
    let source_span = span(&pair);
    let mut initializer = None;
    let mut initializer_declaration = None;
    let mut initializer_asts = Vec::new();
    let mut condition = None;
    let mut condition_ast = None;
    let mut update = None;
    let mut update_asts = Vec::new();
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::for_init if !child.as_str().trim().is_empty() => {
                initializer = Some(span(&child));
                if let Some(initializer_pair) = child.into_inner().next() {
                    match initializer_pair.as_rule() {
                        Rule::local_variable_declaration_for => {
                            initializer_declaration =
                                Some(parse_local_variable_declaration_inner(initializer_pair));
                        }
                        Rule::for_init_expression => {
                            initializer_asts = initializer_pair
                                .into_inner()
                                .map(parse_expression_node)
                                .collect();
                        }
                        _ => {}
                    }
                }
            }
            Rule::for_condition if !child.as_str().trim().is_empty() => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::for_update if !child.as_str().trim().is_empty() => {
                update = Some(span(&child));
                update_asts = child.into_inner().map(parse_expression_node).collect();
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    ForStatement {
        initializer,
        initializer_declaration,
        initializer_asts,
        condition,
        condition_ast,
        update,
        update_asts,
        body: body.expect("for statement has a body"),
        span: source_span,
    }
}

pub(super) fn parse_enhanced_for_statement(pair: Pair<Rule>) -> EnhancedForStatement {
    let source_span = span(&pair);
    let mut variable = None;
    let mut iterable = None;
    let mut iterable_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::enhanced_for_variable => variable = Some(span(&child)),
            Rule::condition_text => {
                iterable = Some(span(&child));
                iterable_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    EnhancedForStatement {
        variable: variable.expect("enhanced for statement has a variable"),
        iterable: iterable.expect("enhanced for statement has an iterable"),
        iterable_ast,
        body: body.expect("enhanced for statement has a body"),
        span: source_span,
    }
}

pub(super) fn parse_while_statement(pair: Pair<Rule>) -> WhileStatement {
    let source_span = span(&pair);
    let mut condition = None;
    let mut condition_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    WhileStatement {
        condition: condition.expect("while statement has a condition"),
        condition_ast,
        body: body.expect("while statement has a body"),
        span: source_span,
    }
}

pub(super) fn parse_do_while_statement(pair: Pair<Rule>) -> DoWhileStatement {
    let source_span = span(&pair);
    let mut condition = None;
    let mut condition_ast = None;
    let mut body = None;
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => body = Some(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    DoWhileStatement {
        body: body.expect("do-while statement has a body"),
        condition: condition.expect("do-while statement has a condition"),
        condition_ast,
        span: source_span,
    }
}

pub(super) fn parse_if_statement(pair: Pair<Rule>) -> IfStatement {
    let source_span = span(&pair);
    let mut condition = None;
    let mut condition_ast = None;
    let mut branches = Vec::new();
    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::condition_text => {
                condition = Some(span(&child));
                condition_ast = child.into_inner().next().map(parse_expression_node);
            }
            Rule::block
            | Rule::if_statement
            | Rule::while_statement
            | Rule::do_while_statement
            | Rule::enhanced_for_statement
            | Rule::for_statement
            | Rule::labeled_statement
            | Rule::break_statement
            | Rule::continue_statement
            | Rule::return_statement
            | Rule::throw_statement
            | Rule::assert_statement
            | Rule::try_with_resources_statement
            | Rule::try_statement
            | Rule::synchronized_statement
            | Rule::switch_statement
            | Rule::empty_statement
            | Rule::expression_statement => branches.push(Box::new(parse_statement(child))),
            _ => {}
        }
    }
    let mut branches = branches.into_iter();
    IfStatement {
        condition: condition.expect("if statement has a condition"),
        condition_ast,
        then_branch: branches.next().expect("if statement has a then branch"),
        else_branch: branches.next(),
        span: source_span,
    }
}

pub(super) fn parse_local_variable_declaration(pair: Pair<Rule>) -> LocalVariableDeclaration {
    parse_local_variable_declaration_inner(pair)
}

pub(super) fn parse_local_variable_declaration_inner(pair: Pair<Rule>) -> LocalVariableDeclaration {
    let source_span = span(&pair);
    let mut type_name = String::new();
    let mut ty = None;
    let mut annotations = Vec::new();
    let mut modifiers = Vec::new();
    let mut declarators = Vec::new();

    for child in pair.into_inner() {
        match child.as_rule() {
            Rule::variable_modifiers => {
                for modifier in child.into_inner() {
                    match modifier.as_rule() {
                        Rule::annotation => annotations.push(parse_annotation(modifier)),
                        Rule::parameter_modifier if modifier.as_str() == "final" => {
                            modifiers.push(Modifier::Final);
                        }
                        _ => {}
                    }
                }
            }
            Rule::type_name => {
                type_name = child.as_str().trim().to_owned();
                ty = Some(parse_java_type(child));
            }
            Rule::local_variable_declarator => {
                let declarator_span = span(&child);
                let mut name = String::new();
                let mut initializer = None;
                let mut initializer_ast = None;
                for part in child.into_inner() {
                    match part.as_rule() {
                        Rule::identifier => name = part.as_str().to_owned(),
                        Rule::local_variable_initializer => {
                            let expression =
                                part.into_inner().next().expect("initializer expression");
                            initializer = Some(span(&expression));
                            initializer_ast = Some(parse_expression_node(expression));
                        }
                        _ => {}
                    }
                }
                declarators.push(VariableDeclarator {
                    name,
                    initializer,
                    initializer_ast,
                    span: declarator_span,
                });
            }
            _ => {}
        }
    }

    LocalVariableDeclaration {
        is_var: type_name == "var",
        type_name,
        ty: ty.expect("local variable declaration has a type"),
        annotations,
        modifiers,
        declarators,
        span: source_span,
    }
}

pub(super) fn parse_yield_statement(pair: Pair<Rule>) -> YieldStatement {
    let source_span = span(&pair);
    let expression_pair = pair
        .into_inner()
        .find(|child| child.as_rule() == Rule::assignment_expression)
        .expect("yield statement has an expression");
    let expression = span(&expression_pair);
    let expression_ast = expression_pair
        .into_inner()
        .next()
        .map(parse_expression_node);
    YieldStatement {
        expression,
        expression_ast,
        span: source_span,
    }
}
