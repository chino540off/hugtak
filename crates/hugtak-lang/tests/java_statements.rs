#![cfg(feature = "java")]

use std::ops::ControlFlow;

use hugtak_lang::java::{
    BlockStatement, ClassMember, ExpressionKind, JavaAstPrinterOptions, JavaVisitor,
    LocalVariableDeclaration, Statement, TypeDeclaration, parse, print_java_ast,
    walk_block_statement, walk_compilation_unit, walk_statement,
};

#[test]
fn parses_method_blocks_and_nested_blocks_with_original_spans() {
    let source = "class Example { void run() { { int value = 1; { value++; } } } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };

    let body = method.body_ast.as_ref().expect("method body AST");
    assert_eq!(body.span, method.body.unwrap());
    assert_eq!(
        body.span.as_str(source),
        "{ { int value = 1; { value++; } } }"
    );
    assert_eq!(body.statements.len(), 1);

    let outer = match &body.statements[0] {
        Statement::Block(block) => block,
        _ => panic!("expected nested block"),
    };
    assert_eq!(outer.statements.len(), 2);
    let inner = match &outer.statements[1] {
        Statement::Block(block) => block,
        _ => panic!("expected nested block"),
    };
    assert_eq!(inner.statements.len(), 1);
    assert!(matches!(inner.statements[0], Statement::Expression(_)));
    assert_eq!(inner.span.as_str(source), "{ value++; }");
}

#[derive(Default)]
struct BlockRecorder(Vec<BlockStatement>);

impl JavaVisitor for BlockRecorder {
    type Break = ();

    fn visit_block_statement(&mut self, node: &BlockStatement) -> ControlFlow<()> {
        self.0.push(node.clone());
        hugtak_lang::java::walk_block_statement(self, node)
    }

    fn visit_statement(&mut self, node: &Statement) -> ControlFlow<()> {
        hugtak_lang::java::walk_statement(self, node)
    }
}

#[test]
fn visitor_traverses_method_constructor_and_initializer_blocks() {
    let unit =
        parse("class Example { static { { } } { { } } Example() { { } } void run() { { } } }")
            .unwrap();
    let mut visitor = BlockRecorder::default();
    assert_eq!(
        walk_compilation_unit(&mut visitor, &unit),
        ControlFlow::Continue(())
    );

    // Four body blocks and four nested blocks, visited in source order.
    assert_eq!(visitor.0.len(), 8);
    assert!(
        visitor
            .0
            .windows(2)
            .all(|pair| pair[0].span.start < pair[1].span.start)
    );
}

#[test]
fn structural_printer_includes_block_nodes_and_spans() {
    let unit = parse("class Example { void run() { { } } }").unwrap();
    let output = print_java_ast(
        &unit,
        JavaAstPrinterOptions {
            show_spans: true,
            show_source_fragments: false,
        },
    );
    assert_eq!(output.matches("BlockStatement").count(), 2);
    assert!(output.contains("BlockStatement @"));
}

#[test]
fn parses_local_variable_declarations_and_multiple_declarators() {
    let source = "class Example { void run() { final int first = call(1, 2), second = new int[] { 3, 4 }; } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let body = method.body_ast.as_ref().unwrap();
    let Statement::LocalVariableDeclaration(declaration) = &body.statements[0] else {
        panic!("expected local variable declaration");
    };

    assert_eq!(declaration.type_name, "int");
    assert_eq!(declaration.modifiers, [hugtak_lang::java::Modifier::Final]);
    assert_eq!(
        declaration
            .declarators
            .iter()
            .map(|value| value.name.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert_eq!(
        declaration.declarators[0]
            .initializer
            .unwrap()
            .as_str(source)
            .trim(),
        "call(1, 2)"
    );
    assert_eq!(
        declaration.declarators[1]
            .initializer
            .unwrap()
            .as_str(source)
            .trim(),
        "new int[] { 3, 4 }"
    );
}

#[derive(Default)]
struct LocalVariableRecorder(Vec<String>);

impl JavaVisitor for LocalVariableRecorder {
    type Break = ();

    fn visit_local_variable_declaration(
        &mut self,
        node: &LocalVariableDeclaration,
    ) -> ControlFlow<()> {
        self.0.push(format!("declaration:{}", node.type_name));
        hugtak_lang::java::walk_local_variable_declaration(self, node)
    }

    fn visit_variable_declarator(
        &mut self,
        node: &hugtak_lang::java::VariableDeclarator,
    ) -> ControlFlow<()> {
        self.0.push(format!("variable:{}", node.name));
        ControlFlow::Continue(())
    }
}

#[test]
fn visitor_traverses_local_variables_in_source_order() {
    let unit = parse("class Example { void run() { int first, second; } }").unwrap();
    let mut visitor = LocalVariableRecorder::default();
    assert_eq!(
        walk_compilation_unit(&mut visitor, &unit),
        ControlFlow::Continue(())
    );
    assert_eq!(
        visitor.0,
        ["declaration:int", "variable:first", "variable:second"]
    );
}

#[test]
fn structural_printer_includes_local_variable_declarators() {
    let unit = parse("class Example { void run() { int first = 1, second = 2; } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("LocalVariableDeclaration type=int"));
    assert!(output.contains("VariableDeclarator first"));
    assert!(output.contains("VariableDeclarator second"));
}

#[test]
fn marks_var_local_variable_declarations_as_inferred() {
    let unit = parse("class Example { void run() { var inferred = 1; } }").unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let Statement::LocalVariableDeclaration(declaration) =
        &method.body_ast.as_ref().unwrap().statements[0]
    else {
        panic!("expected local variable declaration");
    };

    assert_eq!(declaration.type_name, "var");
    assert!(declaration.is_var);
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("inferred=true"));
}

#[test]
fn parses_expression_and_empty_statements_in_source_order() {
    let source = "class Example { void run() { call(); ; value = 2; } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let statements = &method.body_ast.as_ref().unwrap().statements;

    assert_eq!(statements.len(), 3);
    let hugtak_lang::java::Statement::Expression(first) = &statements[0] else {
        panic!("expected expression statement");
    };
    assert_eq!(first.expression.as_str(source).trim(), "call()");
    assert!(matches!(
        statements[1],
        hugtak_lang::java::Statement::Empty(_)
    ));
    let hugtak_lang::java::Statement::Expression(last) = &statements[2] else {
        panic!("expected expression statement");
    };
    assert_eq!(last.expression.as_str(source).trim(), "value = 2");
}

#[test]
fn structural_printer_distinguishes_expression_and_empty_statements() {
    let unit = parse("class Example { void run() { call(); ; } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("ExpressionStatement"));
    assert!(output.contains("EmptyStatement"));
}

#[test]
fn parses_if_else_statements_and_nested_condition_delimiters() {
    let source = "class Example { void run() { if (ready && check(1, (2 + 3))) call(); else { callAgain(); } } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let hugtak_lang::java::Statement::If(statement) =
        &method.body_ast.as_ref().unwrap().statements[0]
    else {
        panic!("expected if statement");
    };

    assert_eq!(
        statement.condition.as_str(source).trim(),
        "ready && check(1, (2 + 3))"
    );
    assert!(matches!(
        statement.then_branch.as_ref(),
        hugtak_lang::java::Statement::Expression(_)
    ));
    assert!(matches!(
        statement.else_branch.as_deref(),
        Some(hugtak_lang::java::Statement::Block(_))
    ));
}

#[test]
fn structural_printer_includes_if_else_nodes() {
    let unit =
        parse("class Example { void run() { if (ready) call(); else callAgain(); } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("IfStatement"));
}

#[test]
fn parses_while_and_do_while_loops() {
    let source = "class Example { void run() { while (ready && check()) tick(); do { tickAgain(); } while (again); } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let statements = &method.body_ast.as_ref().unwrap().statements;

    assert_eq!(statements.len(), 2);
    let hugtak_lang::java::Statement::While(while_loop) = &statements[0] else {
        panic!("expected while statement");
    };
    assert_eq!(
        while_loop.condition.as_str(source).trim(),
        "ready && check()"
    );
    let hugtak_lang::java::Statement::DoWhile(do_loop) = &statements[1] else {
        panic!("expected do-while statement");
    };
    assert_eq!(do_loop.condition.as_str(source).trim(), "again");
    assert!(matches!(
        do_loop.body.as_ref(),
        hugtak_lang::java::Statement::Block(_)
    ));
}

#[test]
fn structural_printer_distinguishes_while_loop_forms() {
    let unit =
        parse("class Example { void run() { while (ready) tick(); do tick(); while (again); } }")
            .unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("WhileStatement"));
    assert!(output.contains("DoWhileStatement"));
}

#[test]
fn parses_traditional_and_enhanced_for_loops() {
    let source = "class Example { void run() { for (int i = 0; i < limit; i++) tick(i); for (Item item : items) visit(item); } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let statements = &method.body_ast.as_ref().unwrap().statements;

    assert_eq!(statements.len(), 2);
    let hugtak_lang::java::Statement::For(traditional) = &statements[0] else {
        panic!("expected traditional for statement");
    };
    assert_eq!(
        traditional.initializer.unwrap().as_str(source).trim(),
        "int i = 0"
    );
    assert_eq!(
        traditional.condition.unwrap().as_str(source).trim(),
        "i < limit"
    );
    assert_eq!(traditional.update.unwrap().as_str(source).trim(), "i++");

    let hugtak_lang::java::Statement::EnhancedFor(enhanced) = &statements[1] else {
        panic!("expected enhanced for statement");
    };
    assert_eq!(enhanced.variable.as_str(source).trim(), "Item item");
    assert_eq!(enhanced.iterable.as_str(source).trim(), "items");
}

#[test]
fn parses_var_in_traditional_and_enhanced_for_loop_variables() {
    let source = "class Example { void run() { for (var i = 0; i < limit; i++) tick(i); for (var item : items) visit(item); } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let statements = &method.body_ast.as_ref().unwrap().statements;

    let hugtak_lang::java::Statement::For(traditional) = &statements[0] else {
        panic!("expected traditional for statement");
    };
    let declaration = traditional
        .initializer_declaration
        .as_ref()
        .expect("for initializer should be a local variable declaration");
    assert_eq!(declaration.type_name, "var");
    assert!(declaration.is_var);

    let hugtak_lang::java::Statement::EnhancedFor(enhanced) = &statements[1] else {
        panic!("expected enhanced for statement");
    };
    assert_eq!(enhanced.variable.as_str(source).trim(), "var item");
}

#[test]
fn structural_printer_distinguishes_for_loop_forms() {
    let unit = parse(
        "class Example { void run() { for (;;) tick(); for (Item item : items) visit(item); } }",
    )
    .unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("ForStatement"));
    assert!(output.contains("EnhancedForStatement"));
}

#[test]
fn parses_labeled_break_and_continue_statements() {
    let source = "class Example { void run() { outer: while (ready) { if (skip) continue outer; break; } } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let hugtak_lang::java::Statement::Labeled(labeled) =
        &method.body_ast.as_ref().unwrap().statements[0]
    else {
        panic!("expected labeled statement");
    };
    assert_eq!(labeled.label, "outer");
    let hugtak_lang::java::Statement::While(loop_statement) = labeled.statement.as_ref() else {
        panic!("expected while statement");
    };
    let hugtak_lang::java::Statement::Block(block) = loop_statement.body.as_ref() else {
        panic!("expected loop body block");
    };
    let hugtak_lang::java::Statement::If(if_statement) = &block.statements[0] else {
        panic!("expected if statement");
    };
    let hugtak_lang::java::Statement::Continue(continue_statement) =
        if_statement.then_branch.as_ref()
    else {
        panic!("expected continue statement");
    };
    assert_eq!(continue_statement.label.as_deref(), Some("outer"));
    let hugtak_lang::java::Statement::Break(break_statement) = &block.statements[1] else {
        panic!("expected break statement");
    };
    assert_eq!(break_statement.label, None);
}

#[test]
fn structural_printer_distinguishes_jump_and_labeled_statements() {
    let unit = parse("class Example { void run() { outer: while (ready) break outer; } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("LabeledStatement outer"));
    assert!(output.contains("BreakStatement label=Some(\"outer\")"));
}

#[test]
fn parses_return_throw_and_assert_statements() {
    let source = "class Example { Object run() { return; return value; throw new Error(); assert valid : message; } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let statements = &method.body_ast.as_ref().unwrap().statements;

    assert_eq!(statements.len(), 4);
    let hugtak_lang::java::Statement::Return(empty_return) = &statements[0] else {
        panic!("expected return statement");
    };
    assert!(empty_return.expression.is_none());
    let hugtak_lang::java::Statement::Return(value_return) = &statements[1] else {
        panic!("expected return statement");
    };
    assert_eq!(
        value_return.expression.unwrap().as_str(source).trim(),
        "value"
    );
    let hugtak_lang::java::Statement::Throw(throw_statement) = &statements[2] else {
        panic!("expected throw statement");
    };
    assert_eq!(
        throw_statement.expression.as_str(source).trim(),
        "new Error()"
    );
    let hugtak_lang::java::Statement::Assert(assert_statement) = &statements[3] else {
        panic!("expected assert statement");
    };
    assert_eq!(
        assert_statement.expression.as_str(source).trim(),
        "valid : message"
    );
}

#[test]
fn structural_printer_includes_return_throw_and_assert_statements() {
    let unit =
        parse("class Example { void run() { return; throw problem; assert valid; } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("ReturnStatement"));
    assert!(output.contains("ThrowStatement"));
    assert!(output.contains("AssertStatement"));
}

#[test]
fn parses_try_catch_and_finally_blocks() {
    let source = "class Example { void run() { try { work(); } catch (IOException | SQLException error) { recover(); } finally { cleanup(); } } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let hugtak_lang::java::Statement::Try(statement) =
        &method.body_ast.as_ref().unwrap().statements[0]
    else {
        panic!("expected try statement");
    };

    assert_eq!(statement.catches.len(), 1);
    assert_eq!(
        statement.catches[0].parameter.as_str(source).trim(),
        "IOException | SQLException error"
    );
    assert!(statement.finally_block.is_some());
    assert_eq!(statement.body.statements.len(), 1);
    assert_eq!(statement.catches[0].body.statements.len(), 1);
}

#[test]
fn structural_printer_includes_try_catch_finally_nodes() {
    let unit = parse("class Example { void run() { try { work(); } catch (Error error) { recover(); } finally { cleanup(); } } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("TryStatement"));
    assert!(output.contains("CatchClause"));
}

#[test]
fn parses_try_with_multiple_resources() {
    let source = "class Example { void run() { try (InputStream first = open(); Reader second = reader();) { work(); } catch (IOException error) { recover(); } finally { cleanup(); } } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let hugtak_lang::java::Statement::Try(statement) =
        &method.body_ast.as_ref().unwrap().statements[0]
    else {
        panic!("expected try statement");
    };

    assert_eq!(statement.resources.len(), 2);
    assert_eq!(
        statement.resources[0].as_str(source).trim(),
        "InputStream first = open()"
    );
    assert_eq!(
        statement.resources[1].as_str(source).trim(),
        "Reader second = reader()"
    );
    assert_eq!(statement.catches.len(), 1);
    assert!(statement.finally_block.is_some());
}

#[test]
fn structural_printer_includes_try_resources() {
    let unit =
        parse("class Example { void run() { try (var resource = open()) { work(); } } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("TryStatement resources="));
}

#[test]
fn parses_synchronized_statements() {
    let source = "class Example { void run() { synchronized (lock) { work(); } } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let hugtak_lang::java::Statement::Synchronized(statement) =
        &method.body_ast.as_ref().unwrap().statements[0]
    else {
        panic!("expected synchronized statement");
    };

    assert_eq!(statement.expression.as_str(source).trim(), "lock");
    assert_eq!(statement.body.statements.len(), 1);
}

#[test]
fn structural_printer_includes_synchronized_statements() {
    let unit = parse("class Example { void run() { synchronized (lock) { work(); } } }").unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("SynchronizedStatement"));
}

#[test]
fn parses_switch_statement_colon_groups_and_arrow_rules() {
    let source = "class Example { void run() { switch (value) { case 1: case 2: work(); break; case 3 -> { other(); } default -> fallback(); } } }";
    let unit = parse(source).unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };
    let hugtak_lang::java::Statement::Switch(statement) =
        &method.body_ast.as_ref().unwrap().statements[0]
    else {
        panic!("expected switch statement");
    };

    assert_eq!(statement.selector.as_str(source).trim(), "value");
    assert_eq!(statement.cases.len(), 3);
    assert_eq!(statement.cases[0].labels.len(), 2);
    assert!(statement.cases[0].labels.iter().all(|label| !label.is_rule));
    assert!(statement.cases[1].labels[0].is_rule);
    assert!(statement.cases[2].labels[0].is_default);
    assert!(statement.cases[2].labels[0].is_rule);
}

#[test]
fn structural_printer_includes_switch_cases_and_labels() {
    let unit = parse(
        "class Example { void run() { switch (value) { case 1: work(); default -> done(); } } }",
    )
    .unwrap();
    let output = print_java_ast(&unit, JavaAstPrinterOptions::default());
    assert!(output.contains("SwitchStatement"));
    assert!(output.contains("SwitchCase"));
    assert!(output.contains("SwitchLabel"));
}

#[test]
fn rejects_switch_rules_without_a_body() {
    assert!(parse("class Example { void run() { switch (value) { case 1 -> } } }").is_err());
}

#[test]
fn rejects_incomplete_control_statements() {
    for source in [
        "class Example { void run() { if (ready) } }",
        "class Example { void run() { while (ready) } }",
        "class Example { void run() { for (;;) } }",
        "class Example { void run() { try { work(); } catch (Error error) } }",
        "class Example { void run() { return value } }",
    ] {
        assert!(parse(source).is_err(), "unexpectedly accepted {source:?}");
    }
}

#[derive(Default)]
struct StatementRecorder(Vec<&'static str>);

impl JavaVisitor for StatementRecorder {
    type Break = ();

    fn visit_statement(&mut self, node: &Statement) -> ControlFlow<()> {
        self.0.push(match node {
            Statement::Block(_) => "block",
            Statement::LocalVariableDeclaration(_) => "local",
            Statement::Empty(_) => "empty",
            Statement::Expression(_) => "expression",
            Statement::If(_) => "if",
            Statement::While(_) => "while",
            Statement::DoWhile(_) => "do-while",
            Statement::For(_) => "for",
            Statement::EnhancedFor(_) => "enhanced-for",
            Statement::Break(_) => "break",
            Statement::Continue(_) => "continue",
            Statement::Labeled(_) => "labeled",
            Statement::Return(_) => "return",
            Statement::Throw(_) => "throw",
            Statement::Assert(_) => "assert",
            Statement::Try(_) => "try",
            Statement::Synchronized(_) => "synchronized",
            Statement::Switch(_) => "switch",
            Statement::Yield(_) => "yield",
        });
        walk_statement(self, node)
    }
}

#[test]
fn visitor_traverses_nested_statements_in_source_order() {
    let unit = parse(
        "class Example { void run() { if (ready) while (active) break; else for (;;) continue; } }",
    )
    .unwrap();
    let hugtak_lang::java::TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };

    let mut recorder = StatementRecorder::default();
    let result = walk_block_statement(
        &mut recorder,
        method.body_ast.as_ref().expect("method body AST"),
    );

    assert_eq!(result, ControlFlow::Continue(()));
    assert_eq!(recorder.0, ["if", "while", "break", "for", "continue"]);
}

#[test]
fn parses_typed_expressions_in_statement_contexts() {
    let source = "class Example { int run(int value) { int copy = value + 1; if (copy > 1) return compute(copy); return copy; } }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method");
    };
    let body = method.body_ast.as_ref().expect("method body AST");

    let Statement::LocalVariableDeclaration(local) = &body.statements[0] else {
        panic!("expected local declaration");
    };
    assert!(matches!(
        local.declarators[0]
            .initializer_ast
            .as_ref()
            .map(|value| &value.kind),
        Some(ExpressionKind::Binary { .. })
    ));

    let Statement::If(if_statement) = &body.statements[1] else {
        panic!("expected if statement");
    };
    assert!(matches!(
        if_statement.condition_ast.as_ref().map(|value| &value.kind),
        Some(ExpressionKind::Binary { .. })
    ));
    let Statement::Return(return_statement) = if_statement.then_branch.as_ref() else {
        panic!("expected return branch");
    };
    assert!(matches!(
        return_statement
            .expression_ast
            .as_ref()
            .map(|value| &value.kind),
        Some(ExpressionKind::MethodInvocation { .. })
    ));
}

#[test]
fn parses_for_loop_condition_and_update_expressions() {
    let unit = parse("class Example { void run() { for (int i = 0; i < 10; i++) {} } }").unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method");
    };
    let Statement::For(for_statement) = &method.body_ast.as_ref().unwrap().statements[0] else {
        panic!("expected for statement");
    };
    assert!(matches!(
        for_statement
            .condition_ast
            .as_ref()
            .map(|value| &value.kind),
        Some(ExpressionKind::Binary { .. })
    ));
    assert!(matches!(
        for_statement.update_asts.first().map(|value| &value.kind),
        Some(ExpressionKind::Postfix { .. })
    ));
}

#[test]
fn parses_for_initializer_and_update_expression_lists() {
    let unit = parse(
        "class Example { void run() { for (first = 0, second = 1; first < 10; first++, second--) {} } }",
    )
    .unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method");
    };
    let Statement::For(for_statement) = &method.body_ast.as_ref().unwrap().statements[0] else {
        panic!("expected for statement");
    };
    assert_eq!(for_statement.initializer_asts.len(), 2);
    assert_eq!(for_statement.update_asts.len(), 2);
    assert!(matches!(
        for_statement.initializer_asts[0].kind,
        ExpressionKind::Assignment { .. }
    ));
}

#[test]
fn parses_local_variable_declaration_in_for_initializer() {
    let unit = parse("class Example { void run() { for (int i = 0; i < 10; i++) {} } }").unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method");
    };
    let Statement::For(for_statement) = &method.body_ast.as_ref().unwrap().statements[0] else {
        panic!("expected for statement");
    };
    let declaration = for_statement
        .initializer_declaration
        .as_ref()
        .expect("for initializer declaration");
    assert_eq!(declaration.declarators[0].name, "i");
    assert!(declaration.declarators[0].initializer_ast.is_some());
}

#[test]
fn parses_typed_expressions_in_switch_statement_labels() {
    let unit = parse(
        "class Example { void run(int value) { switch (value) { case value + 1 -> work(); default -> work(); } } }",
    )
    .unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method");
    };
    let Statement::Switch(switch) = &method.body_ast.as_ref().unwrap().statements[0] else {
        panic!("expected switch statement");
    };
    assert!(matches!(
        switch.cases[0].labels[0]
            .expression_ast
            .as_ref()
            .map(|expression| &expression.kind),
        Some(ExpressionKind::Binary { .. })
    ));
}

#[test]
fn parses_unnamed_variables_in_declarations_and_parameters() {
    let source = "class Example { void accept(int _) { int _ = 1; for (int _ : values) {} try {} catch (Exception _) {} java.util.function.BiFunction<Integer, Integer, Integer> f = (_, _) -> 0; } }";
    let unit = parse(source).unwrap();
    let TypeDeclaration::Class(class) = &unit.types[0] else {
        panic!("expected class declaration");
    };
    let ClassMember::Method(method) = &class.members[0] else {
        panic!("expected method declaration");
    };

    assert_eq!(method.parameters[0].name, "_");
    let statements = &method.body_ast.as_ref().expect("method body").statements;
    let Statement::LocalVariableDeclaration(declaration) = &statements[0] else {
        panic!("expected local variable declaration");
    };
    assert_eq!(declaration.declarators[0].name, "_");
    assert!(matches!(statements[1], Statement::EnhancedFor(_)));
}
