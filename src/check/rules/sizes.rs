use crate::check::php_code::{Body, Function, FunctionRole, PhpCode};
use crate::check::violation::Violation;

const PARAMETERS: usize = 3;
const PARAMETERS_TO_CREATE: usize = 7;
const LINES_IN_A_FUNCTION: usize = 20;
const LINES_IN_A_FILE: usize = 200;
const LEVELS: u32 = 2;
const PATHS: u32 = 10;
const COGNITIVE_COMPLEXITY: u32 = 15;

pub(crate) fn check(code: &PhpCode) -> impl Iterator<Item = (u32, Violation)> {
    let file = (code.lines > LINES_IN_A_FILE).then(|| (1, file_too_long(code.lines)));
    let functions = code.functions.iter().flat_map(|function| {
        let name = function
            .name
            .as_ref()
            .map_or_else(|| "a closure".to_owned(), |name| format!("{name}()"));
        let bodies = function.body.iter().flat_map(check_body);

        too_many_parameters(function)
            .into_iter()
            .chain(bodies)
            .map(move |refusal| (function.line, refusal.of(&name)))
    });

    file.into_iter().chain(functions)
}

fn file_too_long(lines: usize) -> Violation {
    Violation::new(
        "C14",
        format!("this file has {lines} lines of code, and the limit is {LINES_IN_A_FILE}"),
        "It has two reasons to change: give the second one its own class",
    )
}

/// What a function has too much of.
struct Refusal {
    excess: String,
    hint: &'static str,
}

impl Refusal {
    fn of(self, function: &str) -> Violation {
        Violation::new("C14", format!("{function} {}", self.excess), self.hint)
    }
}

fn too_many_parameters(function: &Function) -> Option<Refusal> {
    let limit = match function.role {
        FunctionRole::CarriesData => return None,
        FunctionRole::CreatesObject => PARAMETERS_TO_CREATE,
        FunctionRole::Other => PARAMETERS,
    };

    (function.parameters > limit).then(|| Refusal {
        excess: format!(
            "has {} parameters, and the limit is {limit}",
            function.parameters
        ),
        hint: "Name the value that groups those that go together, and never hide them in an array",
    })
}

fn check_body(body: &Body) -> impl Iterator<Item = Refusal> {
    let Body { lines, complexity } = body;
    let (levels, paths) = (complexity.levels, complexity.paths);
    let cognitive = complexity.cognitive;

    let refusals = [
        (*lines > LINES_IN_A_FUNCTION).then(|| Refusal {
            excess: format!("has {lines} lines of code, and the limit is {LINES_IN_A_FUNCTION}"),
            hint: "Name one of its steps after what it does, and make it a function",
        }),
        (levels > LEVELS).then(|| Refusal {
            excess: format!("has {levels} levels of nesting, and the limit is {LEVELS}"),
            hint: "Send the abnormal case out first, or make the inner block a function",
        }),
        (paths > PATHS).then(|| Refusal {
            excess: format!("has {paths} paths, and the limit is {PATHS}"),
            hint: "Make some of its cases a function, named after what they have in common",
        }),
        (cognitive > COGNITIVE_COMPLEXITY).then(|| Refusal {
            excess: format!(
                "has a cognitive complexity of {cognitive}, and the limit is {COGNITIVE_COMPLEXITY}"
            ),
            hint: "Send the abnormal cases out first, then make each decision a function",
        }),
    ];

    refusals.into_iter().flatten()
}
