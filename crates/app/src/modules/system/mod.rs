//! What the running deployment offers, and the seed of a development database
//! ([spec](../../../../../docs/spec/system.md)).

mod error;
mod routes;
mod seed;

pub(crate) use error::SystemError;
pub(crate) use routes::{
    Capabilities, Features, SignInClient, SignInProvider, TermsOfService, routes,
};
pub(crate) use seed::{Account, Mailbox, PASSWORD, Seed, Seeded, allowed as seed_allowed, seed};
// part: workspace_setup
pub(crate) use seed::{SetUp, SettingUp};
// end part: workspace_setup
// part: superadmins
pub(crate) use seed::{MakeSuperadmin, MakingSuperadmin};
// end part: superadmins
