use crate::add::mcp;
use crate::failure::Failure;
use crate::project::Project;

/// The address of this machine, until the person writes another one.
pub(crate) fn missing(
    project: &Project,
    port: u16,
) -> Result<Option<(&'static str, String)>, Failure> {
    let given = project.settings()?.value(mcp::ADDRESS);

    if given.is_some_and(|address| !address.is_empty()) || !mcp::uses_address(project)? {
        return Ok(None);
    }

    Ok(Some((mcp::ADDRESS, format!("http://localhost:{port}"))))
}
