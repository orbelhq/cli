use super::words::Words;
use crate::check::source_file::Layer;
use crate::check::source_tree;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::project::php_file::{DeclaredClass, PhpFile};

/// The PHP files of a domain that is already there.
pub(super) struct DomainFiles {
    pub(super) name: String,
    files: Vec<PhpFile>,
}

impl DomainFiles {
    pub(super) fn read(project: &Project, name: &str) -> Result<Self, Failure> {
        let place = format!("src/{name}");
        let folder = project.root.join(&place);

        if Words::parse(name).is_none() || !folder.join("Domain").is_dir() {
            return Err(Failure::refused(format!(
                "There is no {place}/Domain, so nothing was written. Give the name of a folder of \
                 src/, like: --domain Invoices"
            )));
        }

        let mut files = source_tree::php_files(&folder)?;
        // Each computer lists a folder in its own order, and the answers follow this one.
        files.sort();
        let files = files
            .iter()
            .filter_map(|file| file.strip_prefix(&project.root).ok()?.to_str())
            .filter(|path| is_read(path))
            .map(|path| read(&Folder::new(&project.root), path))
            .collect::<Result<_, _>>()?;

        Ok(Self {
            name: name.to_owned(),
            files,
        })
    }

    pub(super) fn in_layer(&self, layer: Layer) -> impl Iterator<Item = &PhpFile> {
        self.files
            .iter()
            .filter(move |file| layer_of(&file.path) == Some(layer))
    }

    pub(super) fn classes(&self, layer: Layer) -> impl Iterator<Item = &DeclaredClass> {
        self.in_layer(layer).flat_map(PhpFile::classes)
    }

    /// The class that has the name of its file.
    pub(super) fn class(
        &self,
        layer: Layer,
        name: &str,
    ) -> Result<Option<&DeclaredClass>, Failure> {
        let file = self.file(layer, name)?;

        Ok(file.and_then(PhpFile::main_class))
    }

    pub(super) fn file(&self, layer: Layer, name: &str) -> Result<Option<&PhpFile>, Failure> {
        let file = self.in_layer(layer).find(|file| file.name() == name);
        file.map_or(Ok(()), PhpFile::refuse_an_error)?;

        Ok(file)
    }

    /// The aggregate that a name says can be in a file that PHP cannot read.
    pub(super) fn refuse_an_unread_aggregate(
        &self,
        can_have_it: impl Fn(&str) -> bool,
    ) -> Result<(), Failure> {
        self.in_layer(Layer::Domain)
            .filter(|file| can_have_it(file.name()))
            .try_for_each(PhpFile::refuse_an_error)
    }

    /// Its own methods, and those of each trait that it uses, even through another trait.
    pub(super) fn methods_of(&self, class: &DeclaredClass) -> Result<Vec<String>, Failure> {
        let mut traits = class.traits.clone();
        let mut methods = names_of_methods(class);
        let mut place = 0;

        while let Some(name) = traits.get(place) {
            let used = self
                .file_of(name)
                .and_then(|file| file.class(name))
                .ok_or_else(|| {
                    Failure::refused(format!(
                        "{} uses the trait {name}, which is not in its domain, so orbel cannot see \
                         its methods. Nothing was written.",
                        class.short_name()
                    ))
                })?;
            let new = used.traits.iter().filter(|name| !traits.contains(name));
            let new: Vec<_> = new.cloned().collect();

            methods.extend(names_of_methods(used));
            traits.extend(new);
            place += 1;
        }

        Ok(methods)
    }

    pub(super) fn file_of(&self, class: &str) -> Option<&PhpFile> {
        self.files.iter().find(|file| file.class(class).is_some())
    }
}

fn names_of_methods(class: &DeclaredClass) -> Vec<String> {
    let methods = class.methods.iter();

    methods.map(|method| method.name.clone()).collect()
}

fn read(folder: &Folder<'_>, path: &str) -> Result<PhpFile, Failure> {
    folder.refuse_a_link(path)?;

    PhpFile::read(folder, path.to_owned())
}

/// The rest of the infrastructure says nothing that a command needs.
fn is_read(path: &str) -> bool {
    layer_of(path)
        .is_some_and(|layer| layer != Layer::Infrastructure || path.ends_with("Queries.php"))
}

/// `src/Invoices/Domain/Invoice.php` is in the domain.
fn layer_of(path: &str) -> Option<Layer> {
    path.split('/').nth(2).and_then(Layer::from_folder)
}
