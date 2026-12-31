use crate::check::input_output;
use crate::check::randomness;
use crate::check::source_file::Layer;

const DOMAIN_CLASSES: [&str; 9] = [
    "Orbel\\Decimal\\Decimal",
    "Orbel\\Domain\\AggregateRoot",
    "Orbel\\Domain\\Error\\Conflict",
    "Orbel\\Domain\\Error\\Invalid",
    "Orbel\\Domain\\Error\\Missing",
    "Orbel\\Domain\\FileId",
    "Orbel\\Domain\\Identifier",
    "Orbel\\Domain\\ListOf",
    "Orbel\\Domain\\ValueObject",
];

const APPLICATION_CLASSES: [&str; 28] = [
    "Orbel\\ApiKeys\\ApiKeys",
    "Orbel\\Application\\Caller",
    "Orbel\\Application\\Page",
    "Orbel\\Application\\PageRequest",
    "Orbel\\Application\\UnitOfWork",
    "Orbel\\Application\\View",
    "Orbel\\Files\\Files",
    "Orbel\\Files\\UploadedFile",
    "Orbel\\Notifications\\EmailMessage",
    "Orbel\\Notifications\\Notification",
    "Orbel\\Notifications\\PushMessage",
    "Orbel\\Notifications\\SmsMessage",
    "Orbel\\Observability\\Log",
    "Orbel\\Security\\Crypt",
    "Orbel\\Security\\Guard",
    "Orbel\\Security\\NewSession",
    "Orbel\\Security\\NextStep",
    "Orbel\\Security\\Password",
    "Orbel\\Security\\SessionStart",
    "Orbel\\Security\\Sessions",
    "Orbel\\Security\\WrongCredentials",
    "Orbel\\Validation\\Between",
    "Orbel\\Validation\\Example",
    "Orbel\\Validation\\File",
    "Orbel\\Validation\\Length",
    "Orbel\\Validation\\OneOf",
    "Orbel\\Webhooks\\WebhookTarget",
    "Orbel\\Webhooks\\Webhooks",
];

const HTTP_CLIENT: &str = "Orbel\\Http\\Client\\Http";

/// The namespaces of PHP itself, database extensions apart.
const PHP_NAMESPACES: [&str; 9] = [
    "BcMath\\",
    "Dom\\",
    "Filter\\",
    "Io\\",
    "Openssl\\",
    "Pcntl\\",
    "Random\\",
    "Time\\",
    "Uri\\",
];

/// Where a name comes from.
pub(crate) enum Origin<'name> {
    Project {
        domain: &'name str,
        layer: Option<Layer>,
    },
    Kernel,
    Php,
    Randomness,
    InputOutput,
    Library,
}

impl<'name> Origin<'name> {
    pub(crate) fn of(name: &'name str) -> Self {
        if let Some(inside) = name.strip_prefix("App\\") {
            let mut parts = inside.split('\\');
            let domain = parts.next().unwrap_or(inside);

            return Self::Project {
                domain,
                layer: parts.next().and_then(Layer::from_folder),
            };
        }

        match name {
            _ if name.starts_with("Orbel\\") => Self::Kernel,
            _ if randomness::is_random_class(name) => Self::Randomness,
            _ if input_output::is_input_output(name) => Self::InputOutput,
            _ if is_library(name) => Self::Library,
            _ => Self::Php,
        }
    }
}

pub(crate) fn is_allowed_in(layer: Layer, kernel_class: &str) -> bool {
    match layer {
        Layer::Domain => DOMAIN_CLASSES.contains(&kernel_class),
        Layer::Application => application_classes().any(|allowed| allowed == kernel_class),
        Layer::Infrastructure => true,
        Layer::EntryPoints => !kernel_class.starts_with("Orbel\\Persistence"),
    }
}

/// Where the project writes the messages of the channels that it adds.
pub(crate) fn holds_channel_messages(domain: &str, layer: Layer) -> bool {
    domain == "Notifications" && layer == Layer::Application
}

/// `use Orbel\Validation;` names no class: each use of `Validation\Length` is checked by itself.
pub(crate) fn is_allowed_namespace(name: &str) -> bool {
    application_classes().any(|class| {
        class
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('\\'))
    })
}

pub(crate) fn is_http_client(name: &str) -> bool {
    name == HTTP_CLIENT
}

fn application_classes() -> impl Iterator<Item = &'static str> {
    DOMAIN_CLASSES.into_iter().chain(APPLICATION_CLASSES)
}

fn is_library(name: &str) -> bool {
    name.contains('\\') && !PHP_NAMESPACES.iter().any(|php| name.starts_with(php))
}
