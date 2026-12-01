//! The Catalog: the app's own record of every known Project (see GLOSSARY.md).

pub mod model;
pub mod patch;
pub mod store;

pub use model::{Catalog, Origin, Project, ScanRoot};
pub use patch::{PatchError, ProjectPatch};
pub use store::{CatalogStore, StoreError};
