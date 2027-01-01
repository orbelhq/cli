use crate::add::mcp;
use crate::failure::Failure;
use crate::project::Project;

/// The address of this machine, until the person writes another one.
pub(super) fn missing(
    project: &Project,
    port: u16,
) -> Result<Option<(&'static str, String)>, Failure> {
    if !mcp::uses_address(project)? || project.settings()?.value(mcp::ADDRESS).is_some() {
        return Ok(None);
    }

    Ok(Some((mcp::ADDRESS, format!("http://localhost:{port}"))))
}
