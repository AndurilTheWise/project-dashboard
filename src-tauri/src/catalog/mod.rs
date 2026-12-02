//! The Catalog: the app's own record of every known Project (see GLOSSARY.md).

pub mod add;
pub mod model;
pub mod patch;
pub mod relocate;
pub mod roots;
pub mod settings;
pub mod store;

pub use add::AddError;
pub use model::{Catalog, Origin, Project, ScanRoot};
pub use patch::{PatchError, ProjectPatch};
pub use relocate::RelocateError;
pub use roots::RootError;
pub use settings::{SettingsError, SettingsPatch};
pub use store::{CatalogStore, StoreError};
