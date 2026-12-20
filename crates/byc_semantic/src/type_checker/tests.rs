#[cfg(test)]
mod checker_tests {
    use crate::type_checker::TypeChecker;
    use byc_core::ast::{AstType, Decl};
    use byc_core::diagnostic::{Diagnostic, ErrorCode};
    use byc_core::types::Type;

    fn check(source: &str) -> Vec<Diagnostic> {
        let mut lexer = byc_frontend::lexer::Lexer::new(source);
        let tokens = lexer.tokenize();
        let mut parser = byc_frontend::parser::Parser::new(tokens);
        let program = parser.parse().unwrap();
        let mut tc = TypeChecker::new();
        tc.check_program(&program);
        tc.reporter.diagnostics().to_vec()
    }

    fn analyze_contracts(source: &str) -> Vec<Diagnostic> {
        let mut lexer = byc_frontend::lexer::Lexer::new(source);
        let tokens = lexer.tokenize();
        let mut parser = byc_frontend::parser::Parser::new(tokens);
        let program = parser.parse().unwrap();
        let mut analyzer = crate::SemanticAnalyzer::new();
        analyzer.analyze(&program);
        analyzer.reporter().diagnostics().to_vec()
    }

    #[test]
    fn struct_literals_reject_missing_fields() {
        let diagnostics = check(
            "struct Record:\n    name: str\n    count: i32\n\nfn main():\n    record = Record { name: \"only one field\" }\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("missing required field 'count'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn struct_literals_reject_unknown_duplicate_and_mistyped_fields() {
        let diagnostics = check(
            "struct Point:\n    x: i32\n    y: i32\n\nfn main():\n    point = Point { x: \"wrong\", x: 2, extra: 3 }\n",
        );
        for expected in [
            "expects 'i32', found 'str'",
            "field 'x' is initialized more than once",
            "struct 'Point' has no field 'extra'",
            "missing required field 'y'",
        ] {
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.message.contains(expected)),
                "missing {expected:?} in {diagnostics:?}"
            );
        }
    }

    #[test]
    fn complete_generic_struct_literal_remains_valid() {
        let diagnostics = check(
            "struct Pair<A, B>:\n    first: A\n    second: B\n\nfn main():\n    pair = Pair { first: 1, second: \"ok\" }\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn inherited_generic_member_lookup_substitutes_concrete_parent_arguments() {
        let source = "class Parent<T>:\n    value: T\n\n    Parent(value: T):\n        this.value = value\n\n    fn get() T:\n        return this.value\n\nclass Child :: Parent<i32>:\n    Child(value: i32):\n        super(value)\n\nclass MatchingOverride :: Parent<i32>:\n    value: i32\n\nfn main():\n    return\n";
        let mut lexer = byc_frontend::lexer::Lexer::new(source);
        let tokens = lexer.tokenize();
        let mut parser = byc_frontend::parser::Parser::new(tokens);
        let program = parser.parse().unwrap();
        let child = program
            .declarations
            .iter()
            .find_map(|declaration| match declaration {
                Decl::Class(class) if class.name == "Child" => Some(class),
                _ => None,
            })
            .expect("Child class fixture");

        let mut checker = TypeChecker::new();
        checker.check_program(&program);

        let inherited_method = checker
            .find_class_method(child, "get")
            .expect("Parent.get must resolve through Child's generic base");
        assert!(
            matches!(
                &inherited_method.return_type,
                Some(AstType::Primitive { name, .. } | AstType::User { name, .. }) if name == "i32"
            ),
            "specialized inherited method: {:?}",
            inherited_method.return_type
        );
        assert_eq!(
            checker.get_class_member_type(child, "value"),
            Some(Type::I32)
        );
        assert!(
            !checker
                .reporter
                .diagnostics()
                .iter()
                .any(|diagnostic| { diagnostic.message.contains("generic class base") }),
            "a concrete generic parent with matching arguments should be accepted: {:?}",
            checker.reporter.diagnostics()
        );
        assert!(!checker.reporter.diagnostics().iter().any(|diagnostic| {
            diagnostic
                .message
                .contains("inherited class field 'value' cannot change type")
        }));
        assert!(!checker.reporter.diagnostics().iter().any(|diagnostic| {
            diagnostic
                .message
                .contains("parent constructor parameter 'value' expects")
        }));
    }

    #[test]
    fn generic_class_bases_validate_arity_and_copy_constraints() {
        let diagnostics = check(
            "class Parent<T>:\n    value: T\n\nclass MissingArgument :: Parent:\n    pass\n\nclass ExtraArguments :: Parent<i32, str>:\n    pass\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("expects 1 generic argument(s), got 0")),
            "missing base argument should be diagnosed: {diagnostics:?}"
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("expects 1 generic argument(s), got 2")),
            "extra base arguments should be diagnosed: {diagnostics:?}"
        );

        let constrained = check(
            "class CopyParent<T: Copy>:\n    value: T\n\nclass StringChild :: CopyParent<str>:\n    pass\n",
        );
        assert!(
            constrained
                .iter()
                .any(|diagnostic| { diagnostic.message.contains("requires Copy, found 'str'") }),
            "non-Copy base argument should be rejected: {constrained:?}"
        );

        let forwarded = check(
            "class CopyParent<T: Copy>:\n    value: T\n\nclass CopyChild<T: Copy> :: CopyParent<T>:\n    pass\n",
        );
        assert!(
            forwarded.is_empty(),
            "a child parameter with the required Copy constraint should forward to its parent: {forwarded:?}"
        );

        let unbounded = check(
            "class CopyParent<T: Copy>:\n    value: T\n\nclass UnboundedChild<T> :: CopyParent<T>:\n    pass\n",
        );
        assert!(
            unbounded
                .iter()
                .any(|diagnostic| diagnostic.message.contains("must satisfy Copy")),
            "forwarding an unconstrained parameter to a Copy base should be rejected: {unbounded:?}"
        );
    }

    #[test]
    fn defer_inside_a_loop_is_accepted() {
        let diagnostics =
            check("fn main():\n    for index in 0..3:\n        defer print(index.to_str())\n");
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let function_scope_defer = check("fn main():\n    defer print(\"done\")\n");
        assert!(function_scope_defer.is_empty(), "{function_scope_defer:?}");
    }

    #[test]
    fn constructors_require_fields_on_every_control_flow_path() {
        let incomplete = check(
            "class Item:\n    value: i32\n\n    Item(enabled: bool):\n        if enabled:\n            this.value = 1\n\nfn main():\n    item = Item(true)\n",
        );
        assert!(
            incomplete.iter().any(|diagnostic| diagnostic
                .message
                .contains("field 'value' is not initialized on every constructor path")),
            "{incomplete:?}"
        );

        let complete = check(
            "class Item:\n    value: i32\n\n    Item(enabled: bool):\n        if enabled:\n            this.value = 1\n        else:\n            this.value = 2\n\nfn main():\n    item = Item(true)\n",
        );
        assert!(complete.is_empty(), "{complete:?}");

        let inherited = check(
            "class Base:\n    value: i32\n\n    Base(value: i32):\n        this.value = value\n\nclass Child :: Base:\n    own: i32\n\n    Child():\n        this.own = 2\n\nfn main():\n    child = Child()\n",
        );
        assert!(
            inherited.iter().any(|diagnostic| diagnostic
                .message
                .contains("constructor must begin with super(...)")),
            "{inherited:?}"
        );

        let chained = check(
            "class Base:\n    value: i32\n\n    Base(value: i32):\n        this.value = value\n\nclass Child :: Base:\n    own: i32\n\n    Child(value: i32):\n        super(value)\n        this.own = 2\n\nfn main():\n    child = Child(7)\n",
        );
        assert!(chained.is_empty(), "{chained:?}");

        let wrong_super_type = check(
            "class Base:\n    value: i32\n\n    Base(value: i32):\n        this.value = value\n\nclass Child :: Base:\n    own: i32\n\n    Child(value: str):\n        super(value)\n        this.own = 2\n",
        );
        assert!(
            wrong_super_type.iter().any(|diagnostic| diagnostic
                .message
                .contains("parent constructor parameter 'value' expects 'i32', found 'str'")),
            "{wrong_super_type:?}"
        );
    }

    #[test]
    fn borrowed_reference_return_types_require_lifetime_support() {
        for source in [
            "fn identity(value: &str) &str:\n    return value\n",
            "fn identity(value: &str) ^&str:\n    return value\n",
            "fn identity(value: &str) Option<&str>:\n    return none\n",
            "type Borrowed<T> = &T\nfn identity(value: &str) Borrowed<str>:\n    return value\n",
        ] {
            let diagnostics = check(source);
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic
                    .message
                    .contains("functions cannot return borrowed references yet")),
                "expected a clear borrowed-return diagnostic for {source:?}, got: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn borrowed_values_cannot_escape_through_raw_pointer_casts() {
        let diagnostics = check(
            "fn leak_address(value: &str) ptr:\n    return value as ptr\n\nfn keep_address(value: &str):\n    saved: ptr = value as ptr\n\nfn retain_address(address: ptr):\n    saved: ptr = address\n\nfn pass_to_byle(value: &str):\n    retain_address(value as ptr)\n\nextern fn inspect_address(ptr)\n\nfn pass_to_external(value: &str):\n    inspect_address(value as ptr)\n",
        );
        for expected in [
            "cannot return a borrowed value as owned",
            "borrowed references cannot be stored in local variables",
            "this call has no verified non-escaping borrow parameter",
        ] {
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.message.contains(expected)),
                "missing {expected:?} in {diagnostics:?}"
            );
        }
        assert_eq!(
            diagnostics
                .iter()
                .filter(|diagnostic| diagnostic
                    .message
                    .contains("this call has no verified non-escaping borrow parameter"))
                .count(),
            1,
            "the Byle pointer-retaining function must be rejected while the explicitly cast extern pointer call is the FFI boundary: {diagnostics:?}"
        );
    }

    #[test]
    fn generic_struct_literals_require_consistent_type_parameter_inference() {
        let diagnostics = check(
            "struct Pair<T>:\n    first: T\n    second: T\n\nfn main():\n    pair = Pair { first: \"left\", second: 2 }\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("generic field type 'T' is inferred inconsistently")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn generic_struct_literal_infers_type_parameters_through_lists() {
        let valid = check(
            "struct Buckets<T>:\n    first: [T]\n    second: [T]\n\nfn main():\n    buckets = Buckets { first: [\"a\"], second: [\"b\"] }\n",
        );
        assert!(valid.is_empty(), "{valid:?}");

        let invalid = check(
            "struct Buckets<T>:\n    first: [T]\n    second: [T]\n\nfn main():\n    buckets = Buckets { first: [\"a\"], second: [1] }\n",
        );
        assert!(
            invalid.iter().any(|diagnostic| diagnostic
                .message
                .contains("generic field type 'T' is inferred inconsistently")),
            "{invalid:?}"
        );
    }

    #[test]
    fn generic_struct_literal_infers_parameters_through_box_dict_and_tuple() {
        for source in [
            "struct Boxed<T>:\n    value: box<T>\n\nfn main():\n    boxed = Boxed { value: box(7) }\n",
            "struct Table<T>:\n    value: dict<str, T>\n\nfn main():\n    table = Table { value: {\"answer\": 42} }\n",
            "struct Tupled<T>:\n    value: (T, i32)\n\nfn main():\n    tupled = Tupled { value: (\"ok\", 1) }\n",
        ] {
            let diagnostics = check(source);
            assert!(
                diagnostics.is_empty(),
                "source: {source}\ndiagnostics: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn generic_struct_literal_rejects_uninferable_type_parameters() {
        let diagnostics = check(
            "struct Phantom<T>:\n    id: i32\n\nfn main():\n    phantom = Phantom { id: 7 }\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("cannot infer generic type parameter 'T'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn struct_literal_rejects_unknown_type_names() {
        let diagnostics = check("fn main():\n    value = Missing { field: 7 }\n");
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("undefined struct or class 'Missing'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn class_literals_validate_fields_defaults_and_inheritance() {
        let valid = check(
            "class Base:\n    label: str = \"base\"\n\nclass Child :: Base:\n    label: str = \"child\"\n    count: i32\n\nfn main():\n    child = Child { count: 2 }\n",
        );
        assert!(valid.is_empty(), "{valid:?}");

        let invalid = check(
            "class Base:\n    label: str = \"base\"\n\nclass Child :: Base:\n    count: i32\n\nfn main():\n    child = Child { count: \"bad\", extra: 1, count: 3 }\n",
        );
        for expected in [
            "expects 'i32', found 'str'",
            "class 'Child' has no field 'extra'",
            "field 'count' is initialized more than once",
        ] {
            assert!(
                invalid.iter().any(|d| d.message.contains(expected)),
                "missing {expected:?}: {invalid:?}"
            );
        }

        let missing = check(
            "class Base:\n    label: str\n\nclass Child :: Base:\n    count: i32\n\nfn main():\n    child = Child { count: 2 }\n",
        );
        assert!(
            missing
                .iter()
                .any(|d| d.message.contains("missing required field 'label'")),
            "{missing:?}"
        );
    }

    #[test]
    fn generic_class_literals_require_consistent_and_inferable_parameters() {
        let inconsistent = check(
            "class Pair<T>:\n    first: T\n    second: T\n\nfn main():\n    pair = Pair { first: \"left\", second: 2 }\n",
        );
        assert!(
            inconsistent.iter().any(|d| d
                .message
                .contains("generic class field type 'T' is inferred inconsistently")),
            "{inconsistent:?}"
        );

        let uninferable = check(
            "class Phantom<T>:\n    id: i32\n\nfn main():\n    phantom = Phantom { id: 1 }\n",
        );
        assert!(
            uninferable.iter().any(|d| d
                .message
                .contains("cannot infer generic type parameter 'T'")),
            "{uninferable:?}"
        );
    }

    #[test]
    fn class_literals_enforce_private_and_protected_field_visibility() {
        let private = check(
            "class Vault:\n    __secret: str\n\nfn main():\n    vault = Vault { __secret: \"hidden\" }\n",
        );
        assert!(
            private.iter().any(|d| d
                .message
                .contains("cannot access private member '__secret'")),
            "{private:?}"
        );

        let protected = check(
            "class Base:\n    _token: str\n\nfn main():\n    base = Base { _token: \"hidden\" }\n",
        );
        assert!(
            protected.iter().any(|d| d
                .message
                .contains("cannot access protected member '_token'")),
            "{protected:?}"
        );

        let subclass = check(
            "class Base:\n    _token: str\n\nclass Child :: Base:\n    fn make() Child:\n        return Child { _token: \"allowed\" }\n",
        );
        assert!(subclass.is_empty(), "{subclass:?}");
    }

    #[test]
    fn abstract_class_methods_resolve_fields_and_the_class_cannot_be_instantiated() {
        let valid = check(
            "abstract class Greeter:\n    label: str = \"hello\"\n\n    fn greet() str:\n        return this.label.clone()\n\nclass Concrete :: Greeter:\n    pass\n\nfn main():\n    greeter = Concrete()\n    print(greeter.greet())\n",
        );
        assert!(valid.is_empty(), "{valid:?}");

        let invalid =
            check("abstract class Greeter:\n    pass\n\nfn main():\n    greeter = Greeter()\n");
        assert!(
            invalid.iter().any(|d| d
                .message
                .contains("cannot instantiate abstract class 'Greeter'")),
            "{invalid:?}"
        );

        let borrowed_field_return = check(
            "class Greeter:\n    label: str\n\n    fn greet() str:\n        return this.label\n",
        );
        assert!(
            borrowed_field_return.iter().any(|diagnostic| diagnostic
                .message
                .contains("cannot return an owned field borrowed from 'this'; clone it first")),
            "Expected borrowed-field return diagnostic, got: {borrowed_field_return:?}"
        );

        for source in [
            "class Greeter:\n    label: str\n\n    fn greet() str:\n        borrowed = this.label\n        return borrowed\n",
            "class Greeter:\n    label: str\n\n    fn greet() str:\n        borrowed: ^str = \"independent\"\n        borrowed = this.label\n        return borrowed\n",
        ] {
            let diagnostics = check(source);
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic
                    .message
                    .contains("cannot return an owned field borrowed from 'this'; clone it first")),
                "Expected aliased borrowed-field return diagnostic, got: {diagnostics:?}"
            );
        }

        let reassigned_to_owned_value = check(
            "class Greeter:\n    label: str\n\n    fn greet() str:\n        borrowed: ^str = this.label\n        borrowed = \"independent\"\n        return borrowed\n",
        );
        assert!(
            reassigned_to_owned_value.is_empty(),
            "An owned reassignment should clear borrowed provenance: {reassigned_to_owned_value:?}"
        );
    }

    #[test]
    fn contract_rejects_wrong_return_type() {
        let diagnostics = analyze_contracts(
            "contract Renderable:\n    fn render() str\n\nclass Base:\n    pass\n\nclass Widget :: Base, Renderable:\n    fn render() i32:\n        return 1\n",
        );
        assert!(
            diagnostics.iter().any(|d| d.message.contains("render")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn contract_rejects_wrong_parameter_type_and_arity() {
        for implementation in [
            "fn render(width: str) str:\n        return width",
            "fn render(width: i32, height: i32) str:\n        return \"box\"",
        ] {
            let source = format!(
                "contract Renderable:\n    fn render(width: i32) str\n\nclass Base:\n    pass\n\nclass Widget :: Base, Renderable:\n    {implementation}\n"
            );
            let diagnostics = analyze_contracts(&source);
            assert!(
                diagnostics.iter().any(|d| d.message.contains("render")),
                "implementation was accepted: {implementation}; diagnostics: {diagnostics:?}"
            );
        }
    }

    #[test]
    fn contract_accepts_matching_return_type() {
        let diagnostics = analyze_contracts(
            "contract Renderable:\n    fn render() str\n\nclass Base:\n    pass\n\nclass Widget :: Base, Renderable:\n    fn render() str:\n        return \"widget\"\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn contract_accepts_inherited_method_implementation() {
        let diagnostics = analyze_contracts(
            "contract Renderable:\n    fn render() str\n\nclass Base:\n    fn render() str:\n        return \"base\"\n\nclass Widget :: Base, Renderable:\n    pass\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn contracts_are_checked_on_abstract_classes_and_multiple_contracts() {
        let abstract_errors = analyze_contracts(
            "contract Renderable:\n    fn render() str\n\nclass Base:\n    anchor: i32\n\nabstract class Widget :: Base, Renderable:\n    fn render() i32\n",
        );
        assert!(
            abstract_errors.iter().any(|d| d.message.contains("render")),
            "{abstract_errors:?}"
        );

        let multiple_errors = analyze_contracts(
            "contract Renderable:\n    fn render() str\n\ncontract Identifiable:\n    fn id() i32\n\nclass Base:\n    anchor: i32\n\nclass Widget :: Base, Renderable, Identifiable:\n    fn render() str:\n        return \"widget\"\n    fn id() i32:\n        return 7\n",
        );
        assert!(multiple_errors.is_empty(), "{multiple_errors:?}");
    }

    #[test]
    fn final_class_cannot_be_extended() {
        let diagnostics = analyze_contracts(
            "final class Sealed:\n    pass\n\nclass Derived :: Sealed:\n    pass\n",
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("final class")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn super_rejects_missing_parent_method() {
        let diagnostics = analyze_contracts(
            "class Base:\n    pass\n\nclass Child :: Base:\n    fn call() i32:\n        return super.missing()\n",
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("parent method 'missing'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn none_is_optional_absence_and_null_is_a_raw_pointer_literal() {
        let optional_errors = check("fn sample():\n    missing: i32? = none\n");
        assert!(optional_errors.is_empty(), "{optional_errors:?}");

        let pointer_errors = check("fn sample():\n    pointer: ptr = null\n");
        assert!(pointer_errors.is_empty(), "{pointer_errors:?}");

        let wrong_optional = check("fn sample():\n    missing: i32? = null\n");
        assert!(
            !wrong_optional.is_empty(),
            "null must not represent an optional value"
        );
    }

    #[test]
    fn transparent_type_aliases_resolve_through_alias_chains() {
        let diagnostics = check(
            "type Count = i32\ntype Measurement = Count\n\nfn identity(value: Measurement) Count:\n    return value\n\nfn main():\n    count: Measurement = 42\n    result: Count = identity(count)\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn class_method_return_check_uses_its_declaration_not_a_global_name_match() {
        let valid = check(
            "fn uuid_v4() i32:\n    return 7\n\nclass Crypto:\n    static fn uuid_v4() str:\n        return \"uuid\"\n",
        );
        assert!(valid.is_empty(), "{valid:?}");

        let invalid = check(
            "fn uuid_v4() i32:\n    return 7\n\nclass Crypto:\n    static fn uuid_v4() str:\n        return 7\n",
        );
        assert!(
            invalid.iter().any(|diagnostic| diagnostic
                .message
                .contains("expected return type 'str', found 'i32'")),
            "wrong class-method return type was not rejected: {invalid:?}"
        );
    }

    #[test]
    fn generic_type_aliases_substitute_type_arguments() {
        let diagnostics = check(
            "type Maybe<T> = T?\ntype Values<T> = [T]\ntype Wrapped<T> = Values<T>\n\nfn main():\n    optional: Maybe<i32> = none\n    values: Wrapped<i32> = [1, 2]\n    result: i32? = optional\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn generic_type_aliases_reject_missing_and_extra_arguments() {
        for (source, actual) in [
            (
                "type Maybe<T> = T?\nfn main():\n    value: Maybe = none\n",
                0,
            ),
            (
                "type Maybe<T> = T?\nfn main():\n    value: Maybe<i32, str> = none\n",
                2,
            ),
        ] {
            let diagnostics = check(source);
            assert!(
                diagnostics.iter().any(|diagnostic| {
                    diagnostic
                        .message
                        .contains("type 'Maybe' expects 1 type argument(s)")
                        && diagnostic.message.contains(&format!("{actual} provided"))
                }),
                "expected arity diagnostic for {actual} arguments, got {diagnostics:?}"
            );
        }
    }

    #[test]
    fn fallible_return_rejects_non_string_error_payload() {
        let diagnostics = check("fn invalid() i32!:\n    return error(42)\n");
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("error payload must be 'str'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn fallible_return_rejects_success_payload_with_wrong_type() {
        let diagnostics = check("fn invalid() i32!:\n    return ok(\"wrong\")\n");
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("expected return type")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn fallible_return_accepts_typed_success_and_string_error() {
        let diagnostics = check(
            "fn valid(flag: bool) i32!:\n    if flag:\n        return error(\"failed\")\n    return ok(42)\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn result_generic_requires_string_error_payload() {
        let diagnostics = check(
            "fn consume(value: Result<i32, i64>):\n    print(\"unused\")\nfn main():\n    print(\"ok\")\n",
        );
        assert!(
            diagnostics.iter().any(|d| d
                .message
                .contains("Result currently requires `str` as its error type")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn result_generic_accepts_string_error_payload() {
        let diagnostics = check(
            "fn consume(value: Result<i32, str>):\n    print(\"unused\")\nfn main():\n    print(\"ok\")\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn result_generic_requires_both_type_arguments() {
        let diagnostics = check(
            "fn consume(value: Result<i32>):\n    print(\"unused\")\nfn main():\n    print(\"ok\")\n",
        );
        assert!(
            diagnostics.iter().any(|d| d
                .message
                .contains("type 'Result' expects 2 type argument(s), but 1 provided")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn error_propagation_unwraps_generic_result_payloads() {
        let diagnostics = check(
            "fn make() [i32]!:\n    return ok([1, 2])\nfn relay() [i32]!:\n    values = make()!\n    return ok(values)\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn unused_alias_definitions_are_still_arity_checked() {
        let diagnostics = check(
            "type Identity<T> = T\ntype Invalid = Identity<i32, str>\nfn main():\n    pass\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic
                    .message
                    .contains("type 'Identity' expects 1 type argument(s)")
                    && diagnostic.message.contains("2 provided")
            }),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn class_private_members_are_only_accessible_inside_the_declaring_class() {
        let diagnostics = analyze_contracts(
            "class Vault:\n    fn __secret() i32:\n        return 42\n    fn reveal() i32:\n        return this.secret()\n\nfn main():\n    vault = Vault()\n    vault.secret()\n",
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("private member 'secret'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn private_method_calls_are_checked_outside_the_declaring_class() {
        let diagnostics = check(
            "class PublicBox:\n    fn __private_value() i32:\n        return 1\n\nfn main():\n    vault = PublicBox()\n    vault.private_value()\n",
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("private member 'private_value'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn protected_methods_are_accessible_to_subclasses_but_not_free_functions() {
        let diagnostics = analyze_contracts(
            "class Base:\n    fn _helper() i32:\n        return 1\n\nclass Child :: Base:\n    fn call() i32:\n        return this.helper()\n\nfn outside(child: Child) i32:\n    return child.helper()\n",
        );
        assert_eq!(
            diagnostics
                .iter()
                .filter(|d| d.message.contains("protected member 'helper'"))
                .count(),
            1,
            "{diagnostics:?}"
        );
    }

    #[test]
    fn class_private_fields_are_only_accessible_inside_the_declaring_class() {
        let diagnostics = analyze_contracts(
            "class Vault:\n    __token: i32\n    fn reveal() i32:\n        return this.__token\n\nfn read(vault: Vault) i32:\n    return vault.__token\n",
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("private member '__token'")),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn test_undefined_symbol() {
        let diags = check("fn main():\n    x = y\n");
        assert!(!diags.is_empty(), "Expected errors for undefined symbol");
    }

    #[test]
    fn test_valid_variable() {
        let diags = check("fn main():\n    x = 1\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_immutable_param_assign() {
        let diags = check("fn foo(x: i32):\n    x = 2\n");
        assert!(
            diags.iter().any(|d| d.code == ErrorCode::E0007),
            "Expected AssignToImmutable error, got: {:?}",
            diags
        );
    }

    #[test]
    fn test_mutable_variable() {
        let diags = check("fn main():\n    x: ^i32 = 1\n    x = 2\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_function_call() {
        let diags = check("fn foo(x: i32):\n    return x\nfn main():\n    foo(1)\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_undefined_in_expr() {
        let diags = check("fn main():\n    x = y + 1\n");
        assert!(
            diags.iter().any(|d| d.code == ErrorCode::E0009),
            "Expected UndefinedSymbol error, got: {:?}",
            diags
        );
    }

    #[test]
    fn test_mutable_var_assign_in_fn() {
        let diags = check("fn foo():\n    x: ^i32 = 1\n    x = 2\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_if_statement_valid() {
        let diags = check("fn main():\n    if true:\n        x = 1\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_import_no_errors() {
        let diags = check("import console\nfn main():\n    console.print(1)\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    // -----------------------------------------------------------------------
    // While / Loop
    // -----------------------------------------------------------------------

    #[test]
    fn test_while_statement_nested_assign() {
        let diags = check("fn main():\n    x: ^i32 = 1\n    while x < 10:\n        x = x + 1\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_assign_inside_while() {
        let diags =
            check("fn main():\n    x: ^i32 = 1\n    while true:\n        x = 2\n        break\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_while_condition_variable_ref() {
        let diags = check("fn main():\n    x: ^i32 = 1\n    while x < 5:\n        x = x + 1\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_while_body_var_read() {
        let diags = check(
            "fn main():\n    x: ^i32 = 10\n    while x > 0:\n        print(x)\n        x = x - 1\n",
        );
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_while_body_expr_read() {
        let diags = check(
            "fn main():\n    x: ^i32 = 0\n    while x < 5:\n        y = x + 1\n        x = y\n",
        );
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    // -----------------------------------------------------------------------
    // Const
    // -----------------------------------------------------------------------

    #[test]
    fn test_const_fn_no_errors() {
        let diags = check("const fn add(a: i32, b: i32) i32:\n    return a + b\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    // -----------------------------------------------------------------------
    // Ternary
    // -----------------------------------------------------------------------

    #[test]
    fn test_ternary_type_unification() {
        let diags = check("fn main():\n    x = true ? 1 : 2\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    // -----------------------------------------------------------------------
    // Dict
    // -----------------------------------------------------------------------

    #[test]
    fn test_dict_type_inference() {
        let diags = check("fn main():\n    d = {\"a\": 1, \"b\": 2}\n");
        assert!(diags.is_empty(), "Unexpected errors: {:?}", diags);
    }

    #[test]
    fn builtin_clone_preserves_string_list_and_dict_types() {
        let diags = check(
            "fn main():\n    text = \"byle\"\n    text_copy: str = text.clone()\n    items: [i32] = [1, 2]\n    items_copy: [i32] = items.clone()\n    values: {str: i32} = {\"answer\": 42}\n    values_copy: {str: i32} = values.clone()\n",
        );
        assert!(diags.is_empty(), "Unexpected errors: {diags:?}");
    }

    #[test]
    fn builtin_clone_rejects_arguments() {
        let diags = check("fn main():\n    items: [i32] = [1]\n    copy = items.clone(1)\n");
        assert!(
            diags
                .iter()
                .any(|diagnostic| diagnostic.message.contains("clone() expects no arguments")),
            "Expected clone arity diagnostic, got: {diags:?}"
        );
    }

    #[test]
    fn enum_payload_construction_and_pattern_arity_are_checked() {
        let valid = check(
            "enum Pair:\n    Values(i32, str)\n\nfn main():\n    pair = Pair.Values(7, \"seven\")\n",
        );
        assert!(valid.is_empty(), "Unexpected errors: {valid:?}");

        let wrong_constructor_arity =
            check("enum Pair:\n    Values(i32, str)\n\nfn main():\n    pair = Pair.Values(7)\n");
        assert!(
            wrong_constructor_arity
                .iter()
                .any(|diagnostic| diagnostic.message.contains("expects 2 payload value(s)")),
            "Expected constructor arity diagnostic, got: {wrong_constructor_arity:?}"
        );

        let wrong_pattern_arity = check(
            "enum Pair:\n    Values(i32, str)\n\nfn inspect(pair: Pair):\n    match pair:\n        Pair.Values(value):\n            print(value)\n",
        );
        assert!(
            wrong_pattern_arity
                .iter()
                .any(|diagnostic| diagnostic.message.contains("expects 2 payload binding(s)")),
            "Expected pattern arity diagnostic, got: {wrong_pattern_arity:?}"
        );

        let wrong_payload_type = check(
            "enum Pair:\n    Values(i32, str)\n\nfn main():\n    pair = Pair.Values(\"wrong\", 7)\n",
        );
        assert!(
            wrong_payload_type
                .iter()
                .any(|diagnostic| diagnostic.message.contains("payload 1 of 'Pair.Values'")),
            "Expected payload type diagnostic, got: {wrong_payload_type:?}"
        );
    }

    #[test]
    fn match_requires_all_variants_for_finite_types() {
        let diagnostics = check(
            "enum Color:\n    Red\n    Green\n    Blue\n\nfn name(color: Color) str:\n    match color:\n        Color.Red: \"red\"\n        Color.Green: \"green\"\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.code == ErrorCode::E0004
                    && diagnostic.message.contains("Color")
                    && diagnostic.message.contains("Blue")
            }),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn bool_match_accepts_both_literals_and_rejects_missing_literal() {
        let complete = check(
            "fn describe(value: bool) str:\n    match value:\n        true: \"yes\"\n        false: \"no\"\n",
        );
        assert!(complete.is_empty(), "{complete:?}");

        let incomplete =
            check("fn describe(value: bool) str:\n    match value:\n        true: \"yes\"\n");
        assert!(
            incomplete.iter().any(|diagnostic| {
                diagnostic.code == ErrorCode::E0004 && diagnostic.message.contains("false")
            }),
            "{incomplete:?}"
        );
    }

    #[test]
    fn guarded_match_arm_does_not_satisfy_exhaustiveness() {
        let diagnostics = check(
            "enum Color:\n    Red\n    Green\n\nfn name(color: Color) str:\n    match color:\n        Color.Red if true: \"red\"\n        Color.Green: \"green\"\n",
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == ErrorCode::E0004),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn option_and_result_matches_require_both_variants() {
        let option = check(
            "fn inspect(value: i32?) str:\n    match value:\n        some(number): number.to_str()\n",
        );
        assert!(
            option.iter().any(|diagnostic| {
                diagnostic.code == ErrorCode::E0004 && diagnostic.message.contains("None")
            }),
            "{option:?}"
        );

        let result = check(
            "fn inspect(value: i32!) str:\n    match value:\n        ok(number): number.to_str()\n",
        );
        assert!(
            result.iter().any(|diagnostic| {
                diagnostic.code == ErrorCode::E0004 && diagnostic.message.contains("Err")
            }),
            "{result:?}"
        );
    }

    #[test]
    fn match_expression_requires_exhaustive_enum_coverage() {
        let diagnostics = check(
            "enum State:\n    Ready\n    Failed\n\nfn code(state: State) i32:\n    value = match state:\n        State.Ready: 1\n    return value\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.code == ErrorCode::E0004 && diagnostic.message.contains("Failed")
            }),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn duplicate_finite_match_arm_is_reported_as_unreachable() {
        let diagnostics = check(
            "fn describe(value: bool) str:\n    match value:\n        true: \"yes\"\n        true: \"again\"\n        false: \"no\"\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.code == ErrorCode::E0005
                    && diagnostic.message.contains("duplicate match pattern")
            }),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn subclass_fields_cannot_change_inherited_field_types() {
        let layout_change =
            check("class Base:\n    value: i32\n\nclass Child :: Base:\n    value: str\n");
        assert!(
            layout_change.iter().any(|diagnostic| diagnostic
                .message
                .contains("inherited class field 'value' cannot change type")),
            "{layout_change:?}"
        );
    }

    #[test]
    fn function_calls_reject_incompatible_argument_types() {
        let diagnostics = check(
            "fn needs_i32(value: i32) i32:\n    return value\n\nfn main():\n    needs_i32(\"not an integer\")\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("argument 1 to 'needs_i32' expects 'i32', found 'str'")),
            "{diagnostics:?}"
        );

        let valid = check(
            "fn needs_i64(value: i64) i64:\n    return value\n\nfn main():\n    result = needs_i64(42)\n",
        );
        assert!(valid.is_empty(), "{valid:?}");

        let method = check(
            "class Counter:\n    fn set(value: i32):\n        return\n\nfn main():\n    counter = Counter()\n    counter.set(\"wrong type\")\n",
        );
        assert!(
            method.iter().any(|diagnostic| diagnostic
                .message
                .contains("argument 1 to method 'set' expects 'i32', found 'str'")),
            "{method:?}"
        );
    }

    #[test]
    fn list_option_unwrap_preserves_the_element_type() {
        let diagnostics = check(
            "fn needs_str(value: str):\n    return\n\nfn main():\n    values: [str] = [\"value\"]\n    needs_str(values.pop().unwrap())\n    needs_str(values.pop_first().unwrap_or(\"fallback\"))\n    needs_str(values.remove_at(0).unwrap())\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
    }

    #[test]
    fn generic_function_calls_require_consistent_inferred_argument_types() {
        let diagnostics = check(
            "fn pair<T>(first: T, second: T):\n    return\n\nfn main():\n    pair(1, \"wrong type\")\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("generic parameter 'T' has conflicting argument types")),
            "{diagnostics:?}"
        );

        let valid =
            check("fn pair<T>(first: T, second: T):\n    return\n\nfn main():\n    pair(1, 2)\n");
        assert!(valid.is_empty(), "{valid:?}");
    }

    #[test]
    fn generic_class_method_calls_use_the_instantiated_receiver_type() {
        let diagnostics = check(
            "class Cell<T>:\n    value: T\n\n    fn set(value: T):\n        return\n\nfn main():\n    cell: Cell<str> = Cell{value: \"initial\"}\n    cell.set(42)\n",
        );
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("argument 1 to method 'set' expects 'str', found 'i32'")),
            "{diagnostics:?}"
        );

        let valid = check(
            "class Cell<T: Copy>:\n    value: T\n\n    fn set(value: T):\n        this.value = value\n\n    fn get() T:\n        return this.value\n\nfn needs_i32(value: i32):\n    return\n\nfn main():\n    cell: Cell<i32> = Cell{value: 7}\n    cell.set(9)\n    needs_i32(cell.get())\n",
        );
        assert!(valid.is_empty(), "{valid:?}");
    }

    #[test]
    fn generic_methods_on_non_generic_classes_are_type_checked() {
        let valid = check(
            "class Utility:\n    fn identity<U: Copy>(value: U) U:\n        return value\n\nfn needs_i32(value: i32):\n    return\n\nfn main():\n    needs_i32(Utility.identity(42))\n",
        );
        assert!(valid.is_empty(), "{valid:?}");

        let invalid_constraint = check(
            "class Utility:\n    fn identity<U: Copy>(value: U) U:\n        return value\n\nfn main():\n    Utility.identity(\"owned\")\n",
        );
        assert!(
            invalid_constraint
                .iter()
                .any(|diagnostic| diagnostic.message.contains("requires Copy")),
            "{invalid_constraint:?}"
        );

        let class_and_method_generics = check(
            "class Cell<T: Copy>:\n    value: T\n\n    fn identity<U: Copy>(value: U) U:\n        return value\n\n    fn keep<U: Copy>(value: U) T:\n        return this.value\n\nfn needs_i32(value: i32):\n    return\n\nfn main():\n    cell: Cell<i32> = Cell{value: 7}\n    needs_i32(cell.identity(42))\n    needs_i32(cell.keep(1))\n",
        );
        assert!(
            class_and_method_generics.is_empty(),
            "{class_and_method_generics:?}"
        );
    }
}
