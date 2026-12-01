//! The emails that `workspaces` sends, each rendered from its templates in
//! `templates/workspaces/` (the platform spec's Sending email).
// part: workspace_setup
//! The email that tells an address a workspace was set up for its account is in `set_up.rs`.
// end part: workspace_setup
// part: superadmins
//! The email that tells the owner before of a superadmin's transfer is in `transferred.rs`.
// end part: superadmins

// part: workspace_setup
mod set_up;
// end part: workspace_setup
// part: superadmins
mod transferred;
// end part: superadmins

// part: workspace_setup
pub(super) use set_up::SetUpEmail;
// end part: workspace_setup
// part: superadmins
pub(super) use transferred::TransferredEmail;
// end part: superadmins
