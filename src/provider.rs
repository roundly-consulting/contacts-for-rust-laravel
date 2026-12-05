use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::embed::Embedded;
use laravel::foundation::ServiceProvider;
use package_toolkit_for_rust_laravel::translation;

use crate::NAMESPACE;
use crate::config::ContactsConfig;
use crate::contract::ContactsApi;
use crate::manager::ContactsManager;

static LANG: Embedded = laravel::embed!("resources/lang");

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registers the package: its config, translations, API and migrations. Register it after the
/// addresses and connections providers, whose tables and APIs it uses.
///
/// ```ignore
/// providers.add(ContactsServiceProvider);
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct ContactsServiceProvider;

impl ServiceProvider for ContactsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        package_toolkit_for_rust_laravel::configure(config, env);
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        translation::register(NAMESPACE, &LANG);
        app.instance_as(Arc::new(ContactsManager) as Arc<dyn ContactsApi>);
        if app.config().section::<ContactsConfig>().run_migrations {
            app.migrations().add(migrations());
        }
    }

    // `ServiceProvider` declares `boot` async.
    #[allow(clippy::unused_async_trait_impl)]
    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config().section::<ContactsConfig>().validate()?;
        Ok(())
    }
}
