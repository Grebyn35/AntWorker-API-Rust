//! Who a user is, and how they appear to others ([spec](../../../../../docs/spec/accounts.md)).

mod audit;
mod emails;
mod error;
mod events;
mod jobs;
mod model;
mod personal_data;
mod repo;
mod routes;
mod service;

pub(crate) use audit::ACTIONS as AUDIT_ACTIONS;
pub(crate) use error::AccountsError;
pub(crate) use model::{Address, DisplayName, Export, PublicProfile, Terms, TermsVersion};
pub(crate) use routes::{TermsRoutes, export_routes, routes, terms_routes};
// part: files
pub(crate) use routes::avatar_routes;
pub(crate) use service::avatar::{Avatars, copy_picture};
// end part: files
// part: invitations
pub(crate) use model::Profile;
pub(crate) use service::profile;
// end part: invitations
pub(crate) use personal_data::Contract;
pub(crate) use service::deletion::{
    Deletion, OperatorDeletion, Outcome as DeletionOutcome, Step as DeletionStep,
    delete_for_operator,
};
pub(crate) use service::exports::Exports;
pub(crate) use service::terms::{accept_terms, accepted_terms};
pub(crate) use service::{
    Creation, EmailChange, address, address_for_update, change_email, create, find_by_email,
    find_by_email_for_key_share, holder_for_update, matching, profiles, publish_verified,
    verify_email,
};
