use std::iter;
use std::path::Path;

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

        let files = source_tree::php_files(&folder)?
            .iter()
            .map(|file| read(&project.root, file))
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

    pub(super) fn class(&self, layer: Layer, short_name: &str) -> Option<&DeclaredClass> {
        self.classes(layer)
            .find(|class| class.short_name() == short_name)
    }

    pub(super) fn refuse_an_error(&self) -> Result<(), Failure> {
        self.files.iter().try_for_each(PhpFile::refuse_an_error)
    }

    /// Its own, and those of the traits of the domain that it uses.
    pub(super) fn methods_of<'files>(
        &'files self,
        class: &'files DeclaredClass,
    ) -> Vec<&'files str> {
        let traits = class
            .traits
            .iter()
            .filter_map(|name| self.file_of(name)?.class(name));

        iter::once(class)
            .chain(traits)
            .flat_map(|class| &class.methods)
            .map(|method| method.name.as_str())
            .collect()
    }

    pub(super) fn file_of(&self, class: &str) -> Option<&PhpFile> {
        self.files.iter().find(|file| file.class(class).is_some())
    }
}

fn read(root: &Path, file: &Path) -> Result<PhpFile, Failure> {
    let path = file.strip_prefix(root).unwrap_or(file).to_string_lossy();
    let folder = Folder::new(root);

    folder.refuse_a_link(&path)?;

    PhpFile::read(&folder, path.into_owned())
}

/// `src/Invoices/Domain/Invoice.php` is in the domain.
fn layer_of(path: &str) -> Option<Layer> {
    path.split('/').nth(2).and_then(Layer::from_folder)
}
