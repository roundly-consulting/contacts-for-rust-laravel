use super::group;
use super::set_primary_contact::SetPrimaryContact;
use crate::config::ContactsConfig;
use crate::error::Result;
use crate::models::Contact;

/// Promotes the first contact (by position, then key) of a kind group that has no primary
/// (PHP `PromoteNextPrimaryContactAction`, `@internal`): after the primary was deleted or moved
/// to another kind. Nothing happens with `CONTACTS_AUTO_PRIMARY` off, for an owner-less group
/// while `CONTACTS_REQUIRE_OWNER_FOR_PRIMARY` is on, or when the group already has a primary.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PromoteNextPrimaryContact {
    set_primary: SetPrimaryContact,
}

impl PromoteNextPrimaryContact {
    /// Promotes the next contact of `member`'s group of `kind`, and returns it.
    pub(crate) async fn execute(&self, member: &Contact, kind: &str) -> Result<Option<Contact>> {
        let config = ContactsConfig::current();
        if !config.auto_primary {
            return Ok(None);
        }
        if member.owner_id.is_none() && config.require_owner_for_primary {
            return Ok(None);
        }
        if group::of(member, Some(kind))
            .filter(Contact::is_primary.eq(true))
            .exists()
            .await?
        {
            return Ok(None);
        }
        let next = group::of(member, Some(kind))
            .order_by(Contact::position)
            .order_by(Contact::id)
            .first()
            .await?;
        match next {
            Some(next) => Ok(Some(self.set_primary.execute(&next).await?)),
            None => Ok(None),
        }
    }
}
