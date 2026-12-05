//! Relationships between contacts and contacts shared between owners (PHP
//! `ContactRelationsTest`).

// Host models with integer keys: the `uuid-keys` / `ulid-keys` builds run tests/owner_keys.rs.
#![cfg(not(any(feature = "uuid-keys", feature = "ulid-keys")))]

mod common;

use common::Company;
use connections_for_rust_laravel::HasConnections;
use contacts_for_rust_laravel::{ContactsError, HasContacts, ModelRef, contacts};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

#[laravel::test(app = common::create)]
async fn relates_contacts_by_kind(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let jane = acme.add_email("jane@example.com", None, false).await?;
    let john = acme.add_email("john@example.com", None, false).await?;
    let ann = acme.add_email("ann@example.com", None, false).await?;
    let edge = jane
        .relate_to(
            &john.reference(),
            "spouse_of",
            Map::from_iter([("since".to_owned(), json!(2020))]),
        )
        .await?;
    assert_eq!(edge.meta_value("kind"), Some(&Value::String("spouse_of".to_owned())));
    assert_eq!(edge.meta_value("since"), Some(&json!(2020)));
    jane.relate_to(&ann.reference(), "works_with", Map::new()).await?;
    jane.relate_to(&acme.contact_owner(), "works_at", Map::new()).await?;
    let spouses = jane.relations_of_kind("spouse_of").await?;
    assert_eq!(spouses.iter().map(|c| c.id).collect::<Vec<_>>(), vec![john.id]);
    assert!(jane.relations_of_kind("works_at").await?.is_empty(), "contacts only");
    // A deleted contact drops out.
    contacts().await?.delete(&john).await?;
    assert!(jane.relations_of_kind("spouse_of").await?.is_empty());
    Ok(())
}

#[laravel::test(app = common::create)]
async fn refuses_itself(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let jane = acme.add_email("jane@example.com", None, false).await?;
    let error = jane
        .relate_to(&ModelRef::new("contact", jane.id.to_string()), "x", Map::new())
        .await
        .err();
    assert!(matches!(error, Some(ContactsError::RelatedToSelf)), "{error:?}");
    Ok(())
}

fn create_with_kinds() -> Application {
    common::configure()
        .with_env("CONTACTS_RELATIONSHIP_KINDS", "spouse_of=Spouse, works_at")
        .create()
}

#[laravel::test(app = create_with_kinds)]
async fn only_configured_kinds_when_listed(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let jane = acme.add_email("jane@example.com", None, false).await?;
    let john = acme.add_email("john@example.com", None, false).await?;
    jane.relate_to(&john.reference(), "spouse_of", Map::new()).await?;
    jane.relate_to(&acme.contact_owner(), "works_at", Map::new()).await?;
    let error = jane.relate_to(&john.reference(), "enemy_of", Map::new()).await.err();
    assert!(
        matches!(&error, Some(ContactsError::UnknownRelationshipKind(kind)) if kind == "enemy_of"),
        "{error:?}"
    );
    Ok(())
}

#[laravel::test(app = common::create)]
async fn shares_one_contact_between_owners(app: Application) -> laravel::Result<()> {
    let _ = &app;
    let acme = create!(Company { name: "Acme" }).await?;
    let globex = create!(Company { name: "Globex" }).await?;
    let supplier = contacts_for_rust_laravel::Contact::factory().email().create().await?;
    acme.connect_to(&supplier.reference(), None, None, None).await?;
    globex.connect_to(&supplier.reference(), None, None, None).await?;
    for owner in [&acme, &globex] {
        let shared = contacts().await?.shared_with(&owner.connection_ref()).await?;
        assert_eq!(shared.iter().map(|c| c.id).collect::<Vec<_>>(), vec![supplier.id]);
    }
    Ok(())
}
