//! Comprehensive integration, boundary, and deterministic generative test suite
//! for `pcgen-formula`.

use pcgen_formula::{
    evaluate, evaluate_f64, evaluate_scoped_floor_i32, evaluate_scoped_i32, BinaryOp, Expr,
    Formula, UnaryOp, Value, VariableResolver,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};

// ---------------------------------------------------------------------------
// Helpers & deterministic PRNG (pure std, zero external dependencies)
// ---------------------------------------------------------------------------

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn gen_range_i64(&mut self, low: i64, high_inclusive: i64) -> i64 {
        let span = (high_inclusive - low) as u64 + 1;
        low + (self.next_u64() % span) as i64
    }

    fn gen_index(&mut self, len: usize) -> usize {
        (self.next_u64() as usize) % len
    }

    fn gen_bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }
}

fn assert_float_close(actual: Value, expected: f64, eps: f64) {
    match actual {
        Value::Float(v) => assert!(
            (v - expected).abs() <= eps,
            "expected float ~{expected} (±{eps}), got {v}"
        ),
        other => panic!("expected Value::Float({expected}), got {other:?}"),
    }
}

struct CaseInsensitiveResolver(Vec<(String, Value)>);

impl VariableResolver for CaseInsensitiveResolver {
    fn resolve(&self, name: &str) -> Option<Value> {
        self.0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    }
}

// ---------------------------------------------------------------------------
// 1. Arithmetic operators, precedence, unary operators, parens, associativity
// ---------------------------------------------------------------------------

#[test]
fn arithmetic_operators_int_and_float_types() {
    // Integer arithmetic (truncating division & remainder toward zero)
    assert_eq!(evaluate("17 + 25", &()).unwrap(), Value::Int(42));
    assert_eq!(evaluate("17 - 25", &()).unwrap(), Value::Int(-8));
    assert_eq!(evaluate("6 * 7", &()).unwrap(), Value::Int(42));
    assert_eq!(evaluate("7 / 2", &()).unwrap(), Value::Int(3));
    assert_eq!(evaluate("-7 / 2", &()).unwrap(), Value::Int(-3));
    assert_eq!(evaluate("7 / -2", &()).unwrap(), Value::Int(-3));
    assert_eq!(evaluate("-7 / -2", &()).unwrap(), Value::Int(3));
    assert_eq!(evaluate("7 % 3", &()).unwrap(), Value::Int(1));
    assert_eq!(evaluate("-7 % 3", &()).unwrap(), Value::Int(-1));
    assert_eq!(evaluate("7 % -3", &()).unwrap(), Value::Int(1));
    assert_eq!(evaluate("-7 % -3", &()).unwrap(), Value::Int(-1));

    // Float literal forms (standard, leading dot, trailing dot)
    assert_eq!(evaluate("3.5", &()).unwrap(), Value::Float(3.5));
    assert_eq!(evaluate(".5 + .25", &()).unwrap(), Value::Float(0.75));
    assert_eq!(evaluate("4. + 2.", &()).unwrap(), Value::Float(6.0));
    assert_eq!(evaluate("0.0", &()).unwrap(), Value::Float(0.0));

    // Mixed int/float promotes to Float
    assert_eq!(evaluate("1 + 2.5", &()).unwrap(), Value::Float(3.5));
    assert_eq!(evaluate("2.5 + 1", &()).unwrap(), Value::Float(3.5));
    assert_eq!(evaluate("5.5 - 2", &()).unwrap(), Value::Float(3.5));
    assert_eq!(evaluate("3 * 1.5", &()).unwrap(), Value::Float(4.5));
    assert_eq!(evaluate("10 / 4.0", &()).unwrap(), Value::Float(2.5));
    assert_eq!(evaluate("10.0 / 4", &()).unwrap(), Value::Float(2.5));

    // Power (`^` and `**` alias) always returns Float
    assert_eq!(evaluate("2 ^ 10", &()).unwrap(), Value::Float(1024.0));
    assert_eq!(evaluate("2 ** 10", &()).unwrap(), Value::Float(1024.0));
    assert_float_close(evaluate("9 ^ 0.5", &()).unwrap(), 3.0, 1e-12);
    assert_float_close(evaluate("2 ^ -3", &()).unwrap(), 0.125, 1e-12);
    assert_eq!(evaluate("0 ^ 0", &()).unwrap(), Value::Float(1.0));
}

#[test]
fn operator_precedence_and_associativity() {
    // Left-associativity of -, /, %
    assert_eq!(evaluate("10 - 3 - 2", &()).unwrap(), Value::Int(5));
    assert_eq!(evaluate("10 - (3 - 2)", &()).unwrap(), Value::Int(9));
    assert_eq!(evaluate("10 - 3 + 2", &()).unwrap(), Value::Int(9));
    assert_eq!(evaluate("24 / 6 / 2", &()).unwrap(), Value::Int(2));
    assert_eq!(evaluate("24 / (6 / 2)", &()).unwrap(), Value::Int(8));
    assert_eq!(evaluate("12 / 3 * 2", &()).unwrap(), Value::Int(8));
    assert_eq!(evaluate("19 % 7 % 3", &()).unwrap(), Value::Int(2));
    assert_eq!(evaluate("19 % (7 % 3)", &()).unwrap(), Value::Int(0));

    // Right-associativity of ^ and **
    assert_eq!(evaluate("2 ^ 3 ^ 2", &()).unwrap(), Value::Float(512.0));
    assert_eq!(evaluate("2 ** 3 ** 2", &()).unwrap(), Value::Float(512.0));
    assert_eq!(evaluate("2 ^ 3 ** 2", &()).unwrap(), Value::Float(512.0));
    assert_eq!(evaluate("(2 ^ 3) ^ 2", &()).unwrap(), Value::Float(64.0));

    // Unary minus/plus relative to power & multiplication
    assert_eq!(evaluate("-2 ^ 2", &()).unwrap(), Value::Float(-4.0));
    assert_eq!(evaluate("(-2) ^ 2", &()).unwrap(), Value::Float(4.0));
    assert_eq!(evaluate("2 ^ -2", &()).unwrap(), Value::Float(0.25));
    assert_eq!(evaluate("2 ^ +3", &()).unwrap(), Value::Float(8.0));
    assert_eq!(evaluate("-3 * -4", &()).unwrap(), Value::Int(12));
    assert_eq!(evaluate("--5", &()).unwrap(), Value::Int(5));
    assert_eq!(evaluate("---5", &()).unwrap(), Value::Int(-5));
    assert_eq!(evaluate("+5", &()).unwrap(), Value::Int(5));
    assert_eq!(evaluate("+-5", &()).unwrap(), Value::Int(-5));
    assert_eq!(evaluate("-+5", &()).unwrap(), Value::Int(-5));
    assert_eq!(evaluate("-2.5", &()).unwrap(), Value::Float(-2.5));

    // Direct AST evaluation of UnaryOp::Plus (parser strips leading `+`)
    let explicit_unary_plus = Formula {
        source: "+42".to_string(),
        expr: Expr::Unary {
            op: UnaryOp::Plus,
            expr: Box::new(Expr::Literal(Value::Int(42))),
        },
    };
    assert_eq!(explicit_unary_plus.eval(&()).unwrap(), Value::Int(42));

    // Full precedence ladder: || < && < ==/!= < </<=/>/>= < +/- < *///% < unary < ^
    assert_eq!(
        evaluate("false && true || true", &()).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        evaluate("false && (true || true)", &()).unwrap(),
        Value::Bool(false)
    );
    assert_eq!(
        evaluate("true || false && false", &()).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        evaluate("1 + 2 * 3 == 7 && 2 * 3 + 1 = 7", &()).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        evaluate("1 + 2 < 4 == true", &()).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(evaluate("!false && true", &()).unwrap(), Value::Bool(true));
    assert_eq!(
        evaluate("!(false && true)", &()).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(evaluate("!0", &()).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("!1", &()).unwrap(), Value::Bool(false));
    assert_eq!(evaluate("!!5", &()).unwrap(), Value::Bool(true));

    // Chained relational operators are left-associative
    assert_eq!(evaluate("1 < 2 < 3", &()).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("3 > 2 > 1", &()).unwrap(), Value::Bool(false));
}

#[test]
fn nested_parentheses_and_whitespace() {
    let deep_parens = format!("{}42{}", "(".repeat(40), ")".repeat(40));
    assert_eq!(evaluate(&deep_parens, &()).unwrap(), Value::Int(42));

    assert_eq!(
        evaluate(" \t\n ( 1 + 2 ) \r\n * ( ( 3 + 4 ) - 2 ) \t ", &()).unwrap(),
        Value::Int(15)
    );
    assert_eq!(evaluate("(1+2)*(3-4)/-1", &()).unwrap(), Value::Int(3));
    assert_eq!(evaluate("3 = 3", &()).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("3 == 3", &()).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("3 != 4", &()).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("!(3 = 4)", &()).unwrap(), Value::Bool(true));
}

// ---------------------------------------------------------------------------
// 2. Comparisons, boolean logic, short-circuiting, and Value semantics
// ---------------------------------------------------------------------------

#[test]
fn comparisons_and_logical_operators() {
    let vars = HashMap::from([
        ("A".to_string(), Value::String("Alpha".to_string())),
        ("B".to_string(), Value::String("Beta".to_string())),
        ("EMPTY".to_string(), Value::String(String::new())),
        ("NEG_ZERO".to_string(), Value::Float(-0.0)),
    ]);

    // Numeric comparisons (int, float, mixed)
    assert_eq!(evaluate("2 < 3", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("3 < 3", &vars).unwrap(), Value::Bool(false));
    assert_eq!(evaluate("3 <= 3", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("4 > 3.5", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("3.5 >= 3.5", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("3 == 3.0", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("3 != 3.5", &vars).unwrap(), Value::Bool(true));

    // Boolean comparisons & case-insensitive boolean literals
    assert_eq!(evaluate("false < true", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("true > false", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("TRUE == True", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("FALSE != true", &vars).unwrap(), Value::Bool(true));

    // String comparisons
    assert_eq!(evaluate("A < B", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("B > A", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("A == A", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("A != B", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("A <= A", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("A >= B", &vars).unwrap(), Value::Bool(false));

    // Truthiness across types
    assert_eq!(evaluate("!EMPTY", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("!A", &vars).unwrap(), Value::Bool(false));
    assert_eq!(evaluate("!NEG_ZERO", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("A && 1", &vars).unwrap(), Value::Bool(true));
    assert_eq!(evaluate("EMPTY || 0", &vars).unwrap(), Value::Bool(false));
}

#[test]
fn short_circuit_boolean_and_if_evaluation() {
    let vars = HashMap::from([
        ("NON_EMPTY".to_string(), Value::String("yes".to_string())),
        ("EMPTY".to_string(), Value::String(String::new())),
    ]);

    // Short-circuit && skips RHS division-by-zero and missing variables
    assert_eq!(
        evaluate("false && (1 / 0)", &vars).unwrap(),
        Value::Bool(false)
    );
    assert_eq!(
        evaluate("0 && MISSING_VAR", &vars).unwrap(),
        Value::Bool(false)
    );
    assert_eq!(
        evaluate("EMPTY && (1 / 0)", &vars).unwrap(),
        Value::Bool(false)
    );

    // Short-circuit || skips RHS division-by-zero and missing variables
    assert_eq!(
        evaluate("true || (1 / 0)", &vars).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        evaluate("1 || MISSING_VAR", &vars).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        evaluate("NON_EMPTY || MISSING_VAR", &vars).unwrap(),
        Value::Bool(true)
    );

    // Non-short-circuited paths DO evaluate RHS and propagate errors
    assert!(evaluate("true && (1 / 0)", &vars).is_err());
    assert!(evaluate("false || MISSING_VAR", &vars).is_err());

    // `if` evaluates ONLY the selected branch
    assert_eq!(evaluate("if(1, 42, 1 / 0)", &vars).unwrap(), Value::Int(42));
    assert_eq!(evaluate("if(0, 1 / 0, 99)", &vars).unwrap(), Value::Int(99));
    assert_eq!(
        evaluate("if(true, 10, MISSING_VAR)", &vars).unwrap(),
        Value::Int(10)
    );
    assert_eq!(
        evaluate("if(false, MISSING_VAR, 20)", &vars).unwrap(),
        Value::Int(20)
    );
    assert_eq!(
        evaluate("if(NON_EMPTY, 7, MISSING_VAR)", &vars).unwrap(),
        Value::Int(7)
    );
    assert_eq!(
        evaluate("if(EMPTY, MISSING_VAR, 8)", &vars).unwrap(),
        Value::Int(8)
    );
}

#[test]
fn value_conversions_display_and_type_names() {
    let v_int = Value::from(7_i64);
    let v_i32 = Value::from(-3_i32);
    let v_float = Value::from(2.75_f64);
    let v_bool_t = Value::from(true);
    let v_bool_f = Value::from(false);
    let v_str = Value::from("Wizard");
    let v_string = Value::from(String::new());

    assert_eq!(v_int, Value::Int(7));
    assert_eq!(v_i32, Value::Int(-3));
    assert_eq!(v_int.as_i64(), 7);
    assert_eq!(v_int.as_f64(), 7.0);
    assert!(v_int.is_truthy());
    assert!(!Value::Int(0).is_truthy());
    assert_eq!(v_int.type_name(), "int");
    assert_eq!(v_int.to_string(), "7");

    assert_eq!(v_float.as_i64(), 2);
    assert_eq!(v_float.as_f64(), 2.75);
    assert!(v_float.is_truthy());
    assert!(!Value::Float(0.0).is_truthy());
    assert_eq!(v_float.type_name(), "float");
    assert_eq!(v_float.to_string(), "2.75");

    assert_eq!(v_bool_t.as_i64(), 1);
    assert_eq!(v_bool_t.as_f64(), 1.0);
    assert_eq!(v_bool_f.as_i64(), 0);
    assert_eq!(v_bool_f.as_f64(), 0.0);
    assert!(v_bool_t.is_truthy());
    assert!(!v_bool_f.is_truthy());
    assert_eq!(v_bool_t.type_name(), "bool");
    assert_eq!(v_bool_t.to_string(), "true");

    assert_eq!(v_str.as_i64(), 0);
    assert_eq!(v_str.as_f64(), 0.0);
    assert!(v_str.is_truthy());
    assert!(!v_string.is_truthy());
    assert_eq!(v_str.type_name(), "string");
    assert_eq!(v_str.to_string(), "Wizard");

    let err = Formula::parse("1 + @").unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("at position 4"),
        "unexpected error display: {msg}"
    );
    let as_std_error: &dyn std::error::Error = &err;
    assert_eq!(as_std_error.to_string(), msg);
}

// ---------------------------------------------------------------------------
// 3. Built-in functions
// ---------------------------------------------------------------------------

#[test]
fn builtin_functions_math_and_rounding() {
    // floor
    assert_eq!(evaluate("floor(3.9)", &()).unwrap(), Value::Int(3));
    assert_eq!(evaluate("floor(3.0)", &()).unwrap(), Value::Int(3));
    assert_eq!(evaluate("floor(-3.1)", &()).unwrap(), Value::Int(-4));
    assert_eq!(evaluate("floor(-3.0)", &()).unwrap(), Value::Int(-3));
    assert_eq!(evaluate("floor(0)", &()).unwrap(), Value::Int(0));
    assert_eq!(evaluate("floor()", &()).unwrap(), Value::Int(0));

    // ceil
    assert_eq!(evaluate("ceil(3.1)", &()).unwrap(), Value::Int(4));
    assert_eq!(evaluate("ceil(3.0)", &()).unwrap(), Value::Int(3));
    assert_eq!(evaluate("ceil(-3.9)", &()).unwrap(), Value::Int(-3));
    assert_eq!(evaluate("ceil(-3.0)", &()).unwrap(), Value::Int(-3));
    assert_eq!(evaluate("ceil(0)", &()).unwrap(), Value::Int(0));
    assert_eq!(evaluate("ceil()", &()).unwrap(), Value::Int(0));

    // round (half-way away from zero)
    assert_eq!(evaluate("round(2.4)", &()).unwrap(), Value::Int(2));
    assert_eq!(evaluate("round(2.5)", &()).unwrap(), Value::Int(3));
    assert_eq!(evaluate("round(-2.4)", &()).unwrap(), Value::Int(-2));
    assert_eq!(evaluate("round(-2.5)", &()).unwrap(), Value::Int(-3));
    assert_eq!(evaluate("round(0.0)", &()).unwrap(), Value::Int(0));
    assert_eq!(evaluate("round()", &()).unwrap(), Value::Int(0));

    // abs
    assert_eq!(evaluate("abs(0)", &()).unwrap(), Value::Int(0));
    assert_eq!(evaluate("abs(42)", &()).unwrap(), Value::Int(42));
    assert_eq!(evaluate("abs(-42)", &()).unwrap(), Value::Int(42));
    assert_eq!(evaluate("abs(-3.5)", &()).unwrap(), Value::Float(3.5));
    assert_eq!(evaluate("abs(true)", &()).unwrap(), Value::Float(1.0));
    let str_vars = HashMap::from([("S".to_string(), Value::String("abc".to_string()))]);
    assert_eq!(evaluate("abs(S)", &str_vars).unwrap(), Value::Float(0.0));

    // sqrt
    assert_eq!(evaluate("sqrt(0)", &()).unwrap(), Value::Float(0.0));
    assert_eq!(evaluate("sqrt(9)", &()).unwrap(), Value::Float(3.0));
    assert_float_close(evaluate("sqrt(2.25)", &()).unwrap(), 1.5, 1e-12);
    assert_eq!(evaluate("sqrt()", &()).unwrap(), Value::Float(0.0));
    match evaluate("sqrt(-1)", &()).unwrap() {
        Value::Float(v) => assert!(v.is_nan(), "expected NaN for sqrt(-1), got {v}"),
        other => panic!("expected Float(NaN), got {other:?}"),
    }
}

#[test]
fn builtin_functions_min_max_clamp_and_if() {
    // min / max on all integers stay Value::Int
    assert_eq!(evaluate("min()", &()).unwrap(), Value::Int(0));
    assert_eq!(evaluate("max()", &()).unwrap(), Value::Int(0));
    assert_eq!(evaluate("min(7)", &()).unwrap(), Value::Int(7));
    assert_eq!(evaluate("max(-7)", &()).unwrap(), Value::Int(-7));
    assert_eq!(
        evaluate("min(5, -2, 9, 0, -10)", &()).unwrap(),
        Value::Int(-10)
    );
    assert_eq!(
        evaluate("max(5, -2, 9, 0, -10)", &()).unwrap(),
        Value::Int(9)
    );

    // min / max with any non-integer promote to Value::Float
    assert_eq!(evaluate("min(5, 2.5, 9)", &()).unwrap(), Value::Float(2.5));
    assert_eq!(
        evaluate("max(5, 9.25, 9)", &()).unwrap(),
        Value::Float(9.25)
    );
    assert_eq!(evaluate("min(1.5, -0.5)", &()).unwrap(), Value::Float(-0.5));
    assert_eq!(evaluate("max(1.5, -0.5)", &()).unwrap(), Value::Float(1.5));

    // clamp always returns Value::Float
    assert_eq!(
        evaluate("clamp(-5, 0, 10)", &()).unwrap(),
        Value::Float(0.0)
    );
    assert_eq!(
        evaluate("clamp(4.5, 0, 10)", &()).unwrap(),
        Value::Float(4.5)
    );
    assert_eq!(
        evaluate("clamp(99, 0, 10)", &()).unwrap(),
        Value::Float(10.0)
    );
    assert_eq!(evaluate("clamp(0, 0, 10)", &()).unwrap(), Value::Float(0.0));
    assert_eq!(
        evaluate("clamp(10, 0, 10)", &()).unwrap(),
        Value::Float(10.0)
    );

    // Nested `if` progression ladder (typical D&D 3.5e scaling)
    let ladder = Formula::parse("if(CL >= 15, 4, if(CL >= 10, 3, if(CL >= 5, 2, 1)))").unwrap();
    for (cl, expected) in [
        (1, 1),
        (4, 1),
        (5, 2),
        (9, 2),
        (10, 3),
        (14, 3),
        (15, 4),
        (20, 4),
    ] {
        let ctx = HashMap::from([("CL".to_string(), cl)]);
        assert_eq!(ladder.eval(&ctx).unwrap(), Value::Int(expected));
    }

    // `if` returning strings and booleans
    let ctx = HashMap::from([
        ("HP".to_string(), Value::Int(0)),
        ("OK".to_string(), Value::String("alive".to_string())),
        ("KO".to_string(), Value::String("disabled".to_string())),
    ]);
    assert_eq!(
        evaluate("if(HP > 0, OK, KO)", &ctx).unwrap(),
        Value::String("disabled".to_string())
    );
}

#[test]
fn builtin_functions_case_insensitivity_and_complex_nesting() {
    let ctx = HashMap::from([
        ("STR".to_string(), 9_i32),
        ("WIS_MOD".to_string(), 7_i32),
        ("CL".to_string(), 11_i32),
    ]);

    // Case-insensitive function names
    assert_eq!(evaluate("FLOOR(3.9)", &ctx).unwrap(), Value::Int(3));
    assert_eq!(evaluate("CeIl(-1.2)", &ctx).unwrap(), Value::Int(-1));
    assert_eq!(evaluate("ROUND(2.5)", &ctx).unwrap(), Value::Int(3));
    assert_eq!(evaluate("Min(10, 3, 7)", &ctx).unwrap(), Value::Int(3));
    assert_eq!(evaluate("MAX(10, 3, 7)", &ctx).unwrap(), Value::Int(10));
    assert_eq!(evaluate("ABS(-12)", &ctx).unwrap(), Value::Int(12));
    assert_eq!(evaluate("SqRt(16)", &ctx).unwrap(), Value::Float(4.0));
    assert_eq!(
        evaluate("ClAmP(WIS_MOD, 0, 5)", &ctx).unwrap(),
        Value::Float(5.0)
    );
    assert_eq!(evaluate("IF(CL > 10, 1, 0)", &ctx).unwrap(), Value::Int(1));

    // PCGen ability modifier formula: note int vs float division for odd below 10
    assert_eq!(
        evaluate("floor((STR - 10) / 2.0)", &ctx).unwrap(),
        Value::Int(-1)
    );
    assert_eq!(
        evaluate("floor((STR - 10) / 2)", &ctx).unwrap(),
        Value::Int(0)
    );

    // Nested multi-function rule formula
    let f = Formula::parse(
        "max(1, floor((CL - 1) / 3.0) + 1) + clamp(WIS_MOD, 0, 5) + if(CL >= 10, ceil(CL / 4.0), 0)",
    )
    .unwrap();
    // floor(10/3.0)+1 = 4, clamp(7,0,5) = 5.0, ceil(11/4.0) = 3 -> 4 + 5.0 + 3 = 12.0
    assert_eq!(f.eval(&ctx).unwrap(), Value::Float(12.0));
    assert_eq!(f.eval_i32(&ctx).unwrap(), 12);
    assert_eq!(f.eval_floor_i32(&ctx).unwrap(), 12);
}

// ---------------------------------------------------------------------------
// 4. Variables, resolvers, case handling, scoped evaluation, i32 bounds
// ---------------------------------------------------------------------------

#[test]
fn variable_resolvers_case_handling_and_introspection() {
    // All built-in VariableResolver HashMap impls
    let map_val = HashMap::from([("X".to_string(), Value::Int(10))]);
    let map_i64 = HashMap::from([("X".to_string(), 10_i64)]);
    let map_i32 = HashMap::from([("X".to_string(), 10_i32)]);
    let map_f64 = HashMap::from([("X".to_string(), 10.5_f64)]);
    let map_bool = HashMap::from([("FLAG".to_string(), true)]);
    let map_str = HashMap::from([("TAG".to_string(), "Arcane".to_string())]);

    assert_eq!(evaluate("X + 1", &map_val).unwrap(), Value::Int(11));
    assert_eq!(evaluate("X + 1", &map_i64).unwrap(), Value::Int(11));
    assert_eq!(evaluate("X + 1", &map_i32).unwrap(), Value::Int(11));
    assert_eq!(evaluate("X + 1", &map_f64).unwrap(), Value::Float(11.5));
    assert_eq!(
        evaluate("if(FLAG, 5, 0)", &map_bool).unwrap(),
        Value::Int(5)
    );
    assert_eq!(evaluate("if(TAG, 1, 0)", &map_str).unwrap(), Value::Int(1));
    assert!(evaluate("X", &()).is_err());

    // HashMap resolver is case-sensitive
    assert!(evaluate("x + 1", &map_i32).is_err());

    // Custom VariableResolver can perform case-insensitive lookups
    let ci = CaseInsensitiveResolver(vec![
        ("ClassLevel_Fighter".to_string(), Value::Int(6)),
        ("VAR:TurnLevel".to_string(), Value::Int(4)),
    ]);
    assert_eq!(
        evaluate("classlevel_fighter + var:turnlevel", &ci).unwrap(),
        Value::Int(10)
    );

    // Identifiers with leading underscore, digits, and colons
    let special = HashMap::from([
        ("_tmp_1".to_string(), 3_i32),
        ("CLASS:Cleric:1".to_string(), 5_i32),
    ]);
    assert_eq!(
        evaluate("_tmp_1 * CLASS:Cleric:1", &special).unwrap(),
        Value::Int(15)
    );

    // Formula::variables() collects unique sorted variables across all branches,
    // excluding boolean literals and function names.
    let src = "if(TRUE, max(STR, DEX) + -CON, false || ClassLevel_Wizard + STR)";
    let formula = Formula::parse(src).unwrap();
    assert_eq!(formula.source, src);
    assert_eq!(
        formula.variables(),
        BTreeSet::from([
            "CON".to_string(),
            "ClassLevel_Wizard".to_string(),
            "DEX".to_string(),
            "STR".to_string(),
        ])
    );
}

#[test]
fn scoped_i32_and_numeric_i32_boundaries() {
    let base = BTreeMap::from([
        ("CL".to_string(), 4),
        ("WIS".to_string(), 16),
        ("BONUS".to_string(), 2),
    ]);

    // Base lookup
    assert_eq!(evaluate_scoped_i32("CL + BONUS", &base, &[]).unwrap(), 6);

    // Bindings shadow base variables, and later bindings shadow earlier bindings
    let bindings = vec![
        ("CL".to_string(), 8),
        ("LOCAL".to_string(), 3),
        ("CL".to_string(), 10),
    ];
    assert_eq!(
        evaluate_scoped_i32("CL + LOCAL + BONUS", &base, &bindings).unwrap(),
        15
    );

    // Truncation vs floor on negative fractions
    assert_eq!(evaluate_scoped_i32("-3.0 / 2.0", &base, &[]).unwrap(), -1);
    assert_eq!(
        evaluate_scoped_floor_i32("-3.0 / 2.0", &base, &[]).unwrap(),
        -2
    );
    assert_eq!(evaluate_scoped_i32("3.0 / 2.0", &base, &[]).unwrap(), 1);
    assert_eq!(
        evaluate_scoped_floor_i32("3.0 / 2.0", &base, &[]).unwrap(),
        1
    );

    // Exact i32 boundary values succeed
    let bounds = HashMap::from([
        ("I32_MAX".to_string(), Value::Int(i64::from(i32::MAX))),
        ("I32_MIN".to_string(), Value::Int(i64::from(i32::MIN))),
        ("I64_MAX".to_string(), Value::Int(i64::MAX)),
        ("STR_NUM".to_string(), Value::String("42".to_string())),
    ]);
    assert_eq!(
        Formula::parse("I32_MAX")
            .unwrap()
            .eval_i32(&bounds)
            .unwrap(),
        i32::MAX
    );
    assert_eq!(
        Formula::parse("I32_MIN")
            .unwrap()
            .eval_floor_i32(&bounds)
            .unwrap(),
        i32::MIN
    );

    // Out-of-range, non-finite, and string values are rejected by eval_i32 / eval_floor_i32
    for bad in [
        "I32_MAX + 1",
        "I32_MIN - 1",
        "I32_MAX + 0.5",
        "I32_MIN - 0.5",
        "I64_MAX",
        "STR_NUM",
        "sqrt(-1)",
        "10 ^ 400",
        "-(10 ^ 400)",
    ] {
        let f = Formula::parse(bad).unwrap();
        assert!(
            f.eval_i32(&bounds).is_err(),
            "eval_i32 should reject `{bad}`"
        );
        assert!(
            f.eval_floor_i32(&bounds).is_err(),
            "eval_floor_i32 should reject `{bad}`"
        );
    }

    // Convenience evaluate_f64
    assert_eq!(evaluate_f64("5 / 2.0", &()).unwrap(), 2.5);
}

// ---------------------------------------------------------------------------
// 5. Error & safety boundaries
// ---------------------------------------------------------------------------

#[test]
fn division_and_modulo_by_zero_are_rejected() {
    let vars = HashMap::from([
        ("ZERO_F".to_string(), Value::Float(-0.0)),
        ("EMPTY".to_string(), Value::String(String::new())),
    ]);

    for expr in [
        "1 / 0",
        "1 / 0.0",
        "1.0 / 0",
        "1 / ZERO_F",
        "1 / (5 - 5)",
        "1 / false",
        "1 / EMPTY",
    ] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(
            err.message.contains("division by zero"),
            "expected division by zero for `{expr}`, got `{}`",
            err.message
        );
    }

    for expr in [
        "1 % 0",
        "1 % 0.0",
        "1 % 0.5",
        "1 % (3 - 3)",
        "1 % false",
        "1 % EMPTY",
    ] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(
            err.message.contains("modulo by zero"),
            "expected modulo by zero for `{expr}`, got `{}`",
            err.message
        );
    }
}

#[test]
fn integer_overflow_and_literal_range_boundaries() {
    let ctx = HashMap::from([
        ("MAX".to_string(), Value::Int(i64::MAX)),
        ("MIN".to_string(), Value::Int(i64::MIN)),
    ]);

    // Every overflowing integer operation returns an error cleanly
    for expr in [
        "MAX + 1", "MIN - 1", "MIN + -1", "MAX - -1", "MAX * 2", "MIN * 2", "MIN * -1", "MIN / -1",
        "MIN % -1", "-MIN", "abs(MIN)",
    ] {
        let err = evaluate(expr, &ctx).unwrap_err();
        assert!(
            err.message.contains("integer overflow"),
            "expected integer overflow for `{expr}`, got `{}`",
            err.message
        );
    }

    // Boundary operations that DO NOT overflow succeed
    assert_eq!(evaluate("MAX + 0", &ctx).unwrap(), Value::Int(i64::MAX));
    assert_eq!(evaluate("MIN + 0", &ctx).unwrap(), Value::Int(i64::MIN));
    assert_eq!(evaluate("MAX / 1", &ctx).unwrap(), Value::Int(i64::MAX));
    assert_eq!(evaluate("MIN / 1", &ctx).unwrap(), Value::Int(i64::MIN));
    assert_eq!(
        evaluate("abs(-9223372036854775807)", &ctx).unwrap(),
        Value::Int(i64::MAX)
    );

    // Literal at exact i64::MAX parses; i64::MAX + 1 fails lexing
    assert_eq!(
        evaluate("9223372036854775807", &()).unwrap(),
        Value::Int(i64::MAX)
    );
    let lit_err = Formula::parse("9223372036854775808").unwrap_err();
    assert!(lit_err.message.contains("invalid integer literal"));
}

#[test]
fn type_arity_and_unknown_symbol_errors() {
    let vars = HashMap::from([("NAME".to_string(), Value::String("Elminster".to_string()))]);

    // Boolean arithmetic rejected
    for expr in ["true + false", "true - false", "true * false"] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(err.message.contains("arithmetic on booleans"));
    }

    // Unary minus on non-numeric types rejected
    for expr in ["-true", "-false", "-NAME"] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(err.message.contains("unary minus cannot be applied"));
    }

    // Comparing string with number or bool rejected
    for expr in ["NAME < 5", "NAME == 0", "5 != NAME", "NAME == true"] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(err.message.contains("cannot compare strings and numbers"));
    }

    // Arity errors
    for expr in ["if()", "if(1)", "if(1, 2)", "if(1, 2, 3, 4)"] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(err.message.contains("if expects three arguments"));
    }
    assert!(evaluate("abs()", &vars)
        .unwrap_err()
        .message
        .contains("abs expects one argument"));
    for expr in ["clamp()", "clamp(1)", "clamp(1, 2)", "clamp(1, 2, 3, 4)"] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(err.message.contains("clamp expects three arguments"));
    }

    // Unknown function (including `true()` / `false()` parsed as calls)
    for expr in ["bogus(1)", "true()", "false()"] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(err.message.contains("unknown function"));
    }

    // Missing variables
    for expr in ["UNKNOWN", "max(1, UNKNOWN)", "if(true, UNKNOWN, 1)"] {
        let err = evaluate(expr, &vars).unwrap_err();
        assert!(err.message.contains("unknown variable"));
    }
}

#[test]
fn syntax_lexer_and_trailing_token_errors() {
    let malformed = [
        // Empty / whitespace
        "",
        "   ",
        "\t\n\r",
        // Unbalanced parens
        "(1 + 2",
        "1 + 2)",
        "((1)",
        "()",
        "max(1, 2",
        "max(1, 2))",
        // Missing operands / bad operator sequences
        "1 +",
        "+",
        "-",
        "!",
        "* 2",
        "1 * / 2",
        "1 + * 2",
        "1 ^",
        "1 **",
        "1 &&",
        "|| 1",
        // Trailing tokens
        "1 2",
        "1 + 2 3",
        "foo bar",
        "1.2.3",
        "(1)(2)",
        "max(1, 2) 3",
        // Malformed argument lists
        "max(1 2)",
        "max(1,)",
        "max(,1)",
        "max(1,,2)",
        // Incomplete logical operators
        "1 & 2",
        "1 | 2",
        // Unexpected characters & non-ASCII
        "@",
        "#1",
        "$STR",
        "\"hello\"",
        "'a'",
        "1; 2",
        ".",
        ".a",
        "1 ? 2 : 3",
        "α + 1",
        "1 + 能力",
    ];

    for src in malformed {
        assert!(
            Formula::parse(src).is_err(),
            "expected parse error for `{src}`"
        );
    }

    // Verify specific lexer error messages & byte positions
    let amp = Formula::parse("1 & 2").unwrap_err();
    assert_eq!(amp.message, "expected '&&'");
    assert_eq!(amp.position, 2);

    let pipe = Formula::parse("10 | 20").unwrap_err();
    assert_eq!(pipe.message, "expected '||'");
    assert_eq!(pipe.position, 3);

    let trailing = Formula::parse("1 + 2 3").unwrap_err();
    assert_eq!(trailing.message, "unexpected trailing input");
}

#[test]
fn recursion_depth_and_length_limits() {
    // Parse depth boundary: MAX_PARSE_DEPTH = 128.
    // Top-level parse_expression takes depth 1, so 127 nested parens reach depth 128 (Ok),
    // while 128 nested parens attempt depth 129 (Err).
    let max_ok_parens = format!("{}1{}", "(".repeat(127), ")".repeat(127));
    assert_eq!(evaluate(&max_ok_parens, &()).unwrap(), Value::Int(1));

    let too_deep_parens = format!("{}1{}", "(".repeat(128), ")".repeat(128));
    let err = Formula::parse(&too_deep_parens).unwrap_err();
    assert!(err.message.contains("maximum depth"));

    // Deep unary chains (-, +, !)
    for op in ["-", "+", "!"] {
        let too_deep = format!("{}1", op.repeat(130));
        assert!(
            Formula::parse(&too_deep).is_err(),
            "expected depth error for unary `{op}`"
        );
    }

    // Deep right-associative power chain
    let too_deep_pow = format!("{}2", "2^".repeat(130));
    assert!(Formula::parse(&too_deep_pow).is_err());

    // Deep nested function calls
    let too_deep_calls = format!("{}1{}", "abs(".repeat(130), ")".repeat(130));
    assert!(Formula::parse(&too_deep_calls).is_err());

    // Eval depth boundary (MAX_EVAL_DEPTH = 256):
    // Additive chains are parsed iteratively (parse depth = 1), producing a left-skewed AST
    // that tests the evaluator's own recursion guard without hitting MAX_PARSE_DEPTH.
    let ok_chain = std::iter::repeat_n("1", 200).collect::<Vec<_>>().join("+");
    assert_eq!(evaluate(&ok_chain, &()).unwrap(), Value::Int(200));

    let too_deep_eval_chain = std::iter::repeat_n("1", 300).collect::<Vec<_>>().join("+");
    let parsed_chain = Formula::parse(&too_deep_eval_chain).unwrap();
    let eval_err = parsed_chain.eval(&()).unwrap_err();
    assert!(eval_err
        .message
        .contains("evaluation exceeds maximum depth"));

    // Also verify MAX_EVAL_DEPTH on a directly constructed AST
    let mut ast = Expr::Literal(Value::Int(0));
    for _ in 0..260 {
        ast = Expr::Binary {
            op: BinaryOp::Add,
            left: Box::new(ast),
            right: Box::new(Expr::Literal(Value::Int(1))),
        };
    }
    let synthetic = Formula {
        source: String::new(),
        expr: ast,
    };
    assert!(synthetic
        .eval(&())
        .unwrap_err()
        .message
        .contains("evaluation exceeds maximum depth"));

    // Formula length limit (MAX_FORMULA_LEN = 65_536 bytes)
    let exact_limit = format!("{}7", " ".repeat(65_535));
    assert_eq!(exact_limit.len(), 65_536);
    assert_eq!(evaluate(&exact_limit, &()).unwrap(), Value::Int(7));

    let over_limit = format!("{}7", " ".repeat(65_536));
    assert_eq!(over_limit.len(), 65_537);
    let len_err = Formula::parse(&over_limit).unwrap_err();
    assert!(len_err.message.contains("maximum length"));
    assert_eq!(len_err.position, 65_537);
}

// ---------------------------------------------------------------------------
// 6. Deterministic randomized algebraic-identity, oracle & fuzz stress tests
// ---------------------------------------------------------------------------

#[test]
fn algebraic_identities_deterministic_randomized() {
    let mut rng = SplitMix64::new(0x5EED_F00D_CAFE_1234);

    // Pre-parsed identity formulas evaluated across hundreds of random assignments
    let pairs = [
        // Commutativity
        ("A + B", "B + A"),
        ("A * B", "B * A"),
        ("min(A, B)", "min(B, A)"),
        ("max(A, B)", "max(B, A)"),
        // Associativity
        ("(A + B) + C", "A + (B + C)"),
        ("(A * B) * C", "A * (B * C)"),
        ("min(min(A, B), C)", "min(A, min(B, C))"),
        ("max(max(A, B), C)", "max(A, max(B, C))"),
        // Distributivity
        ("A * (B + C)", "A * B + A * C"),
        ("(A + B) * C", "A * C + B * C"),
        // Identities & inverses
        ("A + 0", "A"),
        ("A * 1", "A"),
        ("A * 0", "0"),
        ("A - A", "0"),
        ("--A", "A"),
        ("A + (-B)", "A - B"),
        // abs & min/max identities
        ("abs(A)", "abs(-A)"),
        ("min(A, B) + max(A, B)", "A + B"),
        // De Morgan's laws
        ("!(P && Q)", "!P || !Q"),
        ("!(P || Q)", "!P && !Q"),
        // Comparison equivalences
        ("A <= B", "!(A > B)"),
        ("A >= B", "!(A < B)"),
        ("A != B", "!(A == B)"),
    ];
    let compiled_pairs: Vec<(Formula, Formula)> = pairs
        .iter()
        .map(|(l, r)| (Formula::parse(l).unwrap(), Formula::parse(r).unwrap()))
        .collect();

    let div_identity = Formula::parse("(A / NZ) * NZ + (A % NZ)").unwrap();
    let clamp_lhs = Formula::parse("clamp(A, LO, HI)").unwrap();
    let clamp_rhs = Formula::parse("min(max(A, LO), HI)").unwrap();
    let floor_neg = Formula::parse("floor(-F)").unwrap();
    let neg_ceil = Formula::parse("-ceil(F)").unwrap();
    let ceil_neg = Formula::parse("ceil(-F)").unwrap();
    let neg_floor = Formula::parse("-floor(F)").unwrap();
    let trichotomy = Formula::parse("(A < B) + (A == B) + (A > B)").unwrap();

    for _ in 0..250 {
        let a = rng.gen_range_i64(-500, 500);
        let b = rng.gen_range_i64(-500, 500);
        let c = rng.gen_range_i64(-500, 500);
        let nz = loop {
            let v = rng.gen_range_i64(-100, 100);
            if v != 0 {
                break v;
            }
        };
        let lo = rng.gen_range_i64(-500, 250);
        let hi = lo + rng.gen_range_i64(0, 250);
        let f_val = rng.gen_range_i64(-1000, 1000) as f64 / 4.0;
        let p = rng.gen_bool();
        let q = rng.gen_bool();

        let vars = HashMap::from([
            ("A".to_string(), Value::Int(a)),
            ("B".to_string(), Value::Int(b)),
            ("C".to_string(), Value::Int(c)),
            ("NZ".to_string(), Value::Int(nz)),
            ("LO".to_string(), Value::Int(lo)),
            ("HI".to_string(), Value::Int(hi)),
            ("F".to_string(), Value::Float(f_val)),
            ("P".to_string(), Value::Bool(p)),
            ("Q".to_string(), Value::Bool(q)),
        ]);

        for (lhs, rhs) in &compiled_pairs {
            assert_eq!(
                lhs.eval(&vars).unwrap(),
                rhs.eval(&vars).unwrap(),
                "identity mismatch for `{}` vs `{}` with A={a}, B={b}, C={c}, P={p}, Q={q}",
                lhs.source,
                rhs.source
            );
        }

        // Euclidean division/modulo identity
        assert_eq!(div_identity.eval(&vars).unwrap(), Value::Int(a));

        // clamp(A, LO, HI) == min(max(A, LO), HI) for LO <= HI
        assert_eq!(
            clamp_lhs.eval_f64(&vars).unwrap(),
            clamp_rhs.eval_f64(&vars).unwrap()
        );

        // floor/ceil reflection duality
        assert_eq!(
            floor_neg.eval(&vars).unwrap(),
            neg_ceil.eval(&vars).unwrap()
        );
        assert_eq!(
            ceil_neg.eval(&vars).unwrap(),
            neg_floor.eval(&vars).unwrap()
        );

        // Comparison trichotomy: exactly one of <, ==, > holds.
        // Note: first `+` on two bools is rejected, so check via `if` counting:
        assert!(trichotomy.eval(&vars).is_err());
        let lt = evaluate("A < B", &vars).unwrap() == Value::Bool(true);
        let eq = evaluate("A == B", &vars).unwrap() == Value::Bool(true);
        let gt = evaluate("A > B", &vars).unwrap() == Value::Bool(true);
        assert_eq!(usize::from(lt) + usize::from(eq) + usize::from(gt), 1);
    }
}

#[derive(Clone, Copy)]
enum OracleErr {
    DivOrModByZero,
    Overflow,
}

fn gen_int_expr(
    rng: &mut SplitMix64,
    depth: usize,
    env: &[(&str, i64)],
) -> (String, Result<i64, OracleErr>) {
    if depth == 0 {
        if rng.gen_bool() {
            let (name, val) = env[rng.gen_index(env.len())];
            return (name.to_string(), Ok(val));
        }
        let n = rng.gen_range_i64(-25, 25);
        return (
            if n < 0 {
                format!("({n})")
            } else {
                n.to_string()
            },
            Ok(n),
        );
    }

    match rng.gen_index(10) {
        0 => {
            let (ls, lv) = gen_int_expr(rng, depth - 1, env);
            let (rs, rv) = gen_int_expr(rng, depth - 1, env);
            let val = lv.and_then(|a| rv.and_then(|b| a.checked_add(b).ok_or(OracleErr::Overflow)));
            (format!("({ls} + {rs})"), val)
        }
        1 => {
            let (ls, lv) = gen_int_expr(rng, depth - 1, env);
            let (rs, rv) = gen_int_expr(rng, depth - 1, env);
            let val = lv.and_then(|a| rv.and_then(|b| a.checked_sub(b).ok_or(OracleErr::Overflow)));
            (format!("({ls} - {rs})"), val)
        }
        2 => {
            let (ls, lv) = gen_int_expr(rng, depth - 1, env);
            let (rs, rv) = gen_int_expr(rng, depth - 1, env);
            let val = lv.and_then(|a| rv.and_then(|b| a.checked_mul(b).ok_or(OracleErr::Overflow)));
            (format!("({ls} * {rs})"), val)
        }
        3 => {
            let (ls, lv) = gen_int_expr(rng, depth - 1, env);
            let (rs, rv) = gen_int_expr(rng, depth - 1, env);
            let val = lv.and_then(|a| {
                rv.and_then(|b| {
                    if b == 0 {
                        Err(OracleErr::DivOrModByZero)
                    } else {
                        a.checked_div(b).ok_or(OracleErr::Overflow)
                    }
                })
            });
            (format!("({ls} / {rs})"), val)
        }
        4 => {
            let (ls, lv) = gen_int_expr(rng, depth - 1, env);
            let (rs, rv) = gen_int_expr(rng, depth - 1, env);
            let val = lv.and_then(|a| {
                rv.and_then(|b| {
                    if b == 0 {
                        Err(OracleErr::DivOrModByZero)
                    } else {
                        a.checked_rem(b).ok_or(OracleErr::Overflow)
                    }
                })
            });
            (format!("({ls} % {rs})"), val)
        }
        5 => {
            let (es, ev) = gen_int_expr(rng, depth - 1, env);
            let val = ev.and_then(|a| a.checked_neg().ok_or(OracleErr::Overflow));
            (format!("(-({es}))"), val)
        }
        6 => {
            let (es, ev) = gen_int_expr(rng, depth - 1, env);
            let val = ev.and_then(|a| a.checked_abs().ok_or(OracleErr::Overflow));
            (format!("abs({es})"), val)
        }
        7 => {
            let (ls, lv) = gen_int_expr(rng, depth - 1, env);
            let (rs, rv) = gen_int_expr(rng, depth - 1, env);
            let val = lv.and_then(|a| rv.map(|b| a.min(b)));
            (format!("min({ls}, {rs})"), val)
        }
        8 => {
            let (ls, lv) = gen_int_expr(rng, depth - 1, env);
            let (rs, rv) = gen_int_expr(rng, depth - 1, env);
            let val = lv.and_then(|a| rv.map(|b| a.max(b)));
            (format!("max({ls}, {rs})"), val)
        }
        _ => {
            let (cs, cv) = gen_int_expr(rng, depth - 1, env);
            let (ts, tv) = gen_int_expr(rng, depth - 1, env);
            let (es, ev) = gen_int_expr(rng, depth - 1, env);
            // Match lazy branch evaluation of `if`
            let val = cv.and_then(|cond| if cond != 0 { tv } else { ev });
            (format!("if({cs}, {ts}, {es})"), val)
        }
    }
}

#[test]
fn generative_random_expression_trees_match_reference_oracle() {
    let mut rng = SplitMix64::new(0xA1B2_C3D4_E5F6_0718);
    let allowed_vars = BTreeSet::from(["X".to_string(), "Y".to_string(), "Z".to_string()]);

    for trial in 0..350 {
        let env = [
            ("X", rng.gen_range_i64(-20, 20)),
            ("Y", rng.gen_range_i64(-20, 20)),
            ("Z", rng.gen_range_i64(-20, 20)),
        ];
        let depth = (trial % 4) + 1;
        let (src, expected) = gen_int_expr(&mut rng, depth, &env);

        let formula = Formula::parse(&src)
            .unwrap_or_else(|e| panic!("trial {trial}: failed to parse `{src}`: {e}"));
        assert!(
            formula.variables().is_subset(&allowed_vars),
            "unexpected variables in `{src}`: {:?}",
            formula.variables()
        );

        let vars: HashMap<String, i64> = env.iter().map(|(k, v)| ((*k).to_string(), *v)).collect();
        let actual = formula.eval(&vars);
        match (actual, expected) {
            (Ok(Value::Int(got)), Ok(want)) => {
                assert_eq!(got, want, "trial {trial}: mismatch for `{src}`");
            }
            (Err(_), Err(OracleErr::DivOrModByZero | OracleErr::Overflow)) => {}
            (got, want) => {
                panic!(
                    "trial {trial}: unexpected outcome for `{src}`: got {got:?}, want {}",
                    match want {
                        Ok(v) => format!("Ok({v})"),
                        Err(OracleErr::DivOrModByZero) => "Err(DivOrModByZero)".to_string(),
                        Err(OracleErr::Overflow) => "Err(Overflow)".to_string(),
                    }
                );
            }
        }
    }
}

#[test]
fn fuzz_arbitrary_token_and_byte_streams_never_panic() {
    let mut rng = SplitMix64::new(0xDEAD_BEEF_1337_4242);
    let vars = HashMap::from([
        ("X".to_string(), Value::Int(7)),
        ("Y".to_string(), Value::Float(-2.5)),
        ("S".to_string(), Value::String("ok".to_string())),
        ("B".to_string(), Value::Bool(true)),
    ]);

    let atoms = [
        "0",
        "1",
        "-1",
        "3.14",
        ".5",
        "9223372036854775807",
        "9223372036854775808",
        "X",
        "Y",
        "S",
        "B",
        "MISSING",
        "true",
        "false",
        "+",
        "-",
        "*",
        "**",
        "/",
        "%",
        "^",
        "(",
        ")",
        ",",
        "<",
        "<=",
        ">",
        ">=",
        "=",
        "==",
        "!=",
        "!",
        "&&",
        "||",
        "&",
        "|",
        "if",
        "min",
        "max",
        "abs",
        "floor",
        "ceil",
        "round",
        "sqrt",
        "clamp",
        "unknown_fn",
        ".",
        "@",
        " ",
    ];

    // 1. Random token streams
    for _ in 0..1_000 {
        let len = rng.gen_index(25);
        let mut s = String::new();
        for i in 0..len {
            if i > 0 && rng.gen_bool() {
                s.push(' ');
            }
            s.push_str(atoms[rng.gen_index(atoms.len())]);
        }
        if let Ok(formula) = Formula::parse(&s) {
            assert_eq!(formula.source, s);
            // Parse determinism
            let reparsed = Formula::parse(&s).unwrap();
            assert_eq!(formula, reparsed);
            let _ = formula.variables();
            let _ = formula.eval(&vars);
            let _ = formula.eval_i32(&vars);
            let _ = formula.eval_floor_i32(&vars);
        }
    }

    // 2. Arbitrary ASCII & multi-byte UTF-8 character streams
    let alphabet: Vec<char> = "0123456789.+-*/%^(),<>=!&| \t\n_xXyYsSbB:?@#$~\"'[]{}αβ中🔥"
        .chars()
        .collect();
    for _ in 0..500 {
        let len = rng.gen_index(60);
        let s: String = (0..len)
            .map(|_| alphabet[rng.gen_index(alphabet.len())])
            .collect();
        if let Ok(formula) = Formula::parse(&s) {
            let _ = formula.variables();
            let _ = formula.eval(&vars);
            let _ = formula.eval_i32(&vars);
            let _ = formula.eval_floor_i32(&vars);
        }
    }
}
