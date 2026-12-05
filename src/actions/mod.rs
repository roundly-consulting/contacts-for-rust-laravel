//! The package's use cases. The manager calls them; call them directly when you need one
//! without the container.

mod add_contact;
mod confirm_contact_verification;
mod delete_contact;
mod export_vcard;
mod find_primary_contact;
mod force_delete_contact;
pub(crate) mod group;
mod list_contacts;
mod list_relations;
mod list_shared_contacts;
mod promote_next_primary_contact;
mod relate_contact;
mod request_contact_verification;
mod restore_contact;
mod set_primary_contact;
pub(crate) mod support;
mod sync_contacts;
mod update_contact;
mod verify_contact;

pub use add_contact::AddContact;
pub use confirm_contact_verification::ConfirmContactVerification;
pub use delete_contact::DeleteContact;
pub use export_vcard::ExportVCard;
pub use find_primary_contact::FindPrimaryContact;
pub use force_delete_contact::ForceDeleteContact;
pub use list_contacts::ListContacts;
pub use list_relations::ListRelations;
pub use list_shared_contacts::ListSharedContacts;
pub use relate_contact::RelateContact;
pub use request_contact_verification::RequestContactVerification;
pub use restore_contact::RestoreContact;
pub use set_primary_contact::SetPrimaryContact;
pub use sync_contacts::SyncContacts;
pub use update_contact::UpdateContact;
pub use verify_contact::VerifyContact;
