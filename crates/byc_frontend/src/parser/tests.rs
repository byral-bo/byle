#[cfg(test)]
mod parser_tests {
    use crate::lexer::Lexer;
    use crate::parser::Parser;
    use byc_core::ast::*;

    fn parse(source: &str) -> Result<Program, String> {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize();
        let mut parser = Parser::new(tokens);
        parser.parse()
    }

    fn initializer(source: &str) -> Expr {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize();
        let mut parser = Parser::new(tokens);
        parser.parse_expr().unwrap()
    }

    fn binary(expression: &Expr) -> (BinaryOp, &Expr, &Expr) {
        let Expr::Binary {
            left,
            operator,
            right,
            ..
        } = expression
        else {
            panic!("expected binary expression, got {expression:?}")
        };
        (*operator, left, right)
    }
    // -----------------------------------------------------------------------
    // Declarations
    // -----------------------------------------------------------------------

    #[test]
    fn test_empty_program() {
        let p = parse("").unwrap();
        assert!(p.declarations.is_empty());
    }

    #[test]
    fn test_function_no_args_no_return() {
        let p = parse("fn main():\n    pass\n").unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_function_with_args_and_return() {
        let p = parse("fn add(x: i32, y: i32) i32:\n    x + y\n").unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_import_decl() {
        let p = parse("import math\n").unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_from_import() {
        let source = "from math import sqrt\n";
        match parse(source) {
            Ok(p) => assert_eq!(p.declarations.len(), 1),
            Err(e) => panic!("from_import parse failed: {}", e),
        }
    }

    // -----------------------------------------------------------------------
    // Variables and constants
    // -----------------------------------------------------------------------

    #[test]
    fn test_variable_declaration() {
        let p = parse("name = 42\n").unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_constant_declaration() {
        let p = parse("MAX_SIZE = 1024\n").unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    // -----------------------------------------------------------------------
    // Classes and structs
    // -----------------------------------------------------------------------

    #[test]
    fn test_class_with_fields() {
        let source = "\
class User:
    name: str
    age: i32
";
        let p = parse(source).unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_abstract_class() {
        let source = "\
abs class Animal:
    fn speak() str
";
        let p = parse(source).unwrap();
        assert_eq!(p.declarations.len(), 1);
        let Decl::AbstractClass(class) = &p.declarations[0] else {
            panic!("expected an abstract class");
        };
        let ClassMember::Method(method) = &class.members[0] else {
            panic!("expected an abstract method");
        };
        assert!(matches!(
            method.params.first().map(|param| &param.type_),
            Some(AstType::User { name, .. }) if name == "Animal"
        ));
    }

    #[test]
    fn implicit_receiver_uses_the_generic_declaring_class_type() {
        let program =
            parse("class Box<T: Copy>:\n    fn get() T:\n        return this.value\n").unwrap();
        let Decl::Class(class) = &program.declarations[0] else {
            panic!("expected a class declaration");
        };
        let ClassMember::Method(method) = &class.members[0] else {
            panic!("expected a class method");
        };
        assert!(matches!(
            method.params.first().map(|param| &param.type_),
            Some(AstType::Generic { name, args, .. })
                if name == "Box" && matches!(args.first(), Some(AstType::User { name, .. }) if name == "T")
        ));
        assert!(matches!(
            class.type_params.first().and_then(|parameter| parameter.constraint.as_ref()),
            Some(AstType::User { name, .. }) if name == "Copy"
        ));
    }

    #[test]
    fn test_struct() {
        let source = "\
struct Point:
    x: f64
    y: f64
";
        let p = parse(source).unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_enum() {
        let source = "\
enum Color:
    Red
    Green
    Blue
";
        let p = parse(source).unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_contract() {
        let source = "\
contract Drawable:
    fn draw()
";
        let p = parse(source).unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn class_colon_colon_syntax_parses_a_contract_name() {
        let p = parse(
            "contract Drawable:\n    fn draw()\n\nclass Circle :: Drawable:\n    fn draw():\n        pass\n",
        )
        .unwrap();
        let Decl::Class(circle) = p.declarations.last().unwrap() else {
            panic!("expected class declaration");
        };
        assert_eq!(circle.parent, None);
        assert_eq!(
            circle.contracts[0].nominal_base().map(|(name, _)| name),
            Some("Drawable")
        );
    }

    #[test]
    fn class_can_combine_parent_and_contract_list() {
        let p = parse("class Circle :: Shape, Drawable, Serializable:\n    pass\n").unwrap();
        let Decl::Class(circle) = &p.declarations[0] else {
            panic!("expected class declaration");
        };
        assert_eq!(
            circle
                .parent
                .as_ref()
                .and_then(AstType::nominal_base)
                .map(|(name, _)| name),
            Some("Shape")
        );
        assert_eq!(
            circle
                .contracts
                .iter()
                .filter_map(|base| base.nominal_base().map(|(name, _)| name))
                .collect::<Vec<_>>(),
            ["Drawable", "Serializable"]
        );
    }

    #[test]
    fn class_contracts_require_colon_colon_syntax() {
        assert!(
            parse(
                "contract Drawable:\n    fn draw()\n\nclass Circle implements Drawable:\n    pass\n"
            )
            .is_err()
        );
    }

    #[test]
    fn inheritance_base_arguments_are_preserved_in_the_ast() {
        let program =
            parse("class Base<T>:\n    pass\n\nclass Child :: Base<Wrap<i32>>:\n    pass\n")
                .unwrap();
        let Decl::Class(child) = &program.declarations[1] else {
            panic!("expected child class");
        };
        let Some(AstType::Generic { name, args, .. }) = child.parent.as_ref() else {
            panic!("expected generic parent type");
        };
        assert_eq!(name, "Base");
        assert_eq!(args.len(), 1);
        assert!(matches!(&args[0], AstType::Generic { name, .. } if name == "Wrap"));
    }

    #[test]
    fn empty_inheritance_marker_requires_a_class_or_contract_name() {
        let error = parse("class Empty :: :\n    pass\n").unwrap_err();
        assert!(error.contains("expected a class or contract name after '::'"));
    }

    #[test]
    fn inheritance_list_rejects_trailing_comma_and_duplicate_bases() {
        let trailing_comma = parse("class Empty :: Drawable,:\n    pass\n").unwrap_err();
        assert!(trailing_comma.contains("expected a base name after ','"));

        let duplicate = parse("class Repeated :: Drawable, Drawable:\n    pass\n").unwrap_err();
        assert!(duplicate.contains("duplicate base 'Drawable'"));
    }

    #[test]
    fn generic_contract_declarations_preserve_type_parameters() {
        let program = parse("contract Convert<T>:\n    fn convert(value: T) T\n").unwrap();
        let Decl::Contract(contract) = &program.declarations[0] else {
            panic!("expected contract declaration");
        };
        assert_eq!(contract.type_params.len(), 1);
        assert_eq!(contract.type_params[0].name, "T");
    }

    #[test]
    fn test_type_alias() {
        let p = parse("type Age = i32\n").unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn test_nested_generic_types_without_whitespace() {
        let p = parse("fn accept(value: Outer<Middle<Inner<i32>>>):\n    pass\n").unwrap();
        assert_eq!(p.declarations.len(), 1);
    }

    #[test]
    fn legacy_list_type_spellings_normalize_to_list_ast() {
        let p = parse("fn square(a: [i32], b: {i32}, c: list<i32>):\n    pass\n").unwrap();
        let Decl::Function(function) = &p.declarations[0] else {
            panic!("expected a function declaration");
        };
        assert!(
            function
                .params
                .iter()
                .all(|parameter| matches!(parameter.type_, AstType::List { .. }))
        );
    }

    // -----------------------------------------------------------------------
    // Statements
    // -----------------------------------------------------------------------

    #[test]
    fn test_if_statement() {
        let source = "\
fn test():\n\
    if x > 0:\n\
        print(\"pos\")\n";
        let p = parse(source).unwrap();
        assert_eq!(p.declarations.len(), 1);
        // Verify the function body exists
        if let Decl::Function(f) = &p.declarations[0] {
            assert!(f.body.is_some());
        } else {
            panic!("expected function declaration");
        }
    }

    #[test]
    fn test_if_elif_else() {
        let source = "fn test():\n    if x > 0:\n        print(\"pos\")\n    elif x < 0:\n        print(\"neg\")\n    else:\n        print(\"zero\")\n";
        match parse(source) {
            Ok(_) => {}
            Err(e) => panic!("if_elif_else parse failed: {}", e),
        }
    }

    #[test]
    fn test_while_loop() {
        let source = "\
fn test():\n\
    while running:\n\
        process()\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_destructure_assign() {
        let source = "fn test():\n    (x, y) = (1, 2)\n    print(x)\n";
        let result = parse(source);
        match &result {
            Ok(_) => {}
            Err(e) => panic!("destructure assign parse failed: {}", e),
        }
    }

    #[test]
    fn test_destructure_mut() {
        let source = "fn test():\n    (x, y) := (1, 2)\n";
        let result = parse(source);
        match &result {
            Ok(_) => {}
            Err(e) => panic!("destructure mut parse failed: {}", e),
        }
    }

    #[test]
    fn test_for_loop() {
        let source = "\
fn test():\n\
    for item in items:\n\
        print(item)\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_for_with_index() {
        let source = "\
fn test():\n\
    items: ^{str} = {\"a\"}\n\
    for i, item in items:\n\
        print(i.to_str() + \": \" + item)\n";
        // Just check parse succeeds - any deeper inspection requires body unwrap
        parse(source).expect("for with index parse failed");
    }

    #[test]
    fn test_match_statement() {
        let source = "fn test():\n    match value:\n        1:\n            print(\"one\")\n        2:\n            print(\"two\")\n";
        match parse(source) {
            Ok(_) => {}
            Err(e) => panic!("match parse failed: {}", e),
        }
    }

    #[test]
    fn test_return_with_value() {
        let source = "fn add(a: i32, b: i32) i32:\n    a + b\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_defer_statement() {
        let source = "\
fn test():\n\
    defer cleanup()\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_guard_statement() {
        let source = "fn test():\n    guard valid else:\n        return\n";
        match parse(source) {
            Ok(_) => {}
            Err(e) => panic!("guard parse failed: {}", e),
        }
    }

    #[test]
    fn test_unsafe_block() {
        let source = "\
fn test():\n\
    unsafe:\n\
        ptr = addr\n";
        assert!(parse(source).is_ok());
    }

    // -----------------------------------------------------------------------
    // Expressions
    // -----------------------------------------------------------------------

    #[test]
    fn test_binary_expression() {
        let source = "\
fn test():\n\
    x = 1 + 2 * 3\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn binary_precedence_orders_all_operator_groups() {
        let expression = initializer("a + b * c ** d");
        let (op, _, right) = binary(&expression);
        assert_eq!(op, BinaryOp::Add);
        let (op, _, right) = binary(right);
        assert_eq!(op, BinaryOp::Mul);
        let (op, _, _) = binary(right);
        assert_eq!(op, BinaryOp::Pow);

        let expression = initializer("a or b and c");
        let (op, _, right) = binary(&expression);
        assert_eq!(op, BinaryOp::Or);
        assert_eq!(binary(right).0, BinaryOp::And);

        let expression = initializer("a == b < c");
        let (op, _, right) = binary(&expression);
        assert_eq!(op, BinaryOp::Eq);
        assert_eq!(binary(right).0, BinaryOp::Lt);

        let expression = initializer("a | b ^ c & d << e + f * g");
        let (op, _, right) = binary(&expression);
        assert_eq!(op, BinaryOp::BitOr);
        let (op, _, right) = binary(right);
        assert_eq!(op, BinaryOp::BitXor);
        let (op, _, right) = binary(right);
        assert_eq!(op, BinaryOp::BitAnd);
        let (op, _, right) = binary(right);
        assert_eq!(op, BinaryOp::Shl);
        let (op, _, right) = binary(right);
        assert_eq!(op, BinaryOp::Add);
        assert_eq!(binary(right).0, BinaryOp::Mul);

        let expression = initializer("a + b as i32");
        let (op, _, right) = binary(&expression);
        assert_eq!(op, BinaryOp::Add);
        assert_eq!(binary(right).0, BinaryOp::As);

        let expression = initializer("a ?? b and c");
        let (op, left, _) = binary(&expression);
        assert_eq!(op, BinaryOp::And);
        assert!(matches!(left, Expr::NullCoalesce { .. }));

        let expression = initializer("a or b ? c : d");
        let Expr::Ternary { cond, .. } = expression else {
            panic!("expected ternary expression")
        };
        assert_eq!(binary(&cond).0, BinaryOp::Or);

        let expression = initializer("a ? b : c ? d : e");
        let Expr::Ternary { else_expr, .. } = expression else {
            panic!("expected ternary expression")
        };
        assert!(matches!(else_expr.as_ref(), Expr::Ternary { .. }));

        let expression = initializer("a ?? b ?? c");
        let Expr::NullCoalesce { left, .. } = expression else {
            panic!("expected null-coalescing expression")
        };
        assert!(matches!(left.as_ref(), Expr::NullCoalesce { .. }));

        let expression = initializer("a..b or c");
        let (op, left, _) = binary(&expression);
        assert_eq!(op, BinaryOp::Or);
        assert_eq!(binary(left).0, BinaryOp::Range);
    }

    #[test]
    fn arithmetic_and_assignment_associativity_is_explicit() {
        let expression = initializer("a - b - c");
        let (op, left, _) = binary(&expression);
        assert_eq!(op, BinaryOp::Sub);
        assert_eq!(binary(left).0, BinaryOp::Sub);

        let expression = initializer("a ** b ** c");
        let (op, _, right) = binary(&expression);
        assert_eq!(op, BinaryOp::Pow);
        assert_eq!(binary(right).0, BinaryOp::Pow);

        for (operator, expected) in [
            ("=", BinaryOp::Assign),
            ("+=", BinaryOp::AddAssign),
            ("-=", BinaryOp::SubAssign),
            ("*=", BinaryOp::MulAssign),
            ("/=", BinaryOp::DivAssign),
            ("%=", BinaryOp::RemAssign),
            ("&=", BinaryOp::BitAndAssign),
            ("|=", BinaryOp::BitOrAssign),
            ("^=", BinaryOp::BitXorAssign),
            ("<<=", BinaryOp::ShlAssign),
            (">>=", BinaryOp::ShrAssign),
        ] {
            let expression = initializer(&format!("a {operator} b {operator} c"));
            let (op, _, right) = binary(&expression);
            assert_eq!(op, expected, "operator {operator}");
            assert_eq!(binary(right).0, expected, "operator {operator}");
        }

        let expression = initializer("-a ** b");
        let (op, left, _) = binary(&expression);
        assert_eq!(op, BinaryOp::Pow);
        assert!(matches!(
            left,
            Expr::Unary {
                operator: UnaryOp::Neg,
                ..
            }
        ));
    }

    #[test]
    fn test_function_call() {
        let source = "\
fn test():\n\
    print(\"hello\")\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_property_access() {
        let source = "\
fn test():\n\
    name = user.name\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_list_literal() {
        let source = "\
fn test():\n\
    items = [1, 2, 3]\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_dict_literal() {
        let source = "\
fn test():\n\
    config = {key: \"value\"}\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_dict_multi_entry() {
        let source = "\
fn test():\n\
    config = {name: \"Alice\", age: 30}\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_ternary_expression() {
        let source = "\
fn test():\n\
    result = x > 0 ? \"pos\" : \"neg\"\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_match_expression() {
        let source = "fn test():\n    result = match value:\n        1:\n            \"one\"\n        2:\n            \"two\"\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_or_pattern_match() {
        let source = "fn f():\n    match 1:\n        1 | 2:\n            0\n";
        match parse(source) {
            Ok(p) => assert!(
                !p.declarations.is_empty(),
                "expected 1+ decls, got {}",
                p.declarations.len()
            ),
            Err(e) => panic!("Parse error: {}", e),
        }
    }

    #[test]
    fn test_or_pattern_match_expr() {
        let source = "fn f():\n    result = match 1:\n        1 | 2:\n            0\n";
        match parse(source) {
            Ok(p) => assert!(
                !p.declarations.is_empty(),
                "expected 1+ decls, got {}",
                p.declarations.len()
            ),
            Err(e) => panic!("Parse error: {}", e),
        }
    }

    #[test]
    fn test_optional_chain() {
        let source = "\
fn test():\n\
    name = user?.name\n";
        assert!(parse(source).is_ok());
    }

    #[test]
    fn test_spread_list() {
        let source = "\
fn test():\n\
    items = [...a, 4, 5]\n";
        assert!(parse(source).is_ok());
    }

    // -----------------------------------------------------------------------
    // Error cases
    // -----------------------------------------------------------------------

    #[test]
    fn test_error_bad_expression() {
        let result = parse("fn test():\n    +\n");
        assert!(result.is_err());
    }

    #[test]
    fn test_error_missing_type() {
        let result = parse("fn f() :\n    x\n");
        assert!(result.is_ok());
    }

    #[test]
    fn test_error_unexpected_declaration() {
        let result = parse("if x:\n    y\n");
        assert!(result.is_err());
    }

    #[test]
    fn string_interpolation_requires_a_closing_brace() {
        let result = parse("fn main():\n    name = \"Byle\"\n    message = \"hello {name\"\n");
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .contains("unterminated string interpolation")
        );
    }

    #[test]
    fn unicode_char_literal_preserves_its_full_codepoint() {
        let program = parse("letter = 'λ'\n").unwrap();
        let Decl::Variable(letter) = &program.declarations[0] else {
            panic!("expected top-level variable declaration");
        };
        assert!(matches!(
            letter.value.as_ref(),
            Expr::Literal {
                value: Literal::Char(codepoint),
                ..
            } if *codepoint == 'λ' as i32
        ));
    }

    // -----------------------------------------------------------------------
    // Integration — large file smoke test
    // -----------------------------------------------------------------------

    #[test]
    fn test_large_file() {
        let source = r##"
## Large synthetic test — 200 functions to stress the parser
"##
        .to_string();
        let mut body = String::new();
        for i in 0..200 {
            body.push_str(&format!(
                "fn fn_{}(x: i32) i32:\n    return x + {}\n\n",
                i, i
            ));
        }
        body.push_str("fn main() i32:\n    return fn_0(0)\n");
        let src = format!("{}{}", source, body);
        if let Err(e) = parse(&src) {
            panic!("Large file parse error: {}", e);
        }
    }
}
