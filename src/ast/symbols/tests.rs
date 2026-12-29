use super::*;
use crate::ast::rewrite::replace_function_signature;

#[test]
fn check_no_overlapping_spans_ok() {
    // Non-overlapping spans should pass
    let spans = vec![(0, 3), (4, 7), (8, 10)];
    let names = vec!["a", "b", "c"];
    check_no_overlapping_spans(&spans, &names).unwrap();
}

#[test]
fn check_no_overlapping_spans_adjacent_ok() {
    // Adjacent (touching but not overlapping) spans should pass
    let spans = vec![(0, 3), (3, 6), (6, 9)];
    let names = vec!["a", "b", "c"];
    check_no_overlapping_spans(&spans, &names).unwrap();
}

#[test]
fn check_no_overlapping_spans_detects_overlap() {
    // Overlapping spans should error
    let spans = vec![(0, 5), (3, 8)];
    let names = vec!["foo", "bar"];
    let err = check_no_overlapping_spans(&spans, &names).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("overlapping"), "error: {msg}");
    assert!(
        msg.contains("foo"),
        "error should mention first symbol: {msg}"
    );
    assert!(
        msg.contains("bar"),
        "error should mention second symbol: {msg}"
    );
}

#[test]
fn check_no_overlapping_spans_detects_containment() {
    // One span fully inside another should error
    let spans = vec![(0, 10), (2, 5)];
    let names = vec!["outer", "inner"];
    let err = check_no_overlapping_spans(&spans, &names).unwrap_err();
    assert!(err.to_string().contains("overlapping"));
}

#[test]
fn check_no_overlapping_spans_single_ok() {
    // Single span should always pass
    let spans = vec![(0, 5)];
    let names = vec!["only"];
    check_no_overlapping_spans(&spans, &names).unwrap();
}

#[test]
fn check_no_overlapping_spans_empty_ok() {
    check_no_overlapping_spans(&[], &[]).unwrap();
}

#[test]
fn extract_rust_symbols() {
    let source = r#"
struct Foo {
    x: i32,
}

fn bar() -> i32 {
    42
}

impl Foo {
    fn baz(&self) -> i32 {
        self.x
    }
}
"#;
    let symbols = extract_symbols(source, Language::Rust);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Foo"));
    assert!(names.contains(&"bar"));
    // impl Foo should contain baz as a child (Method, not free Function)
    let impl_sym = symbols.iter().find(|s| s.kind == SymbolKind::Impl).unwrap();
    assert_eq!(impl_sym.name, "Foo");
    assert_eq!(impl_sym.children.len(), 1);
    assert_eq!(impl_sym.children[0].name, "baz");
    assert_eq!(impl_sym.children[0].kind, SymbolKind::Method);
}

#[test]
fn rust_impl_trait_extracts_type_not_trait() {
    // Regression: `impl Display for Foo` returned "Display" (the trait)
    // because child_text_by_kind found the first type_identifier.
    // The fix uses child_by_field_name("type") to get the target type.
    let source = r#"
use std::fmt;

struct Foo;

impl fmt::Display for Foo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Foo")
    }
}
"#;
    let symbols = extract_symbols(source, Language::Rust);
    let impl_sym = symbols.iter().find(|s| s.kind == SymbolKind::Impl).unwrap();
    assert_eq!(
        impl_sym.name, "Foo",
        "impl target should be Foo, not the trait"
    );
}

#[test]
fn rust_impl_without_trait() {
    // Inherent impl (no trait) should still extract the type name.
    let source = "struct Bar;\nimpl Bar { fn go(&self) {} }\n";
    let symbols = extract_symbols(source, Language::Rust);
    let impl_sym = symbols.iter().find(|s| s.kind == SymbolKind::Impl).unwrap();
    assert_eq!(impl_sym.name, "Bar");
}

/// #2531: top-level static, macro_rules!, and union must be listed.
#[test]
fn extract_rust_static_macro_union() {
    let source =
        "static FOO: i32 = 1;\nmacro_rules! m { () => {} }\nunion U { a: i32 }\nfn f() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"FOO"),
        "static FOO must be listed, got {names:?}"
    );
    assert!(
        names.contains(&"m"),
        "macro_rules! m must be listed, got {names:?}"
    );
    assert!(
        names.contains(&"U"),
        "union U must be listed, got {names:?}"
    );
    assert!(
        names.contains(&"f"),
        "fn f must still be listed, got {names:?}"
    );
}

/// #2531 leftover: `function_signature_item` inside `trait_item` must list
/// as Method children (required methods have no body). Defaulted trait
/// methods are `function_item` and nest the same way as impl methods.
#[test]
fn extract_rust_trait_method_signatures() {
    let source = "trait T { fn req(&self); fn defaulted(&self) {} }\nfn f() {}\n";
    let symbols = extract_symbols(source, Language::Rust);

    let trait_t = symbols
        .iter()
        .find(|s| s.name == "T")
        .expect("trait T must be listed");
    assert_eq!(trait_t.kind, SymbolKind::Trait);

    let child_names: Vec<&str> = trait_t.children.iter().map(|c| c.name.as_str()).collect();
    let req = trait_t
        .children
        .iter()
        .find(|c| c.name == "req")
        .expect("required trait method req must be a child of T");
    assert_eq!(
        req.kind,
        SymbolKind::Method,
        "fn req(&self); must be Method, got {:?} (children={child_names:?})",
        req.kind
    );

    let defaulted = trait_t
        .children
        .iter()
        .find(|c| c.name == "defaulted")
        .expect("defaulted trait method must nest under T");
    assert_eq!(
        defaulted.kind,
        SymbolKind::Method,
        "fn defaulted(&self) {{}} inside trait must be Method, got {:?}",
        defaulted.kind
    );

    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"f"),
        "free fn f must still be listed, got {names:?}"
    );
    assert!(
        !names.contains(&"req") && !names.contains(&"defaulted"),
        "trait methods nest under T, not as top-level names: {names:?}"
    );

    let found = find_symbol(&symbols, "T::req").expect("nesting addresses T::req");
    assert_eq!(found.name, "req");
    assert_eq!(found.kind, SymbolKind::Method);
}

#[test]
fn extract_python_symbols() {
    let source = r#"
class MyClass:
    def method(self):
        pass

def standalone():
    pass
"#;
    let symbols = extract_symbols(source, Language::Python);
    let class = symbols.iter().find(|s| s.name == "MyClass").unwrap();
    assert_eq!(class.kind, SymbolKind::Class);
    assert_eq!(class.children.len(), 1);
    assert_eq!(class.children[0].name, "method");
    assert_eq!(class.children[0].kind, SymbolKind::Method);

    let func = symbols.iter().find(|s| s.name == "standalone").unwrap();
    assert_eq!(func.kind, SymbolKind::Function);
}

#[test]
fn extract_python_decorated_method() {
    // Regression: decorated methods have an extra `decorated_definition`
    // wrapper, so the grandparent check for `class_definition` failed.
    let source = "class Foo:\n    @staticmethod\n    def bar():\n        pass\n";
    let symbols = extract_symbols(source, Language::Python);
    let class = symbols.iter().find(|s| s.name == "Foo").unwrap();
    assert_eq!(class.children.len(), 1);
    assert_eq!(class.children[0].name, "bar");
    assert_eq!(
        class.children[0].kind,
        SymbolKind::Method,
        "decorated method should be classified as Method, not Function"
    );
}

#[test]
fn extract_go_symbols() {
    let source = r#"
package main

func main() {
    fmt.Println("hello")
}

type Config struct {
    Host string
}
"#;
    let symbols = extract_symbols(source, Language::Go);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"main"));
    assert!(names.contains(&"Config"));
}

#[test]
fn go_grouped_type_declaration() {
    // Regression: grouped `type (...)` blocks only returned the first type_spec.
    // The fix matches `type_spec` instead of `type_declaration` so visit_node
    // recurses into each spec independently.
    let source = "package main\n\ntype (\n\tPoint struct{ X, Y int }\n\tReader interface{ Read([]byte) (int, error) }\n\tAlias = int\n)\n";
    let symbols = extract_symbols(source, Language::Go);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Point"), "missing Point, got {:?}", names);
    assert!(names.contains(&"Reader"), "missing Reader, got {:?}", names);
    assert!(names.contains(&"Alias"), "missing Alias, got {:?}", names);
    let point = symbols.iter().find(|s| s.name == "Point").unwrap();
    assert_eq!(point.kind, SymbolKind::Struct);
    let reader = symbols.iter().find(|s| s.name == "Reader").unwrap();
    assert_eq!(reader.kind, SymbolKind::Interface);
}

#[test]
fn find_symbol_qualified() {
    let source = r#"
impl Server {
    fn start(&self) {}
    fn stop(&self) {}
}
"#;
    let symbols = extract_symbols(source, Language::Rust);
    let found = find_symbol(&symbols, "Server::start").expect("should find Server::start");
    assert_eq!(found.name, "start");
}

#[test]
fn find_symbol_unqualified_searches_children() {
    let source = r#"
impl Server {
    fn start(&self) {}
}
"#;
    let symbols = extract_symbols(source, Language::Rust);
    find_symbol(&symbols, "start").expect("should find 'start' via unqualified search");
}

/// find_symbol should recurse into deeply nested children, not just
/// one level (#1111 item 5).
#[test]
fn find_symbol_deeply_nested() {
    // Build a 3-level hierarchy: mod > struct > method
    let inner = SymbolDef {
        name: "deep_method".into(),
        kind: SymbolKind::Method,
        start_line: 3,
        end_line: 4,
        signature: "fn deep_method()".into(),
        children: Vec::new(),
        depth: 2,
    };
    let mid = SymbolDef {
        name: "MidStruct".into(),
        kind: SymbolKind::Struct,
        start_line: 2,
        end_line: 5,
        signature: "struct MidStruct".into(),
        children: vec![inner],
        depth: 1,
    };
    let outer = SymbolDef {
        name: "outer_mod".into(),
        kind: SymbolKind::Module,
        start_line: 1,
        end_line: 6,
        signature: "mod outer_mod".into(),
        children: vec![mid],
        depth: 0,
    };
    let symbols = vec![outer];

    // Unqualified search should find a deeply nested symbol
    find_symbol(&symbols, "deep_method").expect("should find deeply nested symbol");

    // Qualified search with multiple :: should work recursively
    find_symbol(&symbols, "outer_mod::MidStruct").expect("should find qualified nested symbol");
}

/// Regression: when a struct and its impl block share the same name,
/// find_symbol must try all parents with a matching name, not just the
/// first. The struct has no children, so `Point::new` should resolve
/// via the impl block's children.
#[test]
fn find_symbol_qualified_skips_struct_to_impl() {
    let source = r#"
struct Point {
    x: f64,
    y: f64,
}

impl Point {
    fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}
"#;
    let symbols = extract_symbols(source, Language::Rust);
    let found = find_symbol(&symbols, "Point::new").expect("should find Point::new via impl");
    assert_eq!(found.name, "new");
}

#[test]
fn symbol_kind_from_str() {
    assert_eq!(
        SymbolKind::from_str_loose("function"),
        Some(SymbolKind::Function)
    );
    assert_eq!(SymbolKind::from_str_loose("fn"), Some(SymbolKind::Function));
    assert_eq!(
        SymbolKind::from_str_loose("struct"),
        Some(SymbolKind::Struct)
    );
    assert_eq!(
        SymbolKind::from_str_loose("message"),
        Some(SymbolKind::Struct)
    );
    assert_eq!(
        SymbolKind::from_str_loose("service"),
        Some(SymbolKind::Interface)
    );
    assert_eq!(SymbolKind::from_str_loose("rpc"), Some(SymbolKind::Method));
    assert_eq!(SymbolKind::from_str_loose("CONST"), Some(SymbolKind::Const));
    assert_eq!(SymbolKind::from_str_loose("unknown"), None);
    // Dead aliases must not appear in parse_kind_filter help.
    assert_eq!(SymbolKind::from_str_loose("variable"), None);
    assert_eq!(SymbolKind::from_str_loose("field"), None);
    assert_eq!(SymbolKind::from_str_loose("property"), None);
}

#[test]
fn filter_symbols_includes_nested_methods() {
    let source = r#"
struct Foo;
impl Foo {
    fn bar(&self) {}
    fn baz(&self) {}
}
"#;
    let symbols = extract_symbols(source, Language::Rust);
    let methods = filter_symbols(&symbols, &[SymbolKind::Method]);
    let names: Vec<&str> = methods.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"bar") && names.contains(&"baz"),
        "nested methods must match --kind method, got {names:?}"
    );
}

#[test]
fn filter_symbols_keeps_a_nested_function_on_its_parent() {
    let source = "fn outer() {\n    fn inner() {}\n}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let fns = filter_symbols(&symbols, &[SymbolKind::Function]);
    let names: Vec<&str> = fns.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["outer"],
        "a nested fn must not be listed again beside its parent, got {names:?}"
    );
    assert_eq!(fns[0].children.len(), 1, "{:?}", fns[0].children);
    assert_eq!(fns[0].children[0].name, "inner");
}

#[test]
fn unknown_language_returns_empty() {
    assert!(extract_symbols("anything", Language::Unknown).is_empty());
}

#[test]
fn signature_truncates_at_brace() {
    let source = "fn hello(x: i32) {\n    x + 1\n}\n";
    let symbols = extract_symbols(source, Language::Rust);
    assert_eq!(symbols[0].signature, "fn hello(x: i32)");
}

#[test]
fn replace_function_signature_basic() {
    let src = "fn old(a: i32) -> i32 { a }\nfn other() {}";
    let res = replace_function_signature(src, "old", "pub fn new(b: u32) -> u32");
    let out = res.expect("replace_function_signature should succeed for matching name");
    assert!(out.contains("pub fn new(b: u32) -> u32"));
    assert!(out.contains("fn other"));
    assert!(!out.contains("fn old"));
    // Regression: body must be preserved (was deleted when using "body"
    // node kind instead of "block").
    assert!(
        out.contains("{ a }"),
        "function body should be preserved: {out}"
    );
}

#[test]
fn extract_typescript_symbols() {
    let source = r#"
class Foo {
    greet(name: string): string {
        return `Hello, ${name}`;
    }

    farewell(): void {
        console.log("bye");
    }
}

function bar(x: number): number {
    return x * 2;
}

interface Baz {
    id: number;
    name: string;
}

enum Status {
    Active,
    Inactive,
    Pending,
}

const MAX_RETRIES = 5;
"#;
    let symbols = extract_symbols(source, Language::TypeScript);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Foo"), "should find class Foo");
    assert!(names.contains(&"bar"), "should find function bar");
    assert!(names.contains(&"Baz"), "should find interface Baz");
    assert!(names.contains(&"Status"), "should find enum Status");
    assert!(
        names.contains(&"MAX_RETRIES"),
        "should find const MAX_RETRIES"
    );

    // Class Foo should have methods as children
    let class_foo = symbols.iter().find(|s| s.name == "Foo").unwrap();
    assert_eq!(class_foo.kind, SymbolKind::Class);
    let child_names: Vec<&str> = class_foo.children.iter().map(|c| c.name.as_str()).collect();
    assert!(
        child_names.contains(&"greet"),
        "Foo should contain method greet"
    );
    assert!(
        child_names.contains(&"farewell"),
        "Foo should contain method farewell"
    );

    // Interface
    let iface = symbols.iter().find(|s| s.name == "Baz").unwrap();
    assert_eq!(iface.kind, SymbolKind::Interface);

    // Enum
    let status = symbols.iter().find(|s| s.name == "Status").unwrap();
    assert_eq!(status.kind, SymbolKind::Enum);
}

/// Multi-declarator `const a = 1, b = 2, c = 3;` should emit one symbol
/// per declarator, not just the first one (#1104).
#[test]
fn extract_typescript_multi_declarator_const() {
    let source = "const a = 1, b = 2, c = 3;\n";
    let symbols = extract_symbols(source, Language::TypeScript);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"a"), "should find const a: {names:?}");
    assert!(names.contains(&"b"), "should find const b: {names:?}");
    assert!(names.contains(&"c"), "should find const c: {names:?}");
    assert_eq!(
        symbols.len(),
        3,
        "exactly 3 symbols for 3 declarators: {names:?}"
    );
}

/// `let` and `var` declarators should NOT be extracted (only `const`).
#[test]
fn extract_typescript_let_var_not_extracted() {
    let source = "let x = 1, y = 2;\nvar z = 3;\n";
    let symbols = extract_symbols(source, Language::TypeScript);
    assert!(
        symbols.is_empty(),
        "let/var should not produce symbols: {:?}",
        symbols.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
}

#[test]
fn extract_java_symbols() {
    let source = r#"
public class Foo {
    private int count;

    public void bar() {
        System.out.println("hello");
    }

    public int getCount() {
        return count;
    }
}

interface Baz {
    void process();
    String getName();
}

enum Status {
    ACTIVE,
    INACTIVE,
    PENDING
}
"#;
    let symbols = extract_symbols(source, Language::Java);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Foo"), "should find class Foo");
    assert!(names.contains(&"Baz"), "should find interface Baz");
    assert!(names.contains(&"Status"), "should find enum Status");

    // Class Foo should have method children
    let class_foo = symbols.iter().find(|s| s.name == "Foo").unwrap();
    assert_eq!(class_foo.kind, SymbolKind::Class);
    let child_names: Vec<&str> = class_foo.children.iter().map(|c| c.name.as_str()).collect();
    assert!(
        child_names.contains(&"bar"),
        "Foo should contain method bar"
    );
    assert!(
        child_names.contains(&"getCount"),
        "Foo should contain method getCount"
    );

    // Interface
    let iface = symbols.iter().find(|s| s.name == "Baz").unwrap();
    assert_eq!(iface.kind, SymbolKind::Interface);

    // Enum
    let status = symbols.iter().find(|s| s.name == "Status").unwrap();
    assert_eq!(status.kind, SymbolKind::Enum);
}

#[test]
fn extract_c_symbols() {
    let source = r#"
#include <stdio.h>

void foo(int x) {
    printf("%d\n", x);
}

int calculate(int a, int b) {
    return a + b;
}

struct Bar {
    int x;
    int y;
    char name[64];
};

enum Color {
    RED,
    GREEN,
    BLUE
};
"#;
    let symbols = extract_symbols(source, Language::C);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"foo"), "should find function foo");
    assert!(
        names.contains(&"calculate"),
        "should find function calculate"
    );
    assert!(names.contains(&"Bar"), "should find struct Bar");
    assert!(names.contains(&"Color"), "should find enum Color");

    // Check kinds
    let foo_sym = symbols.iter().find(|s| s.name == "foo").unwrap();
    assert_eq!(foo_sym.kind, SymbolKind::Function);

    let bar_sym = symbols.iter().find(|s| s.name == "Bar").unwrap();
    assert_eq!(bar_sym.kind, SymbolKind::Struct);

    let color_sym = symbols.iter().find(|s| s.name == "Color").unwrap();
    assert_eq!(color_sym.kind, SymbolKind::Enum);
}

/// Regression: C functions returning pointer types (e.g. `int *func()`,
/// `void *func()`, `Foo *func()`) were either missing from `ast list`
/// or mislabeled with the return type name. The root cause was that
/// `extract_generic` checked direct `type_identifier` children (the
/// return type) before checking declarator children (the function name),
/// and the declarator recursion was only one level deep while pointer
/// declarators nest two levels: `pointer_declarator -> function_declarator
/// -> identifier`.
#[test]
fn extract_c_pointer_returning_functions() {
    let source = r#"
int *pointer_func(void) { return 0; }
void *void_ptr_func(void) { return 0; }
char *string_func(void) { return "hello"; }

typedef struct Foo { int x; } Foo;
Foo *foo_create(void) { return 0; }
"#;
    let symbols = extract_symbols(source, Language::C);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"pointer_func"),
        "should find int* function: {names:?}"
    );
    assert!(
        names.contains(&"void_ptr_func"),
        "should find void* function: {names:?}"
    );
    assert!(
        names.contains(&"string_func"),
        "should find char* function: {names:?}"
    );
    assert!(
        names.contains(&"foo_create"),
        "should find Foo* function (not mislabeled as 'Foo'): {names:?}"
    );

    // Verify they are classified as functions, not structs/types
    for fname in &["pointer_func", "void_ptr_func", "string_func", "foo_create"] {
        let sym = symbols.iter().find(|s| s.name == *fname).unwrap();
        assert_eq!(
            sym.kind,
            SymbolKind::Function,
            "{fname} should be Function, got {:?}",
            sym.kind
        );
    }
}

#[test]
fn extract_cpp_symbols() {
    let source = r#"
#include <iostream>
#include <string>

class Engine {
public:
    void start() {
        std::cout << "started" << std::endl;
    }

    int getSpeed() const {
        return speed;
    }

private:
    int speed;
};

namespace utils {
    int helper(int x) {
        return x + 1;
    }
}

struct Point {
    double x;
    double y;
};
"#;
    let symbols = extract_symbols(source, Language::Cpp);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"Engine"), "should find class Engine");
    assert!(names.contains(&"Point"), "should find struct Point");
    // Namespace may or may not be detected depending on grammar; check class details
    let engine = symbols.iter().find(|s| s.name == "Engine").unwrap();
    assert_eq!(engine.kind, SymbolKind::Class);
}

#[test]
fn extract_cpp_qualified_method() {
    let source = "void MyClass::process(int x) {\n    // body\n}\n";
    let symbols = extract_symbols(source, Language::Cpp);
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        names.contains(&"process"),
        "should find qualified method process, got: {names:?}"
    );
}

#[test]
fn extract_rust_cr_only_lines_match_text_lines() {
    let source = "fn foo() {}\rfn bar() {}\r";
    let symbols = extract_symbols(source, Language::Rust);
    let foo = symbols.iter().find(|s| s.name == "foo").expect("foo");
    let bar = symbols.iter().find(|s| s.name == "bar").expect("bar");
    assert_eq!(foo.start_line, 1, "foo lines={foo:?}");
    assert_eq!(
        bar.start_line, 2,
        "bar must not share foo's tree-sitter row"
    );
    let foo_text = extract_symbol_text(source, foo, Language::Rust);
    let bar_text = extract_symbol_text(source, bar, Language::Rust);
    assert!(
        foo_text.contains("fn foo") && !foo_text.contains("fn bar"),
        "foo_text={foo_text:?}"
    );
    assert!(
        bar_text.contains("fn bar") && !bar_text.contains("fn foo"),
        "bar_text={bar_text:?}"
    );
}

#[test]
fn extract_rust_cr_only_utf8_body_does_not_panic() {
    let source = "fn foo() { let x = \"é\"; }\rfn bar() {}\r";
    let symbols = extract_symbols(source, Language::Rust);
    let foo = symbols.iter().find(|s| s.name == "foo").expect("foo");
    let bar = symbols.iter().find(|s| s.name == "bar").expect("bar");
    assert_eq!(foo.start_line, 1);
    assert_eq!(bar.start_line, 2);
}

#[test]
fn extract_rust_lf_and_crlf_lines_unchanged() {
    let lf = extract_symbols("fn foo() {}\nfn bar() {}\n", Language::Rust);
    let crlf = extract_symbols("fn foo() {}\r\nfn bar() {}\r\n", Language::Rust);
    assert_eq!(lf.iter().find(|s| s.name == "foo").unwrap().start_line, 1);
    assert_eq!(lf.iter().find(|s| s.name == "bar").unwrap().start_line, 2);
    assert_eq!(crlf.iter().find(|s| s.name == "foo").unwrap().start_line, 1);
    assert_eq!(crlf.iter().find(|s| s.name == "bar").unwrap().start_line, 2);
}

// ── full_symbol_span tests ────────────────────────────────────

#[test]
fn full_span_no_attributes() {
    let source = "fn foo() {\n    42\n}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = &symbols[0];
    let (start, end) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(start, sym.start_line);
    assert_eq!(end, sym.end_line);
}

#[test]
fn full_span_single_attribute() {
    let source = "#[test]\nfn foo() {\n    42\n}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = &symbols[0];
    assert_eq!(sym.start_line, 2); // tree-sitter sees fn on line 2
    let (start, end) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(start, 1); // includes #[test]
    assert_eq!(end, sym.end_line);
}

#[test]
fn full_span_stacked_attributes() {
    let source = "#[test]\n#[cfg(unix)]\nfn foo() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = &symbols[0];
    let (start, _) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(start, 1); // includes both attributes
}

#[test]
fn full_span_doc_comment() {
    let source = "/// This is a doc comment.\n/// Second line.\nfn foo() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = &symbols[0];
    let (start, _) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(start, 1);
}

#[test]
fn full_span_mixed_attrs_and_docs() {
    let source = "/// A doc comment.\n#[test]\n#[cfg(unix)]\nfn foo() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = &symbols[0];
    let (start, _) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(start, 1);
}

#[test]
fn full_span_python_decorator() {
    let source = "@staticmethod\ndef foo():\n    pass\n";
    let symbols = extract_symbols(source, Language::Python);
    let sym = &symbols[0];
    let (start, _) = full_symbol_span(source, sym, Language::Python);
    assert_eq!(start, 1);
}

// Regression: multi-line Python decorators with continuation lines
// were truncated because only lines starting with '@' matched (#1103).
#[test]
fn full_span_python_multiline_decorator() {
    let source = "\
@decorator(
    arg1,
    arg2
)
def foo():
    pass
";
    let symbols = extract_symbols(source, Language::Python);
    let sym = symbols.iter().find(|s| s.name == "foo").unwrap();
    let (start, _) = full_symbol_span(source, sym, Language::Python);
    assert_eq!(
        start, 1,
        "multiline @decorator(...) should be included in foo's span"
    );
}

#[test]
fn full_span_python_stacked_multiline_decorator() {
    let source = "\
@first_decorator
@second_decorator(
    option=True
)
def bar():
    pass
";
    let symbols = extract_symbols(source, Language::Python);
    let sym = symbols.iter().find(|s| s.name == "bar").unwrap();
    let (start, _) = full_symbol_span(source, sym, Language::Python);
    assert_eq!(
        start, 1,
        "both decorators (including multiline) should be included"
    );
}

// Regression: //! inner doc comments belong to the module, not the
// following symbol. full_symbol_span must not absorb them.
#[test]
fn full_span_excludes_inner_doc_comments() {
    let source = "//! Module-level doc.\nstruct Config {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = symbols.iter().find(|s| s.name == "Config").unwrap();
    let (start, _) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(
        start, 2,
        "inner doc comment //! should not be included in Config's span"
    );
}

#[test]
fn full_span_stops_at_unrelated_code() {
    let source = "fn bar() {}\n\n#[test]\nfn foo() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let foo = symbols.iter().find(|s| s.name == "foo").unwrap();
    let (start, _) = full_symbol_span(source, foo, Language::Rust);
    assert_eq!(start, 3); // #[test] on line 3, not line 1
}

/// Plain `/* */` (not `/**`) must stay attached to the following symbol (#2471).
#[test]
fn full_span_includes_plain_block_comment_rust() {
    let source = "/* keep with foo\n * body\n */\nfn foo() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let foo = symbols.iter().find(|s| s.name == "foo").unwrap();
    let (start, _) = full_symbol_span(source, foo, Language::Rust);
    assert_eq!(
        start, 1,
        "plain /* */ above fn must be part of the span, got start={start}"
    );
}

#[test]
fn full_span_includes_plain_block_comment_typescript() {
    let source = "/* keep with foo\n * body\n */\nfunction foo() {}\n";
    let symbols = extract_symbols(source, Language::TypeScript);
    let foo = symbols.iter().find(|s| s.name == "foo").unwrap();
    let (start, _) = full_symbol_span(source, foo, Language::TypeScript);
    assert_eq!(
        start, 1,
        "plain /* */ above TS function must be part of the span, got start={start}"
    );
}

#[test]
fn full_span_includes_plain_block_comment_java() {
    let source = "class C {\n/* keep with foo\n * body\n */\nvoid foo() {}\n}\n";
    let symbols = extract_symbols(source, Language::Java);
    let foo = symbols
        .iter()
        .flat_map(|s| std::iter::once(s).chain(s.children.iter()))
        .find(|s| s.name == "foo")
        .unwrap();
    let (start, _) = full_symbol_span(source, foo, Language::Java);
    assert_eq!(
        start, 2,
        "plain /* */ above Java method must be part of the span, got start={start}"
    );
}

/// A stray `*/` above a symbol must not be pulled in (#2471).
#[test]
fn full_span_does_not_attach_distant_block_closer() {
    let source = "fn bar() {}\n */\nfn foo() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let foo = symbols.iter().find(|s| s.name == "foo").unwrap();
    let (start, _) = full_symbol_span(source, foo, Language::Rust);
    assert_eq!(
        start, foo.start_line,
        "distant */ must not attach to foo, got start={start}"
    );
}

// Regression: multiline Rust attributes like #[cfg_attr(\n  ...\n)]
// were not recognized by the backward walk because is_annotation_line
// only matches lines starting with #[.  The fix uses bracket depth
// tracking to find the opening #[ from interior/closing lines.
#[test]
fn full_span_multiline_rust_attribute() {
    let source = "\
#[cfg_attr(
    feature = \"serde\",
    derive(Serialize, Deserialize)
)]
struct Config {
    name: String,
}
";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = symbols.iter().find(|s| s.name == "Config").unwrap();
    let (start, _) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(
        start, 1,
        "multiline #[cfg_attr(...)] should be included in Config's span"
    );
}

#[test]
fn full_span_multiline_attribute_with_stacked_single() {
    let source = "\
#[derive(Debug)]
#[cfg_attr(
    feature = \"serde\",
    derive(Serialize)
)]
pub struct Foo {}
";
    let symbols = extract_symbols(source, Language::Rust);
    let sym = symbols.iter().find(|s| s.name == "Foo").unwrap();
    let (start, _) = full_symbol_span(source, sym, Language::Rust);
    assert_eq!(
        start, 1,
        "both #[derive(Debug)] and the multiline #[cfg_attr] should be included"
    );
}

#[test]
fn extract_symbol_text_basic() {
    let source = "#[test]\nfn foo() {\n    42\n}\n\nfn bar() {}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let foo = symbols.iter().find(|s| s.name == "foo").unwrap();
    let text = extract_symbol_text(source, foo, Language::Rust);
    assert!(text.contains("#[test]"));
    assert!(text.contains("fn foo()"));
    assert!(!text.contains("fn bar"));
}

// Regression: extract_symbol_text used a global line-ending heuristic
// that produced wrong byte offsets on files with mixed \r\n and \n endings.
#[test]
fn extract_symbol_text_mixed_line_endings() {
    // First line uses \r\n, rest use \n.
    let source = "fn first() {}\r\nfn second() {\n    42\n}\n";
    let symbols = extract_symbols(source, Language::Rust);
    let second = symbols.iter().find(|s| s.name == "second").unwrap();
    let text = extract_symbol_text(source, second, Language::Rust);
    assert!(
        text.contains("fn second()"),
        "should contain fn second(): {text:?}"
    );
    assert!(
        !text.contains("fn first()"),
        "should not contain fn first(): {text:?}"
    );
}

#[test]
fn extract_symbol_text_crlf() {
    // CRLF line endings: str::lines() strips \r\n but each line's
    // byte offset must account for 2-byte endings, not 1.
    let source = "fn first() {}\r\nfn second() {\r\n    42\r\n}\r\n";
    let symbols = extract_symbols(source, Language::Rust);
    let second = symbols.iter().find(|s| s.name == "second").unwrap();
    let text = extract_symbol_text(source, second, Language::Rust);
    assert!(
        text.contains("fn second()"),
        "extracted text should contain 'fn second()', got: {:?}",
        text
    );
    assert!(
        !text.contains("fn first()"),
        "extracted text should not contain 'fn first()', got: {:?}",
        text
    );
}

#[test]
fn go_receiver_methods_grouped_under_struct() {
    let source = "\
package main

type Server struct {
\tHost string
}

func NewServer() *Server { return nil }

func (s *Server) Start() error { return nil }

func (s *Server) Stop() {}
";
    let syms = extract_symbols(source, Language::Go);
    let server = syms.iter().find(|s| s.name == "Server").unwrap();
    assert_eq!(server.kind, SymbolKind::Struct);
    assert_eq!(
        server.children.len(),
        2,
        "Server should have 2 method children, got: {:?}",
        server.children.iter().map(|c| &c.name).collect::<Vec<_>>()
    );
    assert!(server.children.iter().any(|c| c.name == "Start"));
    assert!(server.children.iter().any(|c| c.name == "Stop"));
    // NewServer is a free function, not a method
    assert!(
        syms.iter()
            .any(|s| s.name == "NewServer" && s.kind == SymbolKind::Function)
    );
}

#[test]
fn go_qualified_name_lookup_works() {
    let source = "\
package main

type Dog struct{}
func (d *Dog) Speak() string { return \"woof\" }

type Cat struct{}
func (c *Cat) Speak() string { return \"meow\" }
";
    let syms = extract_symbols(source, Language::Go);
    // Qualified lookup should disambiguate
    let dog_speak = find_symbol(&syms, "Dog::Speak").expect("Dog::Speak should be found");
    assert!(dog_speak.signature.contains("Dog"));

    let cat_speak = find_symbol(&syms, "Cat::Speak").expect("Cat::Speak should be found");
    assert!(cat_speak.signature.contains("Cat"));
}

#[test]
fn go_value_receiver_grouped() {
    let source = "\
package main

type Counter struct{ n int }

func (c Counter) Count() int { return c.n }
";
    let syms = extract_symbols(source, Language::Go);
    let counter = syms.iter().find(|s| s.name == "Counter").unwrap();
    assert_eq!(counter.children.len(), 1);
    assert_eq!(counter.children[0].name, "Count");
}

#[test]
fn go_method_without_matching_struct_stays_top_level() {
    // Receiver type not defined in this file
    let source = "\
package main

func (e *External) DoWork() {}
";
    let syms = extract_symbols(source, Language::Go);
    assert!(
        syms.iter()
            .any(|s| s.name == "DoWork" && s.kind == SymbolKind::Method),
        "orphan method should stay top-level"
    );
}

#[test]
fn extract_proto_symbols() {
    let source = r#"
syntax = "proto3";
package demo;
message Ping { string id = 1; }
enum Status { UNKNOWN = 0; }
service Greeter { rpc SayHello (Ping) returns (Ping); }
"#;
    let symbols = extract_symbols(source, Language::Protobuf);
    let ping = find_symbol(&symbols, "Ping").expect("Ping");
    assert_eq!(ping.kind, SymbolKind::Struct);
    let status = find_symbol(&symbols, "Status").expect("Status");
    assert_eq!(status.kind, SymbolKind::Enum);
    let greeter = find_symbol(&symbols, "Greeter").expect("Greeter");
    assert_eq!(greeter.kind, SymbolKind::Interface);
    let say = find_symbol(&symbols, "SayHello").expect("SayHello");
    assert_eq!(say.kind, SymbolKind::Method);
}

// Unique: public or_timeout twin peels parse_timeout; empty-vec API stays empty (#2444).
#[test]
fn extract_symbols_or_timeout_deadline_is_parse_timeout() {
    let source = crate::ast::nested_rust_source_for_timeout(80_000);
    let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
    let err = extract_symbols_or_timeout(&source, Language::Rust).unwrap_err();
    assert_eq!(
        crate::fallback::error_kind_str(&err),
        Some("parse_timeout"),
        "expected parse_timeout, got {err}"
    );
}

#[test]
fn extract_symbols_deadline_stays_empty() {
    let source = crate::ast::nested_rust_source_for_timeout(80_000);
    let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
    let symbols = extract_symbols(&source, Language::Rust);
    assert!(
        symbols.is_empty(),
        "empty-vec extract_symbols must stay empty on deadline"
    );
}

#[test]
fn extract_symbols_or_timeout_unknown_lang_is_empty() {
    let symbols = extract_symbols_or_timeout("anything", Language::Unknown).unwrap();
    assert!(
        symbols.is_empty(),
        "missing grammar must stay empty, not parse_timeout"
    );
}

#[test]
fn extract_symbols_from_file_or_timeout_binary_is_empty() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("bin.rs");
    std::fs::write(&path, b"fn main() {}\0").unwrap();
    let symbols = extract_symbols_from_file_or_timeout(&path, None).unwrap();
    assert!(
        symbols.is_empty(),
        "binary must stay empty, not parse_timeout"
    );
}

#[test]
fn extract_symbols_from_file_or_timeout_invalid_utf8_is_empty() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("bad.rs");
    std::fs::write(&path, [0xff, 0xfe, b'f', b'n']).unwrap();
    let symbols = extract_symbols_from_file_or_timeout(&path, None).unwrap();
    assert!(
        symbols.is_empty(),
        "invalid UTF-8 must stay empty, not parse_timeout"
    );
}

#[test]
fn ast_list_html_script_and_css_rule() {
    let html = "<html><script>var x = 1;</script></html>\n";
    let html_lang = Language::from_path(std::path::Path::new("page.html"));
    let html_symbols = extract_symbols(html, html_lang);
    let html_names: Vec<&str> = html_symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        html_names.contains(&"script"),
        "html lang={html_lang} symbols={html_names:?}"
    );
    assert_eq!(Language::from_extension("html"), html_lang);
    assert_eq!(Language::from_extension("htm"), html_lang);
    assert_ne!(html_lang, Language::Unknown);
    crate::ast::parse_lang_hint("html").expect("html hint");

    let css = ".button { color: red; }\n.button-icon { color: blue; }\n";
    let css_lang = Language::from_path(std::path::Path::new("app.css"));
    assert_ne!(css_lang, Language::Unknown);
    crate::ast::parse_lang_hint("css").expect("css hint");
    let css_symbols = extract_symbols(css, css_lang);
    let css_names: Vec<&str> = css_symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(
        css_names.iter().any(|n| *n == "button" || *n == ".button"),
        "css rule must be listed, lang={css_lang} symbols={css_names:?}"
    );

    let renamed = crate::ast::rename::rename_in_source(css, ".button", ".btn", css_lang)
        .expect("css grammar");
    assert_eq!(
        renamed.content,
        ".btn { color: red; }\n.button-icon { color: blue; }\n"
    );
    let bare =
        crate::ast::rename::rename_in_source(css, "button", "btn", css_lang).expect("css grammar");
    assert_eq!(
        bare.content, ".btn { color: red; }\n.button-icon { color: blue; }\n",
        "bare class rename must not create .btn-icon"
    );
    let dotted_new =
        crate::ast::rename::rename_in_source(css, "button", ".btn", css_lang).expect("css grammar");
    assert_eq!(
        dotted_new.content, ".btn { color: red; }\n.button-icon { color: blue; }\n",
        "class_name nodes omit the leading dot, so a replacement of .btn must not become ..btn"
    );

    assert_eq!(Language::from_extension("md"), Language::Markdown);
    assert_eq!(
        Language::from_path(std::path::Path::new("Dockerfile")),
        Language::Dockerfile
    );
    assert_eq!(Language::from_extension("json"), Language::Json);
    assert_eq!(Language::from_extension("yaml"), Language::Yaml);
    assert_eq!(Language::from_extension("toml"), Language::Toml);
}

#[test]
fn ast_rename_html_tag_leaves_class_and_longer_name() {
    let html = "<div class=\"div\">x</div><div-item></div-item>\n";
    let lang = Language::from_path(std::path::Path::new("page.html"));
    let renamed =
        crate::ast::rename::rename_in_source(html, "div", "section", lang).expect("html grammar");
    assert_eq!(
        renamed.content, "<section class=\"div\">x</section><div-item></div-item>\n",
        "tag_name div must change, class text and div-item must stay"
    );
    assert_eq!(renamed.replacements, 2);

    let mixed = "<DIV>x</div><division></division>\n";
    let mixed_renamed =
        crate::ast::rename::rename_in_source(mixed, "div", "section", lang).expect("html grammar");
    assert_eq!(
        mixed_renamed.content, "<section>x</section><division></division>\n",
        "DIV and div both match; division does not; replacement keeps the given spelling"
    );
    assert_eq!(mixed_renamed.replacements, 2);
}

#[test]
fn extract_symbols_from_file_or_timeout_deadline_is_parse_timeout() {
    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join("deep.rs");
    std::fs::write(&path, crate::ast::nested_rust_source_for_timeout(80_000)).unwrap();
    let _guard = crate::ast::ParseTimeoutGuard::set(std::time::Duration::from_millis(1));
    let err = extract_symbols_from_file_or_timeout(&path, None).unwrap_err();
    assert_eq!(
        crate::fallback::error_kind_str(&err),
        Some("parse_timeout"),
        "expected parse_timeout, got {err}"
    );
}
