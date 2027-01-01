use crate::add::mcp;
use crate::failure::Failure;
use crate::project::Project;

/// The address of this machine, until the person writes another one.
pub(crate) fn missing(
    project: &Project,
    port: &str,
) -> Result<Option<(&'static str, String)>, Failure> {
    if project.settings()?.value(mcp::ADDRESS).is_some() || !mcp::uses_address(project)? {
        return Ok(None);
    }

    Ok(Some((mcp::ADDRESS, format!("http://localhost:{port}"))))
}
