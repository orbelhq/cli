#[derive(Debug)]
pub(crate) struct Comment {
    pub(crate) line: u32,
    pub(crate) text: String,
}

/// What the rules need to know of a PHP file.
#[derive(Debug, Default)]
pub(crate) struct PhpCode {
    pub(crate) classes: Vec<Class>,
    pub(crate) references: Vec<Reference>,
    pub(crate) syntax_errors: Vec<SyntaxError>,
    pub(crate) comments: Vec<Comment>,
    pub(crate) functions: Vec<Function>,
    /// Without the blank ones nor the comments.
    pub(crate) lines: usize,
}

impl PhpCode {
    /// Those that a route names in `->guard(…)` and `->accepts(…)`.
    pub(crate) fn classes_of_routes(&self) -> impl Iterator<Item = &str> {
        self.references
            .iter()
            .filter_map(|reference| match &reference.kind {
                ReferenceKind::OfRoute(RouteClass::Guard(name) | RouteClass::Callers(name)) => {
                    Some(name.as_str())
                }
                _ => None,
            })
    }

    pub(crate) fn texts(&self) -> impl Iterator<Item = (u32, &str)> {
        self.references
            .iter()
            .filter_map(|reference| match &reference.kind {
                ReferenceKind::Text(text) => Some((reference.line, text.as_str())),
                _ => None,
            })
    }

    /// The calls of a field that holds this class, with their lines.
    pub(crate) fn calls_of(&self, class: &str) -> impl Iterator<Item = (u32, &FieldCall)> {
        self.references
            .iter()
            .filter_map(move |reference| match &reference.kind {
                ReferenceKind::FieldCall(call) if self.has_field(&call.field, class) => {
                    Some((reference.line, call))
                }
                _ => None,
            })
    }

    fn has_field(&self, field: &str, class: &str) -> bool {
        self.classes
            .iter()
            .flat_map(|declared| &declared.definition.types)
            .any(|named| {
                named.name == class && matches!(&named.role, Role::Field(name) if name == field)
            })
    }
}

#[derive(Debug)]
pub(crate) struct Function {
    pub(crate) line: u32,
    /// A closure has none.
    pub(crate) name: Option<String>,
    pub(crate) parameters: usize,
    pub(crate) role: FunctionRole,
    pub(crate) body: Option<Body>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum FunctionRole {
    CarriesData,
    CreatesObject,
    Other,
}

#[derive(Debug)]
pub(crate) struct Body {
    /// Without the blank ones nor the comments.
    pub(crate) lines: usize,
    pub(crate) complexity: Complexity,
}

#[derive(Debug, Default)]
pub(crate) struct Complexity {
    pub(crate) levels: u32,
    /// It starts at 1, which is also the path of a `default`.
    pub(crate) paths: u32,
    pub(crate) cognitive: u32,
}

#[derive(Debug)]
pub(crate) struct Class {
    pub(crate) line: u32,
    pub(crate) name: String,
    pub(crate) definition: Definition,
}

#[derive(Debug, Default)]
pub(crate) struct Definition {
    pub(crate) parent: Option<String>,
    /// Those that a class implements, or that an interface extends.
    pub(crate) interfaces: Vec<String>,
    pub(crate) is_abstract: bool,
    pub(crate) is_trait: bool,
    pub(crate) has_run_method: bool,
    pub(crate) types: Vec<NamedType>,
    /// The fields that hold a list of objects.
    pub(crate) lists: Vec<String>,
    /// The sentence of an error, when it is written there.
    pub(crate) message: Option<String>,
}

/// A class that the type of a field or of a method names.
#[derive(Debug)]
pub(crate) struct NamedType {
    pub(crate) line: u32,
    pub(crate) role: Role,
    pub(crate) name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Role {
    Field(String),
    /// What the method `save` receives first.
    Saved,
    /// What the method `run` returns.
    Returned,
}

#[derive(Debug)]
pub(crate) struct SyntaxError {
    pub(crate) line: u32,
    pub(crate) message: String,
}

#[derive(Debug)]
pub(crate) struct Reference {
    pub(crate) line: u32,
    pub(crate) kind: ReferenceKind,
}

/// Every name is complete, whatever the file imports.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ReferenceKind {
    Import(String),
    Class(String),
    /// A static method or a constant.
    ClassMember {
        class: String,
        member: String,
    },
    OfRoute(RouteClass),
    FieldCall(FieldCall),
    Route(Route),
    /// The event that `Listen::to('OrderPlaced', WriteReceipt::class)` names.
    ListenedEvent(String),
    Function(String),
    CurrentTime(String),
    Superglobal(String),
    Text(String),
}

/// The class that a route names.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RouteClass {
    /// What `->guard(…)` receives.
    Guard(String),
    /// What `->accepts(…)` receives.
    Callers(String),
}

/// `$this->database->save('orders', $order)`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct FieldCall {
    pub(crate) field: String,
    pub(crate) method: String,
    pub(crate) first_text: Option<String>,
}

/// `Route::get('/v1/orders', OrderQueries::class)`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Route {
    pub(crate) method: String,
    pub(crate) path: String,
}

pub(crate) fn short_name(name: &str) -> &str {
    name.rsplit('\\').next().unwrap_or(name)
}
