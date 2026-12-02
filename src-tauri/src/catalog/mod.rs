//! The Catalog: the app's own record of every known Project (see GLOSSARY.md).

pub mod add;
pub mod model;
pub mod patch;
pub mod relocate;
pub mod store;

pub use add::AddError;
pub use model::{Catalog, Origin, Project, ScanRoot};
pub use patch::{PatchError, ProjectPatch};
pub use relocate::RelocateError;
pub use store::{CatalogStore, StoreError};
