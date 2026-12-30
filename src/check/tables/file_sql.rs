use crate::check::php_code::PhpCode;
use crate::check::source_file::SourceFile;
use crate::check::tables::sql::SqlText;

/// A file, with its SQL already read.
pub(crate) struct FileSql<'project> {
    pub(crate) file: &'project SourceFile,
    pub(crate) code: &'project PhpCode,
    pub(crate) texts: Vec<(u32, SqlText)>,
}

impl<'project> FileSql<'project> {
    pub(crate) fn new(file: &'project SourceFile, code: &'project PhpCode) -> Self {
        let texts = code
            .texts()
            .filter_map(|(line, text)| Some((line, SqlText::read(text)?)))
            .collect();

        Self { file, code, texts }
    }

    pub(crate) fn changed_tables(&self) -> impl Iterator<Item = (u32, &str)> {
        self.texts
            .iter()
            .flat_map(|(line, sql)| sql.changed.iter().map(|table| (*line, table.as_str())))
    }
}
